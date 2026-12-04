//! Data model and statistics engine.
//!
//! Every number here reproduces a formula of the original "Spirit Island Tracker" workbook
//! (Games / Games Analysis / the statistics sheets / Randomizer), including its quirks:
//! case-insensitive name matching, MAXIFS returning 0 when nothing matches, both Adversary
//! slots counting, and so on.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn lc(s: &str) -> String {
    s.to_lowercase()
}

// ───────────────────────────── persisted state ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// "Separate" or "Combine"
    pub aspects: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { aspects: "Separate".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SetRow {
    pub name: String,
    pub owned: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SpiritRow {
    pub name: String,
    pub set: String,
    pub image: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AspectRow {
    pub name: String,
    pub spirit: String,
    pub set: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AdversaryRow {
    pub name: String,
    pub set: String,
    pub image: String,
    /// difficulty for levels 0..=6
    pub diff: Vec<Option<f64>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ScenarioRow {
    pub name: String,
    pub set: String,
    pub image: String,
    pub diff: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Content {
    pub sets: Vec<SetRow>,
    pub spirits: Vec<SpiritRow>,
    pub aspects: Vec<AspectRow>,
    pub adversaries: Vec<AdversaryRow>,
    pub scenarios: Vec<ScenarioRow>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Player {
    pub name: String,
    pub spirit: String,
    pub aspect: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Game {
    pub date: String,
    pub players: Vec<Player>,
    pub thematic: bool,
    pub adv1: String,
    pub lvl1: Option<f64>,
    pub adv2: String,
    pub lvl2: Option<f64>,
    pub scenario: String,
    pub diff_mod: Option<f64>,
    pub win: bool,
    pub used: Option<f64>,
    pub left: Option<f64>,
    pub dahan: Option<f64>,
    pub blight: Option<f64>,
    pub score_mod: Option<f64>,
    /// Score typed in by hand; replaces the calculated score when present.
    pub score_manual: Option<f64>,
    /// How the game ended (picked from a list in the UI); information only.
    pub ending: String,
    /// Free text about the game; information only.
    pub notes: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Notes {
    pub spirits: HashMap<String, String>,
    pub adversaries: HashMap<String, String>,
    pub scenarios: HashMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct RandomizerSettings {
    pub adversary: bool,
    pub scenario: bool,
    pub spirits: f64,
}
impl Default for RandomizerSettings {
    fn default() -> Self {
        RandomizerSettings { adversary: true, scenario: false, spirits: 2.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    pub content: Content,
    pub games: Vec<Game>,
    pub notes: Notes,
    pub randomizer: RandomizerSettings,
    pub views: HashMap<String, String>,
}

// ───────────────────────────── computed output ─────────────────────────────

#[derive(Serialize, Default)]
pub struct AspectOption {
    pub name: String,
    pub spirit: String,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lists {
    /// owned Spirits, sorted (Games drop-down)
    pub spirits: Vec<String>,
    /// owned Aspects, sorted by Aspect name (Games drop-down)
    pub aspects: Vec<AspectOption>,
    /// Spirits plus "Spirit - Aspect" entries (statistics rows / columns)
    pub names: Vec<String>,
    pub adversaries: Vec<String>,
    pub scenarios: Vec<String>,
    /// Content "Include" columns, aligned with the content tables
    pub spirit_include: Vec<bool>,
    pub aspect_include: Vec<bool>,
    pub adversary_include: Vec<bool>,
    pub scenario_include: Vec<bool>,
}

#[derive(Serialize, Default)]
pub struct GameCalc {
    pub players: u32,
    pub difficulty: Option<f64>,
    pub score: Option<f64>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SpiritStat {
    pub name: String,
    /// "Image" link target when the entry is a Spirit of the Content table
    pub image: Option<String>,
    /// text shown in the first column when there is no image (the Aspect name)
    pub label: String,
    pub games: f64,
    pub wins: f64,
    pub rate: f64,
    pub max_diff: f64,
    pub max_score: f64,
    /// average score of the games counted here (not in the workbook)
    pub avg_score: Option<f64>,
    /// date of the latest game counted here, "" when none has a date (not in the workbook)
    pub last: String,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AdversaryStat {
    pub name: String,
    pub image: Option<String>,
    pub games: f64,
    pub wins: f64,
    pub rate: f64,
    pub max_lvl: f64,
    pub max_win_lvl: f64,
    pub diff: Vec<Option<f64>>,
    pub max_score: f64,
    /// average score of the games counted here (not in the workbook)
    pub avg_score: Option<f64>,
    /// date of the latest game counted here, "" when none has a date (not in the workbook)
    pub last: String,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioStat {
    pub name: String,
    pub image: Option<String>,
    pub games: f64,
    pub wins: f64,
    pub rate: f64,
    pub diff: Option<f64>,
    pub max_score: f64,
    /// average score of the games counted here (not in the workbook)
    pub avg_score: Option<f64>,
    /// date of the latest game counted here, "" when none has a date (not in the workbook)
    pub last: String,
}

/// A statistics grid, row-major. `hi` is Highest Difficulty or Highest Level depending on the page.
#[derive(Serialize, Default)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    /// empty = every cell valid; otherwise 0 marks a "-" cell
    pub valid: Vec<u8>,
    pub plays: Vec<f64>,
    pub wins: Vec<f64>,
    pub hi: Vec<f64>,
    pub score: Vec<f64>,
    pub rate: Vec<String>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub lists: Lists,
    pub games: Vec<GameCalc>,
    pub spirits: Vec<SpiritStat>,
    pub spirit_combos: Matrix,
    pub adversaries: Vec<AdversaryStat>,
    pub adversary_combos: Matrix,
    pub scenarios: Vec<ScenarioStat>,
    pub scenario_combos: Matrix,
    pub adv_sce: Matrix,
    /// rows = Adversary x Scenario (Adversary outer), cols = names
    pub sas: Matrix,
    #[serde(skip)]
    pub bases: Vec<String>,
}

/// MAXIFS accumulator: 0 when no numeric value matched.
#[derive(Clone, Copy)]
struct Mx {
    has: bool,
    max: f64,
}
impl Mx {
    const NEW: Mx = Mx { has: false, max: 0.0 };
    #[inline]
    fn add(&mut self, v: f64) {
        if !self.has || v > self.max {
            self.max = v;
        }
        self.has = true;
    }
    #[inline]
    fn add_opt(&mut self, v: Option<f64>) {
        if let Some(v) = v {
            self.add(v);
        }
    }
    #[inline]
    fn value(&self) -> f64 {
        if self.has {
            self.max
        } else {
            0.0
        }
    }
}

/// Score total and latest date of the games counted for one row.
#[derive(Clone, Default)]
struct Extra {
    sum: f64,
    cnt: f64,
    last: String,
}
impl Extra {
    fn add(&mut self, score: Option<f64>, date: &str) {
        if let Some(s) = score {
            self.sum += s;
            self.cnt += 1.0;
        }
        // only yyyy-mm-dd dates, which compare as text
        let b = date.as_bytes();
        if b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) && date > self.last.as_str() {
            self.last = date.to_string();
        }
    }
    fn avg(&self) -> Option<f64> {
        if self.cnt > 0.0 {
            Some(self.sum / self.cnt)
        } else {
            None
        }
    }
}

/// Counters for one Adversary slot (identity 1 or identity 2).
#[derive(Clone, Copy)]
struct Slot {
    plays: f64,
    wins: f64,
    hi_win: Mx,
    score: Mx,
}
impl Slot {
    const NEW: Slot = Slot { plays: 0.0, wins: 0.0, hi_win: Mx::NEW, score: Mx::NEW };
}

fn round_down(x: f64, decimals: i32) -> f64 {
    let m = 10f64.powi(decimals);
    let y = x * m;
    // same tolerance Excel applies to values a hair below a boundary (e.g. 28.999999999999996)
    let y = if y >= 0.0 { (y + 1e-9).floor() } else { (y - 1e-9).ceil() };
    y / m
}

fn round_up_away(x: f64) -> f64 {
    if x >= 0.0 {
        (x - 1e-9).ceil()
    } else {
        (x + 1e-9).floor()
    }
}

/// Excel "General" text of a number, as produced by CONCATENATE.
pub fn fmt_num(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        let s = format!("{:.9}", x);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn rate_text(wins: f64, plays: f64, decimals: i32, open: &str) -> String {
    let pct = if plays == 0.0 { 0.0 } else { wins / plays * 100.0 };
    format!("{}%\n{}{}/{})", fmt_num(round_down(pct, decimals)), open, fmt_num(wins), fmt_num(plays))
}

fn base_of(name: &str) -> String {
    match name.find(" - ") {
        Some(i) => lc(&name[..i]),
        None => lc(name),
    }
}

struct Lookup<'a> {
    content: &'a Content,
}
impl<'a> Lookup<'a> {
    fn set_owned(&self, set: &str) -> bool {
        if set.is_empty() {
            return false;
        }
        let k = lc(set);
        self.content.sets.iter().find(|s| lc(&s.name) == k).map(|s| s.owned).unwrap_or(false)
    }
    fn spirit(&self, name: &str) -> Option<&'a SpiritRow> {
        if name.is_empty() {
            return None;
        }
        let k = lc(name);
        self.content.spirits.iter().find(|s| lc(&s.name) == k)
    }
    fn adversary(&self, name: &str) -> Option<&'a AdversaryRow> {
        if name.is_empty() {
            return None;
        }
        let k = lc(name);
        self.content.adversaries.iter().find(|s| lc(&s.name) == k)
    }
    fn scenario(&self, name: &str) -> Option<&'a ScenarioRow> {
        if name.is_empty() {
            return None;
        }
        let k = lc(name);
        self.content.scenarios.iter().find(|s| lc(&s.name) == k)
    }
    /// VLOOKUP(adversary, ADVERSARIES[], 4 + level, FALSE) with IFERROR(..., 0)
    fn adversary_diff(&self, name: &str, level: f64) -> f64 {
        match self.adversary(name) {
            Some(a) => {
                let i = level.trunc();
                if i < 0.0 {
                    return 0.0;
                }
                a.diff.get(i as usize).copied().flatten().unwrap_or(0.0)
            }
            None => 0.0,
        }
    }
    fn scenario_diff(&self, name: &str) -> f64 {
        self.scenario(name).and_then(|s| s.diff).unwrap_or(0.0)
    }
}

fn sorted_ci(mut v: Vec<String>) -> Vec<String> {
    v.sort_by_cached_key(|s| lc(s)); // stable: ties keep table order, like the workbook's rank formula
    v
}

pub fn compute(state: &State) -> Stats {
    let c = &state.content;
    let lk = Lookup { content: c };
    let combine = state.settings.aspects.eq_ignore_ascii_case("Combine");

    // ── lists (the Reference sheet) ──
    let spirit_include: Vec<bool> = c.spirits.iter().map(|s| !s.name.is_empty() && lk.set_owned(&s.set)).collect();
    let aspect_include: Vec<bool> = c
        .aspects
        .iter()
        .map(|a| !a.name.is_empty() && lk.set_owned(&a.set) && lk.spirit(&a.spirit).map(|s| lk.set_owned(&s.set)).unwrap_or(false))
        .collect();
    let adversary_include: Vec<bool> = c.adversaries.iter().map(|s| !s.name.is_empty() && lk.set_owned(&s.set)).collect();
    let scenario_include: Vec<bool> = c.scenarios.iter().map(|s| !s.name.is_empty() && lk.set_owned(&s.set)).collect();

    let spirits = sorted_ci(c.spirits.iter().zip(&spirit_include).filter(|(_, i)| **i).map(|(s, _)| s.name.clone()).collect());
    let mut aspects: Vec<&AspectRow> = c.aspects.iter().zip(&aspect_include).filter(|(_, i)| **i).map(|(a, _)| a).collect();
    aspects.sort_by_cached_key(|a| lc(&a.name));
    let adversaries = sorted_ci(c.adversaries.iter().zip(&adversary_include).filter(|(_, i)| **i).map(|(s, _)| s.name.clone()).collect());
    let scenarios = sorted_ci(c.scenarios.iter().zip(&scenario_include).filter(|(_, i)| **i).map(|(s, _)| s.name.clone()).collect());

    let mut candidates = spirits.clone();
    if !combine {
        candidates.extend(aspects.iter().map(|a| format!("{} - {}", a.spirit, a.name)));
    }
    let names = sorted_ci(candidates);
    let bases: Vec<String> = names.iter().map(|n| base_of(n)).collect();

    let n = names.len();
    let na = adversaries.len();
    let ns = scenarios.len();

    let mut name_idx: HashMap<String, Vec<usize>> = HashMap::with_capacity(n);
    for (i, nm) in names.iter().enumerate() {
        name_idx.entry(lc(nm)).or_default().push(i);
    }
    let adv_idx: HashMap<String, usize> = adversaries.iter().enumerate().rev().map(|(i, a)| (lc(a), i)).collect();
    let sce_idx: HashMap<String, usize> = scenarios.iter().enumerate().rev().map(|(i, a)| (lc(a), i)).collect();

    // ── accumulators ──
    let mut sp_games = vec![0f64; n];
    let mut sp_wins = vec![0f64; n];
    let mut sp_diff = vec![Mx::NEW; n];
    let mut sp_score = vec![Mx::NEW; n];
    let mut sp_extra = vec![Extra::default(); n];
    let mut ad_extra = vec![Extra::default(); na];
    let mut sc_extra = vec![Extra::default(); ns];

    let mut cb_plays = vec![0f64; n * n];
    let mut cb_wins = vec![0f64; n * n];
    let mut cb_diff = vec![Mx::NEW; n * n];
    let mut cb_score = vec![Mx::NEW; n * n];

    // per adversary, per slot
    let mut ad = vec![[Slot::NEW; 2]; na];
    let mut ad_lvl = vec![[Mx::NEW; 2]; na];
    let mut ac = vec![[Slot::NEW; 2]; na * n];

    let mut sc_games = vec![0f64; ns];
    let mut sc_wins = vec![0f64; ns];
    let mut sc_score = vec![Mx::NEW; ns];
    let mut scc_plays = vec![0f64; ns * n];
    let mut scc_wins = vec![0f64; ns * n];
    let mut scc_score = vec![Mx::NEW; ns * n];

    let mut asx = vec![[Slot::NEW; 2]; ns * na];

    // spirit-adversary-scenario: row = a * ns + s
    let sas_rows = na * ns;
    let mut sas = vec![[Slot::NEW; 2]; sas_rows * n];
    let mut sas_both_plays = vec![0f64; sas_rows * n];
    let mut sas_both_wins = vec![0f64; sas_rows * n];

    let mut games_out = Vec::with_capacity(state.games.len());
    let mut present: Vec<usize> = Vec::with_capacity(8);

    for g in &state.games {
        // Games sheet
        let players = g.players.iter().filter(|p| !p.spirit.is_empty()).count() as u32;
        let lvl1 = g.lvl1.unwrap_or(0.0);
        let lvl2 = g.lvl2.unwrap_or(0.0);
        let d1 = lk.adversary_diff(&g.adv1, lvl1);
        let d2 = lk.adversary_diff(&g.adv2, lvl2);
        let adv_diff = d1.max(d2) + round_up_away(d1.min(d2) / 2.0);
        let thematic = if g.thematic { 1.0 } else { 0.0 };
        let (difficulty, score) = if players == 0 {
            (None, None)
        } else {
            let pf = players as f64;
            let diff = g.diff_mod.unwrap_or(0.0) + thematic + adv_diff + lk.scenario_diff(&g.scenario);
            let core = if g.win {
                diff * 5.0 + g.left.unwrap_or(0.0) * 2.0 + 10.0
            } else {
                diff * 2.0 + g.used.unwrap_or(0.0)
            };
            let score = core + (g.dahan.unwrap_or(0.0) / pf).trunc() - (g.blight.unwrap_or(0.0) / pf).trunc() + g.score_mod.unwrap_or(0.0);
            (Some(diff), Some(g.score_manual.unwrap_or(score)))
        };
        games_out.push(GameCalc { players, difficulty, score });
        if players == 0 {
            // Not a game yet. (The workbook still counted its Adversary and Scenario; here a
            // game without a Spirit counts nowhere, as the user interface says.)
            continue;
        }

        // Games Analysis sheet
        present.clear();
        for p in &g.players {
            if p.spirit.is_empty() {
                continue;
            }
            let key = if combine || p.aspect.is_empty() { lc(&p.spirit) } else { lc(&format!("{} - {}", p.spirit, p.aspect)) };
            if let Some(v) = name_idx.get(&key) {
                for &i in v {
                    if !present.contains(&i) {
                        present.push(i);
                    }
                }
            }
        }
        present.sort_unstable();
        let win = g.win;
        let a1 = if g.adv1.is_empty() { None } else { adv_idx.get(&lc(&g.adv1)).copied() };
        let a2 = if g.adv2.is_empty() { None } else { adv_idx.get(&lc(&g.adv2)).copied() };
        let s = if g.scenario.is_empty() { None } else { sce_idx.get(&lc(&g.scenario)).copied() };
        let slots = [(a1, lvl1), (a2, lvl2)];

        for (k, &i) in present.iter().enumerate() {
            sp_games[i] += 1.0;
            sp_score[i].add_opt(score);
            sp_extra[i].add(score, &g.date);
            if win {
                sp_wins[i] += 1.0;
                sp_diff[i].add_opt(difficulty);
            }
            for &j in &present[k + 1..] {
                let x = i * n + j;
                cb_plays[x] += 1.0;
                cb_score[x].add_opt(score);
                if win {
                    cb_wins[x] += 1.0;
                    cb_diff[x].add_opt(difficulty);
                }
            }
            for (slot, &(a, lvl)) in slots.iter().enumerate() {
                if let Some(a) = a {
                    let e = &mut ac[a * n + i][slot];
                    e.plays += 1.0;
                    e.score.add_opt(score);
                    if win {
                        e.wins += 1.0;
                        e.hi_win.add(lvl);
                    }
                    if let Some(s) = s {
                        let e = &mut sas[(a * ns + s) * n + i][slot];
                        e.plays += 1.0;
                        e.score.add_opt(score);
                        if win {
                            e.wins += 1.0;
                            e.hi_win.add_opt(difficulty);
                        }
                    }
                }
            }
            if let (Some(x), Some(y), Some(s)) = (a1, a2, s) {
                if x == y {
                    let r = (x * ns + s) * n + i;
                    sas_both_plays[r] += 1.0;
                    if win {
                        sas_both_wins[r] += 1.0;
                    }
                }
            }
            if let Some(s) = s {
                let x = s * n + i;
                scc_plays[x] += 1.0;
                scc_score[x].add_opt(score);
                if win {
                    scc_wins[x] += 1.0;
                }
            }
        }

        for (slot, &(a, lvl)) in slots.iter().enumerate() {
            if let Some(a) = a {
                if slot == 0 || a1 != a2 {
                    ad_extra[a].add(score, &g.date); // once per game, also when both slots hold the same Adversary
                }
                let e = &mut ad[a][slot];
                e.plays += 1.0;
                e.score.add_opt(score);
                ad_lvl[a][slot].add(lvl);
                if win {
                    e.wins += 1.0;
                    e.hi_win.add(lvl);
                }
                if let Some(s) = s {
                    let e = &mut asx[s * na + a][slot];
                    e.plays += 1.0;
                    e.score.add_opt(score);
                    if win {
                        e.wins += 1.0;
                        e.hi_win.add(lvl);
                    }
                }
            }
        }
        if let Some(s) = s {
            sc_games[s] += 1.0;
            sc_score[s].add_opt(score);
            sc_extra[s].add(score, &g.date);
            if win {
                sc_wins[s] += 1.0;
            }
        }
    }

    // ── Spirits ──
    let spirit_stats: Vec<SpiritStat> = (0..n)
        .map(|i| {
            let name = &names[i];
            let row = lk.spirit(name);
            let label = match (row, name.find('-')) {
                (Some(_), _) => "Image".to_string(),
                (None, Some(p)) => name[p + 1..].chars().skip(1).collect(),
                (None, None) => String::new(),
            };
            SpiritStat {
                name: name.clone(),
                image: row.map(|r| r.image.clone()),
                label,
                games: sp_games[i],
                wins: sp_wins[i],
                rate: if sp_games[i] == 0.0 { 0.0 } else { sp_wins[i] / sp_games[i] },
                max_diff: sp_diff[i].value(),
                max_score: sp_score[i].value(),
                avg_score: sp_extra[i].avg(),
                last: sp_extra[i].last.clone(),
            }
        })
        .collect();

    // ── Spirit Combos ──
    let mut m = Matrix { rows: n, cols: n, valid: vec![0; n * n], plays: vec![0.0; n * n], wins: vec![0.0; n * n], hi: vec![0.0; n * n], score: vec![0.0; n * n], rate: Vec::with_capacity(n * n) };
    for i in 0..n {
        for j in 0..n {
            let x = i * n + j;
            if j > i && bases[i] != bases[j] {
                m.valid[x] = 1;
                m.plays[x] = cb_plays[x];
                m.wins[x] = cb_wins[x];
                m.hi[x] = cb_diff[x].value();
                m.score[x] = cb_score[x].value();
                m.rate.push(rate_text(cb_wins[x], cb_plays[x], 2, " ("));
            } else {
                m.rate.push("-".into());
            }
        }
    }
    let spirit_combos = m;

    // helper for the "both slots" pages: 0 when nothing matched, otherwise the max over the slots that matched
    let two_slot_max = |cnt: [f64; 2], v: [Mx; 2]| -> f64 {
        if cnt[0] + cnt[1] == 0.0 {
            0.0
        } else {
            let a = if cnt[0] == 0.0 { f64::NEG_INFINITY } else { v[0].value() };
            let b = if cnt[1] == 0.0 { f64::NEG_INFINITY } else { v[1].value() };
            a.max(b)
        }
    };

    // ── Adversaries ──
    let adversary_stats: Vec<AdversaryStat> = (0..na)
        .map(|a| {
            let name = &adversaries[a];
            let row = lk.adversary(name);
            let e = &ad[a];
            let games = e[0].plays + e[1].plays;
            let wins = e[0].wins + e[1].wins;
            AdversaryStat {
                name: name.clone(),
                image: row.map(|r| r.image.clone()),
                games,
                wins,
                rate: if games == 0.0 { 0.0 } else { wins / games },
                max_lvl: ad_lvl[a][0].value().max(ad_lvl[a][1].value()),
                max_win_lvl: e[0].hi_win.value().max(e[1].hi_win.value()),
                diff: (0..7).map(|l| row.and_then(|r| r.diff.get(l).copied().flatten())).collect(),
                max_score: e[0].score.value().max(e[1].score.value()),
                avg_score: ad_extra[a].avg(),
                last: ad_extra[a].last.clone(),
            }
        })
        .collect();

    // ── Adversary Combos (rows = adversaries, cols = names) ──
    let build_slots = |rows: usize, cols: usize, cells: &[[Slot; 2]]| -> Matrix {
        let len = rows * cols;
        let mut m = Matrix { rows, cols, valid: Vec::new(), plays: Vec::with_capacity(len), wins: Vec::with_capacity(len), hi: Vec::with_capacity(len), score: Vec::with_capacity(len), rate: Vec::with_capacity(len) };
        for e in cells {
            let plays = e[0].plays + e[1].plays;
            let wins = e[0].wins + e[1].wins;
            m.plays.push(plays);
            m.wins.push(wins);
            m.hi.push(two_slot_max([e[0].wins, e[1].wins], [e[0].hi_win, e[1].hi_win]));
            m.score.push(two_slot_max([e[0].plays, e[1].plays], [e[0].score, e[1].score]));
            m.rate.push(rate_text(wins, plays, 0, " ("));
        }
        m
    };
    let adversary_combos = build_slots(na, n, &ac);
    let adv_sce = build_slots(ns, na, &asx);

    // ── Scenarios ──
    let scenario_stats: Vec<ScenarioStat> = (0..ns)
        .map(|s| {
            let name = &scenarios[s];
            let row = lk.scenario(name);
            ScenarioStat {
                name: name.clone(),
                image: row.map(|r| r.image.clone()),
                games: sc_games[s],
                wins: sc_wins[s],
                rate: if sc_games[s] == 0.0 { 0.0 } else { sc_wins[s] / sc_games[s] },
                diff: row.and_then(|r| r.diff),
                max_score: sc_score[s].value(),
                avg_score: sc_extra[s].avg(),
                last: sc_extra[s].last.clone(),
            }
        })
        .collect();
    let scenario_combos = Matrix {
        rows: ns,
        cols: n,
        valid: Vec::new(),
        rate: (0..ns * n).map(|x| rate_text(scc_wins[x], scc_plays[x], 0, " (")).collect(),
        hi: Vec::new(),
        score: scc_score.iter().map(|m| m.value()).collect(),
        plays: scc_plays,
        wins: scc_wins,
    };

    // ── Spirit-Adversary-Scenario ──
    let len = sas_rows * n;
    let mut m = Matrix { rows: sas_rows, cols: n, valid: Vec::new(), plays: Vec::with_capacity(len), wins: Vec::with_capacity(len), hi: Vec::with_capacity(len), score: Vec::with_capacity(len), rate: Vec::with_capacity(len) };
    for (x, e) in sas.iter().enumerate() {
        let plays = e[0].plays + e[1].plays - sas_both_plays[x];
        let wins = e[0].wins + e[1].wins - sas_both_wins[x];
        let pick = |c0: f64, c1: f64, v0: Mx, v1: Mx| -> f64 {
            if c0 == 0.0 {
                v1.value()
            } else if c1 == 0.0 {
                v0.value()
            } else {
                v0.value().max(v1.value())
            }
        };
        m.plays.push(plays);
        m.wins.push(wins);
        m.hi.push(pick(e[0].wins, e[1].wins, e[0].hi_win, e[1].hi_win));
        m.score.push(pick(e[0].plays, e[1].plays, e[0].score, e[1].score));
        m.rate.push(rate_text(wins, plays, 2, "("));
    }

    Stats {
        lists: Lists {
            spirits,
            aspects: aspects.iter().map(|a| AspectOption { name: a.name.clone(), spirit: a.spirit.clone() }).collect(),
            names,
            adversaries,
            scenarios,
            spirit_include,
            aspect_include,
            adversary_include,
            scenario_include,
        },
        games: games_out,
        spirits: spirit_stats,
        spirit_combos,
        adversaries: adversary_stats,
        adversary_combos,
        scenarios: scenario_stats,
        scenario_combos,
        adv_sce,
        sas: m,
        bases,
    }
}

// ───────────────────────────── Randomizer ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RandomResult {
    pub adversary: String,
    pub scenario: String,
    /// always 6 entries; "" where no Spirit is drawn
    pub spirits: Vec<String>,
    /// Game Difficulty for Base, Level 1 .. Level 6
    pub difficulty: Vec<f64>,
}

/// Adjusted play weights of one randomizer run (the hidden weight columns of the workbook).
#[derive(Serialize, Default, Debug)]
pub struct Trace {
    pub adversary: Vec<f64>,
    pub scenario: Vec<f64>,
    pub spirits: Vec<Vec<f64>>,
}

/// VLOOKUP(RAND() * total, cumulative, .., TRUE): weighted choice, None when the total is not positive.
fn weighted_pick(weights: &[f64], r: f64) -> Option<usize> {
    let total: f64 = weights.iter().sum();
    if !(total > 0.0) {
        return None;
    }
    let x = r * total;
    let mut cum = 0.0;
    let mut chosen = None;
    for (i, w) in weights.iter().enumerate() {
        if cum <= x {
            chosen = Some(i);
        }
        cum += w;
    }
    chosen
}

/// Weight minus the column minimum plus 10. Blank rows of the workbook hold 0, so 0 always takes part in the minimum.
fn adjust(raw: &[Option<f64>]) -> Vec<f64> {
    let min = raw.iter().flatten().fold(0.0f64, |m, v| m.min(*v));
    raw.iter().map(|w| w.map(|v| v - min + 10.0).unwrap_or(0.0)).collect()
}

/// Draw a setup. `forced` replaces the random draws (used to check the weights against the workbook).
pub fn randomize(state: &State, st: &Stats, rng: &mut dyn FnMut() -> f64, forced: Option<&RandomResult>, mut trace: Option<&mut Trace>) -> RandomResult {
    let lk = Lookup { content: &state.content };
    let n = st.lists.names.len();
    let na = st.lists.adversaries.len();
    let rs = &state.randomizer;
    let find = |list: &[String], name: &str| -> Option<usize> {
        if name.is_empty() {
            return None;
        }
        let k = lc(name);
        list.iter().position(|x| lc(x) == k)
    };

    // Adversary
    let raw: Vec<Option<f64>> = st.adversaries.iter().map(|a| Some(-a.games - a.wins - a.max_win_lvl - a.max_score / 5.0)).collect();
    let w = adjust(&raw);
    let adv: Option<usize> = match forced {
        Some(f) => find(&st.lists.adversaries, &f.adversary),
        None => {
            if rs.adversary {
                weighted_pick(&w, rng())
            } else {
                None
            }
        }
    };
    if let Some(t) = trace.as_deref_mut() {
        t.adversary = w;
    }

    // Scenario: overall plays plus plays against the chosen Adversary
    let raw: Vec<Option<f64>> = st
        .scenarios
        .iter()
        .enumerate()
        .map(|(s, row)| {
            let mut v = -row.games - row.wins - row.max_score / 10.0;
            if rs.adversary {
                match adv {
                    Some(a) => {
                        let x = s * na + a;
                        v += -st.adv_sce.plays[x] - st.adv_sce.wins[x] - st.adv_sce.score[x] / 10.0;
                    }
                    None => v = 0.0, // the workbook's lookup fails and IFERROR turns the whole weight into 0
                }
            }
            Some(v)
        })
        .collect();
    let w = adjust(&raw);
    let sce: Option<usize> = match forced {
        Some(f) => find(&st.lists.scenarios, &f.scenario),
        None => {
            if rs.scenario {
                weighted_pick(&w, rng())
            } else {
                None
            }
        }
    };
    if let Some(t) = trace.as_deref_mut() {
        t.scenario = w;
    }

    // Spirits: overall + with the chosen Adversary + with the chosen Scenario, then against each Spirit already drawn
    let mut raw: Vec<Option<f64>> = (0..n)
        .map(|i| {
            let s = &st.spirits[i];
            let mut v = -s.games - s.wins - s.max_diff - s.max_score / 5.0;
            if let Some(a) = adv {
                let x = a * n + i;
                v += -st.adversary_combos.plays[x] - st.adversary_combos.wins[x] - st.adversary_combos.score[x] / 5.0;
            }
            if let Some(sc) = sce {
                let x = sc * n + i;
                v += -st.scenario_combos.plays[x] - st.scenario_combos.wins[x] - st.scenario_combos.score[x] / 10.0;
            }
            Some(v)
        })
        .collect();
    let count = rs.spirits;
    let mut picks: Vec<String> = Vec::with_capacity(6);
    let mut prev: Option<usize> = None;
    for k in 0..6usize {
        if k > 0 {
            if let Some(p) = prev {
                for i in 0..n {
                    raw[i] = match raw[i] {
                        Some(v) if st.bases[i] != st.bases[p] => {
                            let x = i.min(p) * n + i.max(p);
                            Some(v - st.spirit_combos.plays[x] - st.spirit_combos.wins[x] - st.spirit_combos.score[x] / 5.0)
                        }
                        _ => None, // "Do not use"
                    };
                }
            }
        }
        let w = adjust(&raw);
        let pick: Option<usize> = match forced {
            Some(f) => f.spirits.get(k).and_then(|nm| find(&st.lists.names, nm)),
            None => {
                if count < (k + 1) as f64 {
                    None
                } else {
                    weighted_pick(&w, rng())
                }
            }
        };
        if let Some(t) = trace.as_deref_mut() {
            t.spirits.push(w);
        }
        picks.push(pick.map(|i| st.lists.names[i].clone()).unwrap_or_default());
        prev = pick;
    }

    let adv_name = adv.map(|a| st.lists.adversaries[a].clone()).unwrap_or_default();
    let sce_name = sce.map(|s| st.lists.scenarios[s].clone()).unwrap_or_default();
    let sd = if sce_name.is_empty() { 0.0 } else { lk.scenario_diff(&sce_name) };
    let difficulty = (0..7).map(|l| (if adv_name.is_empty() { 0.0 } else { lk.adversary_diff(&adv_name, l as f64) }) + sd).collect();
    RandomResult { adversary: adv_name, scenario: sce_name, spirits: picks, difficulty }
}
