//! Spirit Island Tracker — an adaptation of the "Spirit Island Tracker" Excel workbook by
//! BoardGameGeek user thepov (whose layout builds on work by BoardGameGeek user MaxRE).
//!
//! One executable: the statistics engine (engine.rs), a loopback-only HTTP server and the
//! embedded user interface, shown in a chromeless browser window.
//!
//! The data lives inside the program file itself, appended after the executable image, so
//! there is a single file to keep. A running program cannot rewrite its own file, so a
//! double-click starts a copy of the program from the user's local application data folder
//! (the "runner") and that copy keeps the original file up to date. Every change first goes
//! to a small journal file in the same local folder; after a crash or a power cut the next
//! start picks the journal up. Once the program file has been rewritten, a backup copy of the
//! data stays in that folder, used only if the program file turns up without any data in it.
//!
//! One process serves one program file (a lock file in the local folder sees to that), and
//! every window carries the revision of the data it last saw, so a window left open cannot
//! write its old picture over newer changes.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use engine::{compute, randomize, RandomResult, State, Stats, Trace};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static INDEX_HTML: &str = include_str!("../ui/index.html");
static DEFAULT_STATE: &str = include_str!("default_state.json");
const BASE_PORT: u16 = 47615;
const PING: &str = "spirit-island-tracker";
const MAX_BODY: usize = 256 * 1024 * 1024;

struct Inner {
    state: State,
    random: RandomResult,
}

struct App {
    inner: Mutex<Inner>,
    store: Mutex<Store>,
    data_label: String,
    /// which program file (or data file) this process serves, in one fixed spelling
    identity: String,
    embedded: bool,
    warning: Mutex<Option<String>>,
    /// set when the data could not be loaded at all: nothing is served or saved
    fatal: Option<String>,
    port: u16,
    alive: AtomicI32,
    ever_alive: AtomicBool,
    closing: AtomicBool,
    started: Instant,
    /// milliseconds after `started` of the latest request
    last_seen: AtomicU64,
    /// counts the saves; read and changed only while `inner` is locked
    rev: AtomicU64,
    nonce: u64,
    rng: AtomicU64,
}

impl App {
    fn touch(&self) {
        self.last_seen.fetch_max(self.started.elapsed().as_millis() as u64, Ordering::SeqCst);
    }
    /// A launch is about to add a window: stay around until it has had time to appear.
    fn expect_window(&self) {
        self.last_seen.fetch_max(self.started.elapsed().as_millis() as u64 + 15_000, Ordering::SeqCst);
    }
    /// Names the data as it is now: changes with every save and differs between runs.
    fn rev_text(&self) -> String {
        format!("{:x}-{}", self.nonce, self.rev.load(Ordering::SeqCst))
    }
    fn next_f64(&self) -> f64 {
        // xorshift64*
        let mut x = self.rng.load(Ordering::Relaxed);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng.store(x, Ordering::Relaxed);
        (x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn roll(&self, state: &State, stats: &Stats) -> RandomResult {
        let mut f = || self.next_f64();
        randomize(state, stats, &mut f, None, None)
    }
}

fn default_state() -> State {
    serde_json::from_str(DEFAULT_STATE).expect("embedded default state")
}

fn parse_state(bytes: &[u8]) -> Result<State, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    serde_json::from_str::<State>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

fn replace_file(tmp: &Path, dst: &Path) -> std::io::Result<()> {
    // a virus scanner or the Explorer may hold the file for a moment
    let mut last = None;
    for _ in 0..8 {
        match std::fs::rename(tmp, dst) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Err(last.unwrap())
}

/// Writes a file and waits until it is on the disk, so that a power cut right after the
/// rename that follows cannot leave an empty file behind.
fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Waits until a file that was just renamed into place is on the disk under its new name.
fn sync_path(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).open(path)?.sync_all()
}

/// One spelling for a file however it was reached (letter case, short names, links, mapped drives).
fn identity_of(path: &Path) -> String {
    let full = std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().map(|d| d.join(path)).unwrap_or_else(|_| path.to_path_buf())
        }
    });
    let s = full.to_string_lossy().to_lowercase();
    match s.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => s,
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

// ───────────────────────────── storage ─────────────────────────────
//
// Program file = executable image + current data + previous session's data + 32-byte footer
// (length of each, a sequence number, MAGIC).

const MAGIC: &[u8; 8] = b"SITDATA1";

/// Returns the length of the executable image and, when present, (current, previous, sequence).
fn split_overlay(bytes: &[u8]) -> (usize, Option<(Vec<u8>, Vec<u8>, u64)>) {
    let n = bytes.len();
    if n >= 32 && &bytes[n - 8..] == MAGIC {
        let rd = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
        let (cl, pl, seq) = (rd(n - 32), rd(n - 24), rd(n - 16));
        if let Some(total) = cl.checked_add(pl).and_then(|t| t.checked_add(32)) {
            if total <= n as u64 {
                let (cl, pl) = (cl as usize, pl as usize);
                let img = n - total as usize;
                return (img, Some((bytes[img..img + cl].to_vec(), bytes[img + cl..img + cl + pl].to_vec(), seq)));
            }
        }
    }
    (n, None)
}

fn build_file(image: &[u8], cur: &[u8], prev: &[u8], seq: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(image.len() + cur.len() + prev.len() + 32);
    out.extend_from_slice(image);
    out.extend_from_slice(cur);
    out.extend_from_slice(prev);
    out.extend_from_slice(&(cur.len() as u64).to_le_bytes());
    out.extend_from_slice(&(prev.len() as u64).to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

/// The executable image of a program file, without any data appended to it.
fn image_of(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = std::fs::read(path).ok()?;
    let (len, _) = split_overlay(&bytes);
    bytes.truncate(len);
    if bytes.starts_with(b"MZ") {
        Some(bytes)
    } else {
        None
    }
}

fn app_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Spirit Island Tracker");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Names the runner, the journal, the backup and the lock that belong to one program file.
fn tag_of(home: &Path) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in identity_of(home).bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn journal_path(home: &Path) -> PathBuf {
    app_dir().unwrap_or_else(std::env::temp_dir).join(format!("journal-{}.json", tag_of(home)))
}

fn backup_path(home: &Path) -> PathBuf {
    app_dir().unwrap_or_else(std::env::temp_dir).join(format!("backup-{}.json", tag_of(home)))
}

/// Takes the lock that makes this process the only one serving a program file. `Err` means
/// another process holds it; `Ok(None)` that no lock could be made at all.
fn lock_home(home: &Path) -> Result<Option<std::fs::File>, ()> {
    let Some(dir) = app_dir() else { return Ok(None) };
    let path = dir.join(format!("lock-{}", tag_of(home)));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1); // others may look, nobody else may open it for writing
    }
    match opts.open(&path) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.raw_os_error() == Some(32) => Err(()), // sharing violation: it is taken
        Err(_) => Ok(None),
    }
}

/// The program file now holds this data: keep a copy as the backup and drop the journal.
fn retire_journal(journal: &Path, backup: &Path, seq: u64, cur: &[u8]) {
    if cur.is_empty() || write_journal(backup, seq, seq, cur).is_ok() {
        let _ = std::fs::remove_file(journal);
    }
}

/// (sequence, sequence the program file had when this was written, data)
fn read_journal(path: &Path) -> Option<(u64, Option<u64>, Vec<u8>)> {
    let bytes = std::fs::read(path).ok()?;
    let nl = bytes.iter().position(|&b| b == b'\n')?;
    let head = std::str::from_utf8(&bytes[..nl]).ok()?;
    let mut words = head.split_whitespace();
    let kind = words.next()?;
    if kind != "SITJ1" && kind != "SITJ2" {
        return None;
    }
    let seq: u64 = words.next()?.parse().ok()?;
    let base: Option<u64> = if kind == "SITJ2" { Some(words.next()?.parse().ok()?) } else { None };
    let body = bytes[nl + 1..].to_vec();
    parse_state(&body).ok()?; // a journal cut short by a power failure is ignored
    Some((seq, base, body))
}

fn write_journal(path: &Path, seq: u64, base: u64, cur: &[u8]) -> std::io::Result<()> {
    let mut out = format!("SITJ2 {seq} {base}\n").into_bytes();
    out.extend_from_slice(cur);
    let tmp = with_suffix(path, ".tmp");
    write_synced(&tmp, &out)?;
    std::fs::rename(&tmp, path)?;
    let _ = sync_path(path);
    Ok(())
}

/// Reads the program file. A file that is not there is an empty one; a file that is there but
/// cannot be read (held by another program, a drive hiccup) is an error, never "no data".
fn read_home(home: &Path) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for _ in 0..12 {
        match std::fs::read(home) {
            Ok(b) => return Ok(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(format!("The program file \"{}\" could not be read ({last}), so your data was not loaded and nothing was changed. Close this window and start the tracker again.", home.display()))
}

struct Embedded {
    home: PathBuf,
    image: Vec<u8>,
    journal: PathBuf,
    backup: PathBuf,
    seq: u64,
    /// the sequence of the data the program file holds
    flushed_seq: u64,
    cur: Vec<u8>,
    prev: Vec<u8>,
    /// the data as it was when this session started; becomes `prev` at the first change
    session_start: Option<Vec<u8>>,
    last_change: Instant,
    dirty_since: Option<Instant>,
    retry_at: Option<Instant>,
    /// running straight from the program file (no runner could be started): it can only be
    /// replaced once this process has ended
    in_place: bool,
    flush_error: Option<String>,
}

impl Embedded {
    fn open(home: PathBuf, in_place: bool) -> Result<(Embedded, State, Option<String>), String> {
        let bytes = read_home(&home)?;
        let (img_len, data) = split_overlay(&bytes);
        let mut image = bytes[..img_len].to_vec();
        if !image.starts_with(b"MZ") {
            image = std::env::current_exe().ok().and_then(|p| image_of(&p)).unwrap_or_default();
        }
        let (mut cur, mut prev, mut seq) = data.unwrap_or_default();
        let flushed_seq = seq;
        let journal = journal_path(&home);
        let backup = backup_path(&home);
        let mut pending = false;
        let mut warning = None;
        // set when `prev` holds something that must outlive this session's first change
        let mut keep_prev = false;
        if let Some((jseq, jbase, jcur)) = read_journal(&journal) {
            if cur.is_empty() {
                seq = seq.max(jseq);
                cur = jcur;
                pending = true;
            } else if jseq > seq && jbase.map(|b| b == seq).unwrap_or(true) {
                // left behind by a session that ended before the program file was rewritten;
                // what the program file holds is what that session started from
                seq = jseq;
                prev = std::mem::replace(&mut cur, jcur);
                pending = true;
            } else if jseq > seq {
                // the program file was changed somewhere else after that journal was written:
                // its data stays, the journal's is set aside where the user can still get at it
                seq = jseq;
                if jcur != cur {
                    prev = jcur;
                    keep_prev = true;
                    warning = Some("Changes from an unfinished earlier session on this computer no longer fit the program file, which was changed somewhere else in the meantime. The program file's data is shown. The set-aside version can be saved from Help with \"Save a copy of the previous session\" during this session.".to_string());
                }
                pending = true;
            } else {
                retire_journal(&journal, &backup, seq, &cur);
            }
        }
        if cur.is_empty() {
            // the program file was replaced by one without data: take the backup
            if let Some((bseq, _, bcur)) = read_journal(&backup) {
                seq = seq.max(bseq);
                cur = bcur;
                pending = true;
            }
        }
        if cur.is_empty() {
            // data from the versions that kept it in files beside the program
            if let Ok(old) = std::fs::read(home.with_extension("json")) {
                cur = old;
                prev = std::fs::read(home.with_extension("bak.json")).unwrap_or_default();
                seq = seq.max(1);
                pending = true;
            }
        }
        let state = if cur.is_empty() {
            default_state()
        } else {
            match parse_state(&cur) {
                Ok(s) => s,
                Err(e) => {
                    // damaged: fall back on the backup, then on the previous session
                    let broken = home.with_extension("broken.json");
                    let kept_text = if std::fs::write(&broken, &cur).is_ok() { format!(" The unreadable data was written to \"{}\".", broken.display()) } else { String::new() };
                    let from_backup = read_journal(&backup).map(|(bseq, _, b)| (bseq, b, "the backup copy on this computer"));
                    let from_prev = if parse_state(&prev).is_ok() { Some((seq, prev.clone(), "the previous session")) } else { None };
                    match from_backup.or(from_prev) {
                        Some((s2, data, what)) => {
                            seq = seq.max(s2) + 1;
                            cur = data;
                            pending = true;
                            warning = Some(format!("The saved data could not be read ({e}), so the tracker went back to {what}. Check that your latest games are there.{kept_text}"));
                            parse_state(&cur).unwrap_or_else(|_| default_state())
                        }
                        None => {
                            cur.clear();
                            pending = false;
                            warning = Some(format!("The saved data could not be read ({e}) and there is no older copy, so the tracker started from the built-in defaults.{kept_text}"));
                            default_state()
                        }
                    }
                }
            }
        };
        // left by a rewrite that never finished
        let _ = std::fs::remove_file(with_suffix(&home, ".tmp"));
        let now = Instant::now();
        let e = Embedded {
            home,
            image,
            journal,
            backup,
            seq,
            flushed_seq,
            session_start: if cur.is_empty() || keep_prev { None } else { Some(cur.clone()) },
            cur,
            prev,
            last_change: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            dirty_since: if pending { Some(now) } else { None },
            retry_at: None,
            in_place,
            flush_error: None,
        };
        Ok((e, state, warning))
    }

    /// Rewrites the program file with the current data. Leaves the journal in place if that fails.
    fn flush(&mut self) {
        if self.dirty_since.is_none() || self.in_place {
            return;
        }
        if !self.home.exists() {
            // moved, renamed or on a drive that is gone: do not quietly make a second file
            self.flush_error = Some(format!("the program file is no longer at \"{}\". Put it back there and the changes go into it; until then they are kept safe on this computer", self.home.display()));
            self.retry_at = Some(Instant::now() + Duration::from_secs(3));
            return;
        }
        // keep whatever program is there now: it may have been updated while this one was running
        let image = image_of(&self.home).unwrap_or_else(|| self.image.clone());
        let bytes = build_file(&image, &self.cur, &self.prev, self.seq);
        let tmp = with_suffix(&self.home, ".tmp");
        match write_synced(&tmp, &bytes).and_then(|_| replace_file(&tmp, &self.home)) {
            Ok(()) => {
                self.dirty_since = None;
                self.retry_at = None;
                self.flush_error = None;
                self.flushed_seq = self.seq;
                // only once the new program file is really on its disk may the journal go: the
                // two can be on different drives, which do not reach the disk in step
                if sync_path(&self.home).is_ok() {
                    retire_journal(&self.journal, &self.backup, self.seq, &self.cur);
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                self.flush_error = Some(format!("could not rewrite \"{}\": {e}", self.home.display()));
                self.retry_at = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }

    fn save(&mut self, state: &State) -> std::io::Result<()> {
        let json = serde_json::to_vec(state).map_err(std::io::Error::other)?;
        if let Some(s) = self.session_start.take() {
            self.prev = s;
        }
        self.seq += 1;
        self.cur = json;
        let now = Instant::now();
        self.last_change = now;
        self.dirty_since.get_or_insert(now);
        if let Err(e) = write_journal(&self.journal, self.seq, self.flushed_seq, &self.cur) {
            // no journal: the program file has to take it right away
            self.retry_at = None;
            self.flush();
            if self.dirty_since.is_some() {
                return Err(std::io::Error::other(format!("{e}; {}", self.flush_error.clone().unwrap_or_default())));
            }
        }
        Ok(())
    }

    /// Last thing before the program ends.
    fn finish(&mut self) {
        self.retry_at = None;
        self.flush();
        if self.in_place && self.dirty_since.is_some() {
            // This process holds the program file open. Leave the new file beside it and let a
            // hidden command prompt put it in place a moment after this process has gone; if
            // that does not work out, the journal still has everything for the next start.
            let tmp = with_suffix(&self.home, ".exit.tmp");
            let (t, h) = (tmp.display().to_string(), self.home.display().to_string());
            // the command prompt would read %NAME% in a path as a variable
            if !t.contains('%') && !h.contains('%') && write_synced(&tmp, &build_file(&self.image, &self.cur, &self.prev, self.seq)).is_ok() {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    let mv = format!("move /Y \"{t}\" \"{h}\" >nul 2>&1");
                    let line = format!("/D /C \"ping -n 2 127.0.0.1 >nul & {mv} || (ping -n 4 127.0.0.1 >nul & {mv}) || del \"{t}\"\"");
                    let _ = std::process::Command::new("cmd").raw_arg(line).creation_flags(0x0800_0000).spawn();
                }
            }
        }
    }

    /// Whether it is time for the background thread to rewrite the program file.
    fn due(&self) -> bool {
        match self.dirty_since {
            None => false,
            Some(since) => {
                !self.in_place
                    && self.retry_at.map(|t| Instant::now() >= t).unwrap_or(true)
                    && (self.last_change.elapsed() >= Duration::from_millis(1200) || since.elapsed() >= Duration::from_secs(5))
            }
        }
    }
}

enum Store {
    /// a plain JSON file (`--data`), with the previous session beside it as .bak.json
    File(PathBuf),
    Embedded(Box<Embedded>),
    /// the data could not be loaded: nothing may be written
    Closed,
}

impl Store {
    fn open_file(path: PathBuf) -> (Store, State, Option<String>) {
        let (state, warning) = match std::fs::read(&path) {
            Ok(bytes) => match parse_state(&bytes) {
                Ok(s) => {
                    let _ = std::fs::copy(&path, path.with_extension("bak.json"));
                    (s, None)
                }
                Err(e) => {
                    let broken = path.with_extension("broken.json");
                    let _ = std::fs::copy(&path, &broken);
                    (default_state(), Some(format!("The data file could not be read ({e}). It was copied to \"{}\" and the tracker started from the built-in defaults.", broken.display())))
                }
            },
            Err(_) => (default_state(), None),
        };
        (Store::File(path), state, warning)
    }
    fn save(&mut self, state: &State) -> std::io::Result<()> {
        match self {
            Store::File(path) => {
                let text = serde_json::to_string_pretty(state).map_err(std::io::Error::other)?;
                let tmp = path.with_extension("tmp");
                std::fs::write(&tmp, text)?;
                std::fs::rename(&tmp, path)
            }
            Store::Embedded(e) => e.save(state),
            Store::Closed => Err(std::io::Error::other("the data was not loaded")),
        }
    }
    /// What the user interface should know about the last attempt to rewrite the program file.
    fn pending_note(&self) -> Option<String> {
        match self {
            Store::Embedded(e) if e.dirty_since.is_some() => e.flush_error.clone(),
            _ => None,
        }
    }
    fn previous(&self) -> Option<Vec<u8>> {
        match self {
            Store::File(path) => std::fs::read(path.with_extension("bak.json")).ok(),
            Store::Embedded(e) if !e.prev.is_empty() => Some(e.prev.clone()),
            Store::Embedded(_) | Store::Closed => None,
        }
    }
    fn flush(&mut self) {
        if let Store::Embedded(e) = self {
            e.finish();
        }
    }
}

/// Writes everything out and ends the program.
fn shutdown(app: &App) -> ! {
    // from here on a new launch must not join this process
    app.closing.store(true, Ordering::SeqCst);
    if let Ok(mut store) = app.store.lock() {
        store.flush();
    }
    std::process::exit(0)
}

// ───────────────────────────── HTTP ─────────────────────────────

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}
impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 65536];
    let head_end = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = std::str::from_utf8(&buf[..head_end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY {
        return None;
    }
    let mut body = buf[head_end + 4..].to_vec();
    body.reserve(len.saturating_sub(body.len()));
    while body.len() < len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some(Request { method, path, headers, body })
}

fn respond(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn json_error(stream: &mut TcpStream, status: &str, msg: &str) {
    let body = serde_json::json!({ "error": msg }).to_string();
    respond(stream, status, "application/json; charset=utf-8", body.as_bytes());
}

fn handle(mut stream: TcpStream, app: Arc<App>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_nodelay(true);
    let Some(req) = read_request(&mut stream) else { return };

    // Loopback only, and only for pages this program served: blocks other sites from reaching the data.
    let ok_hosts = [format!("127.0.0.1:{}", app.port), format!("localhost:{}", app.port)];
    if !req.header("host").map(|h| ok_hosts.iter().any(|x| x == h)).unwrap_or(false) {
        return respond(&mut stream, "403 Forbidden", "text/plain", b"forbidden");
    }
    if let Some(origin) = req.header("origin") {
        if !ok_hosts.iter().any(|h| origin == format!("http://{h}")) {
            return respond(&mut stream, "403 Forbidden", "text/plain", b"forbidden");
        }
    }
    let path = req.path.split('?').next().unwrap_or("");
    if path != "/api/ping" {
        // a mere "are you there" does not count as a window being around
        app.touch();
    }
    match (req.method.as_str(), path) {
        ("GET", "/") | ("GET", "/index.html") => respond(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        ("GET", "/api/ping") => {
            if app.closing.load(Ordering::SeqCst) {
                respond(&mut stream, "503 Service Unavailable", "text/plain", b"closing")
            } else {
                if req.path.contains("join=1") {
                    app.expect_window();
                }
                respond(&mut stream, "200 OK", "text/plain", format!("{PING}\n{}", app.identity).as_bytes())
            }
        }
        ("GET", "/api/state") => {
            if let Some(msg) = &app.fatal {
                return json_error(&mut stream, "500 Internal Server Error", msg);
            }
            let inner = app.inner.lock().unwrap();
            let stats = compute(&inner.state);
            let mut warning = app.warning.lock().unwrap().clone();
            if warning.is_none() {
                warning = app.store.lock().unwrap().pending_note().map(|n| format!("Your changes are not in the program file yet: {n}."));
            }
            let body = serde_json::json!({
                "state": &inner.state,
                "stats": &stats,
                "random": &inner.random,
                "dataPath": &app.data_label,
                "embedded": app.embedded,
                "warning": warning,
                "rev": app.rev_text(),
            })
            .to_string();
            drop(inner);
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", body.as_bytes());
        }
        ("GET", "/api/status") => {
            // what a window asks now and then: is its picture still current, did the last rewrite work
            let rev = {
                let _inner = app.inner.lock().unwrap();
                app.rev_text()
            };
            let note = app.store.lock().unwrap().pending_note();
            let body = serde_json::json!({ "rev": rev, "note": note }).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", body.as_bytes());
        }
        ("POST", "/api/save") | ("POST", "/api/random") => {
            if req.header("x-sit") != Some("1") {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"forbidden");
            }
            if let Some(msg) = &app.fatal {
                return json_error(&mut stream, "500 Internal Server Error", msg);
            }
            if path == "/api/random" {
                let mut inner = app.inner.lock().unwrap();
                let stats = compute(&inner.state);
                inner.random = app.roll(&inner.state, &stats);
                let body = serde_json::json!({ "random": &inner.random }).to_string();
                drop(inner);
                return respond(&mut stream, "200 OK", "application/json; charset=utf-8", body.as_bytes());
            }
            let state: State = match serde_json::from_slice(&req.body) {
                Ok(s) => s,
                Err(e) => return json_error(&mut stream, "400 Bad Request", &format!("invalid data: {e}")),
            };
            let mut inner = app.inner.lock().unwrap();
            // a window that has not seen the latest save must not write its older picture over it
            if let Some(seen) = req.header("x-sit-rev") {
                if seen != app.rev_text() {
                    drop(inner);
                    let body = serde_json::json!({ "error": "This window was out of date: the data was changed in another window.", "stale": true }).to_string();
                    return respond(&mut stream, "409 Conflict", "application/json; charset=utf-8", body.as_bytes());
                }
            }
            let saved = {
                let mut store = app.store.lock().unwrap();
                let res = store.save(&state);
                res.map(|_| store.pending_note())
            };
            // the store has taken the data in any case (it writes it out as soon as it can), so this stays in step with it
            inner.state = state;
            app.rev.fetch_add(1, Ordering::SeqCst);
            let note = match saved {
                Ok(note) => note,
                Err(e) => {
                    let body = serde_json::json!({ "error": format!("could not save: {e}"), "rev": app.rev_text() }).to_string();
                    drop(inner);
                    return respond(&mut stream, "500 Internal Server Error", "application/json; charset=utf-8", body.as_bytes());
                }
            };
            let stats = compute(&inner.state);
            let body = serde_json::json!({ "stats": &stats, "note": note, "rev": app.rev_text() }).to_string();
            drop(inner);
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", body.as_bytes());
        }
        ("GET", "/api/export") => {
            // a copy of the data as a plain file; ?prev=1 gives the previous session's
            let body = if req.path.contains("prev=1") {
                app.store.lock().unwrap().previous().and_then(|b| parse_state(&b).ok()).and_then(|s| serde_json::to_string_pretty(&s).ok())
            } else {
                serde_json::to_string_pretty(&app.inner.lock().unwrap().state).ok()
            };
            match body {
                Some(text) => respond(&mut stream, "200 OK", "application/json; charset=utf-8", text.as_bytes()),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"nothing to export"),
            }
        }
        ("GET", "/api/alive") => {
            // Held open by the window; when it goes away for good, the program exits.
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\nretry: 500\n\n: ok\n\n";
            if stream.write_all(head.as_bytes()).is_err() {
                return;
            }
            let _ = stream.flush();
            app.alive.fetch_add(1, Ordering::SeqCst);
            app.ever_alive.store(true, Ordering::SeqCst);
            // the window is here: no more waiting for one that was announced
            app.last_seen.store(app.started.elapsed().as_millis() as u64, Ordering::SeqCst);
            let _ = stream.set_read_timeout(None);
            let mut sink = [0u8; 256];
            loop {
                match stream.read(&mut sink) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            // the watchdog thread ends the program once no window has been heard from for a while
            app.touch();
            app.alive.fetch_sub(1, Ordering::SeqCst);
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

// ───────────────────────────── window ─────────────────────────────

fn open_window(url: &str) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for (var, rel) in [
        ("ProgramFiles(x86)", r"Microsoft\Edge\Application\msedge.exe"),
        ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
        ("LocalAppData", r"Microsoft\Edge\Application\msedge.exe"),
        ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
        ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
        ("LocalAppData", r"Google\Chrome\Application\chrome.exe"),
    ] {
        if let Ok(base) = std::env::var(var) {
            candidates.push(Path::new(&base).join(rel));
        }
    }
    for exe in candidates {
        if exe.is_file() && std::process::Command::new(&exe).arg(format!("--app={url}")).arg("--window-size=1500,950").spawn().is_ok() {
            return;
        }
    }
    // no Chromium browser found: the default browser, in a normal tab
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).creation_flags(0x0800_0000).spawn();
    }
}

/// Asks whatever listens on a port whether it is a tracker and which file it serves.
fn ping(port: u16) -> Option<String> {
    ping_as(port, "/api/ping")
}

/// Tells the running tracker that a window is on its way; None if it is no longer there.
fn join(port: u16, identity: &str) -> bool {
    ping_as(port, "/api/ping?join=1").as_deref() == Some(identity)
}

fn ping_as(port: u16, path: &str) -> Option<String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(800)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    if !out.starts_with("HTTP/1.1 200") {
        return None;
    }
    let body = &out[out.find("\r\n\r\n")? + 4..];
    let (word, identity) = body.split_once('\n')?;
    if word == PING {
        Some(identity.to_string())
    } else {
        None
    }
}

/// The port of the tracker that already serves this file, if one is running.
fn find_instance(first: u16, identity: &str) -> Option<u16> {
    (first..first.saturating_add(20)).find(|&port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_err() && ping(port).as_deref() == Some(identity))
}

fn dump(args: &[String]) -> Result<(), String> {
    let text = std::fs::read_to_string(&args[0]).map_err(|e| e.to_string())?;
    let state: State = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let stats = compute(&state);
    let mut trace = Trace::default();
    let mut random = RandomResult::default();
    if let Some(p) = args.get(2) {
        let forced: RandomResult = serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        random = randomize(&state, &stats, &mut || 0.0, Some(&forced), Some(&mut trace));
    }
    let out = serde_json::json!({ "stats": &stats, "trace": &trace, "random": &random }).to_string();
    std::fs::write(&args[1], out).map_err(|e| e.to_string())
}

/// Starts a copy of this program from the local application data folder, so that the program
/// file itself stays free to be rewritten with the data.
fn launch_runner(home: &Path, first_port: u16, serve_only: bool, window: bool) -> bool {
    let (Some(dir), Some(image)) = (app_dir(), image_of(home)) else { return false };
    let tag = tag_of(home);
    let main_name = format!("runner-{tag}.exe");
    if let Ok(entries) = std::fs::read_dir(&dir) {
        // spare copies from earlier starts that found the usual one busy
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&format!("runner-{tag}-")) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    for name in [main_name, format!("runner-{tag}-{}.exe", std::process::id())] {
        let path = dir.join(name);
        let same = std::fs::read(&path).map(|b| b == image).unwrap_or(false);
        if !same && std::fs::write(&path, &image).is_err() {
            continue;
        }
        let mut cmd = std::process::Command::new(&path);
        cmd.arg("--home").arg(home).arg("--port").arg(first_port.to_string());
        if serve_only {
            cmd.arg("--serve");
        }
        if !window {
            cmd.arg("--no-window");
        }
        if cmd.spawn().is_ok() {
            return true;
        }
    }
    false
}

/// `--install <target>`: puts this build at <target>, keeping the data the program there holds
/// (or the data files of older versions found beside it).
fn install(target: &Path) -> Result<String, String> {
    let target = if target.is_absolute() { target.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(target) };
    // holding the lock means no tracker is running on that file, now or while it is replaced
    let _lock = lock_home(&target).map_err(|_| "the tracker is running: close its window first".to_string())?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let image = image_of(&me).ok_or("cannot read this program")?;
    let (e, _, warning) = Embedded::open(target.clone(), false)?;
    if let Some(w) = warning {
        return Err(format!("{w} Nothing was installed: start the tracker once, check the data, then install again."));
    }
    let bytes = if e.cur.is_empty() { image } else { build_file(&image, &e.cur, &e.prev, e.seq.max(1)) };
    let tmp = with_suffix(&target, ".tmp");
    write_synced(&tmp, &bytes).and_then(|_| replace_file(&tmp, &target)).map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        err.to_string()
    })?;
    if !e.cur.is_empty() && sync_path(&target).is_ok() {
        retire_journal(&e.journal, &e.backup, e.seq.max(1), &e.cur);
    }
    let games = parse_state(&e.cur).map(|s| s.games.len()).unwrap_or(0);
    Ok(format!("installed at {} with {} game(s), {} bytes of data", target.display(), games, e.cur.len()))
}

/// `--export[-prev] <program or data file> <out.json>`
fn export(from: &Path, out: &Path, prev: bool) -> Result<String, String> {
    let bytes = std::fs::read(from).map_err(|e| e.to_string())?;
    let (_, data) = split_overlay(&bytes);
    let (cur, old, seq) = data.ok_or("no data in that file")?;
    let pick = if prev { old } else { cur };
    let state = parse_state(&pick)?;
    std::fs::write(out, serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(format!("{} game(s), sequence {seq}", state.games.len()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "--dump").unwrap_or(false) && args.len() >= 3 {
        if let Err(e) = dump(&args[1..]) {
            let _ = std::fs::write(format!("{}.error.txt", args[2]), e);
            std::process::exit(1);
        }
        return;
    }
    match args.first().map(String::as_str) {
        Some("--install") if args.len() >= 2 => {
            let res = install(Path::new(&args[1]));
            println!("{}", res.clone().unwrap_or_else(|e| format!("ERROR: {e}")));
            std::process::exit(if res.is_ok() { 0 } else { 1 });
        }
        Some(cmd @ ("--export" | "--export-prev")) if args.len() >= 3 => {
            let res = export(Path::new(&args[1]), Path::new(&args[2]), cmd == "--export-prev");
            println!("{}", res.clone().unwrap_or_else(|e| format!("ERROR: {e}")));
            std::process::exit(if res.is_ok() { 0 } else { 1 });
        }
        _ => {}
    }
    let mut serve_only = false;
    let mut window = true;
    let mut data_path: Option<PathBuf> = None;
    let mut home: Option<PathBuf> = None;
    let mut port_arg: Option<u16> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--serve" => serve_only = true,
            "--no-window" => window = false, // for tests: everything as usual, but no browser
            "--data" => data_path = it.next().map(PathBuf::from),
            "--home" => home = it.next().map(PathBuf::from),
            "--port" => port_arg = it.next().and_then(|p| p.parse().ok()),
            _ => {}
        }
    }

    let own_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("Spirit Island Tracker.exe"));
    let identity = identity_of(data_path.as_deref().or(home.as_deref()).unwrap_or(&own_exe));
    let first = port_arg.unwrap_or(BASE_PORT);
    let url = |port: u16| format!("http://127.0.0.1:{port}/");

    // Already open? Then this launch only adds a window. Every program file has its own
    // process, so a copy kept somewhere else never shows another file's data.
    if !serve_only {
        if let Some(port) = find_instance(first, &identity) {
            if !window {
                return;
            }
            if join(port, &identity) {
                open_window(&url(port));
                return;
            }
            // it closed in the meantime: start as usual
        }
    }

    // A double-click on the program file: hand over to a runner, so the file can hold the data.
    let mut in_place = false;
    if data_path.is_none() && home.is_none() {
        if std::env::var_os("SIT_NO_RUNNER").is_none() && launch_runner(&own_exe, first, serve_only, window) {
            return;
        }
        // no runner could be started: carry on from here; the file is replaced at exit
        home = Some(own_exe.clone());
        in_place = true;
    }

    // One process per program file. If another one has it (two launches at the same moment),
    // wait for it to answer and add a window to it; if it is on its way out, take over after it.
    let mut _lock = None;
    if let Some(h) = &home {
        let t0 = Instant::now();
        loop {
            match lock_home(h) {
                Ok(l) => {
                    _lock = l;
                    break;
                }
                Err(()) => {
                    if let Some(port) = find_instance(first, &identity) {
                        if !window || serve_only {
                            return;
                        }
                        if join(port, &identity) {
                            open_window(&url(port));
                            return;
                        }
                    }
                    if t0.elapsed() > Duration::from_secs(10) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
    }
    let Some((listener, port)) = (first..first.saturating_add(20)).find_map(|p| TcpListener::bind((Ipv4Addr::LOCALHOST, p)).ok().map(|l| (l, p))) else { return };

    // The port is bound, so the browser can start right away; its first request waits in the
    // listen queue for the few milliseconds it takes to load the data.
    if !serve_only && window {
        open_window(&url(port));
    }

    let data_label = data_path.as_deref().or(home.as_deref()).map(|p| p.display().to_string()).unwrap_or_default();
    let (store, state, warning, embedded, fatal) = match (data_path, home) {
        (Some(path), _) => {
            let (store, state, warning) = Store::open_file(path);
            (store, state, warning, false, None)
        }
        (None, Some(home)) => match Embedded::open(home, in_place) {
            Ok((e, state, warning)) => (Store::Embedded(Box::new(e)), state, warning, true, None),
            Err(msg) => (Store::Closed, default_state(), None, true, Some(msg)),
        },
        (None, None) => return,
    };
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) ^ ((std::process::id() as u64) << 32) | 1;
    let app = Arc::new(App {
        inner: Mutex::new(Inner { state, random: RandomResult::default() }),
        store: Mutex::new(store),
        data_label,
        identity,
        embedded,
        warning: Mutex::new(warning),
        fatal,
        port,
        alive: AtomicI32::new(0),
        ever_alive: AtomicBool::new(false),
        closing: AtomicBool::new(false),
        started: Instant::now(),
        last_seen: AtomicU64::new(0),
        rev: AtomicU64::new(0),
        nonce: seed.rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15,
        rng: AtomicU64::new(seed),
    });
    {
        let mut inner = app.inner.lock().unwrap();
        let stats = compute(&inner.state);
        inner.random = app.roll(&inner.state, &stats);
    }

    if !serve_only {
        // The program ends once every window is gone and none has been heard from for a few
        // seconds (a window that lost its connection is back within one), or when no window
        // ever attached (the browser failed to start).
        let a = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(250));
            let now = a.started.elapsed().as_millis() as u64;
            if a.ever_alive.load(Ordering::SeqCst) {
                if a.alive.load(Ordering::SeqCst) <= 0 && now.saturating_sub(a.last_seen.load(Ordering::SeqCst)) >= 2500 {
                    shutdown(&a);
                }
            } else if now >= 180_000 {
                shutdown(&a);
            }
        });
    }
    if embedded {
        // rewrite the program file shortly after the last change, off the request path
        let a = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            if let Ok(mut store) = a.store.lock() {
                if let Store::Embedded(e) = &mut *store {
                    if e.due() {
                        e.flush();
                    }
                }
            }
        });
    }

    for stream in listener.incoming().flatten() {
        let app = app.clone();
        std::thread::spawn(move || handle(stream, app));
    }
}
