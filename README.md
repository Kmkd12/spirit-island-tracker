# Spirit Island Tracker

A small Windows program for recording your games of the board game *Spirit Island* and
looking at the statistics: win rates, scores, difficulty, which spirits, adversaries and
scenarios you have played, and in which combinations.

It is a single `.exe`. There is nothing to install, and your games are stored inside the
program file itself, so that one file is all there is to keep, back up or move.

> **This project was written entirely by AI.** Every line of the code, the user interface,
> the tests and this README was produced by an AI model (Anthropic's Claude, working in
> Claude Code). No part of it was written by hand. See
> [Written by AI](#written-by-ai) below.

## Written by AI

This is stated up front so that nobody has to find it out later:

- **All of it is AI output.** The Rust code, the HTML/CSS/JavaScript interface, the test
  scripts, the commit messages and this page were written by Claude. The repository owner
  wrote none of it and makes no claim to have.
- **The owner's part** was to say what the program should do, choose between the options
  the AI proposed, and use the result to record their own games.
- **Nobody has reviewed the code by hand.** What stands behind it is testing: the
  comparison against Excel described under
  [How closely it follows the workbook](#how-closely-it-follows-the-workbook), automated
  tests of saving, crash recovery and updating, and ordinary use. Treat it accordingly.
- **The original design is human work, and not this project's.** The workbook this program
  adapts was made by the people credited in the next section. The AI re-implemented their
  spreadsheet as a program; it did not come up with the tracker.

If you prefer not to use AI-written software, this project is not for you, and that is a
perfectly fine choice. Bug reports about what the program does are welcome. Objections to
the fact that it was written by AI are not something this repository can act on.

## Where this comes from

**This program is an adaptation of the "Spirit Island Tracker" Excel workbook by
BoardGameGeek user thepov**, whose layout in turn builds on the work of BoardGameGeek user
MaxRE (as the workbook itself says).

The statistics, the difficulty and score rules, the randomizer and the list of game content
all follow that workbook. The idea, the design and the formulas are theirs. This project only
re-implements them as a program, because the workbook holds roughly 900,000 formulas and
can take a minute or more to open and recalculate. The workbook is not included in this
repository. Mistakes in the adaptation come from this project, not from the original
authors.

*Spirit Island* is a game by R. Eric Reuss, published by Greater Than Games. This is an
unofficial, fan-made tool and is not affiliated with or endorsed by them. The names of
spirits, aspects, adversaries and scenarios are used only to identify game content.

## What it does

- **Games**: record each game: date, up to six players with their spirits and aspects, one
  or two adversaries with levels, scenario, thematic map, win or loss, how the game ended,
  and notes. Difficulty and score are calculated from the usual rules; a score can also be
  typed in by hand.
- **Randomizer**: draws an adversary, a scenario and spirits for the next game, favouring
  what you have played, won and scored least with.
- **Overview**: how much of the game you have tried, adversary levels beaten, how games
  ended, results by difficulty and by number of spirits, streaks and averages.
- **Spirits, Adversaries, Scenarios, Players**: games, wins, win rate, hardest win, best and
  average score and date last played for each, with a notes column of your own.
- **Combinations**: heat maps for spirit pairs, adversary × spirit, scenario × spirit,
  adversary × scenario, all three together, and player × spirit.
- **Content**: switch on the sets you own, and add new or home-made spirits, aspects,
  adversaries and scenarios yourself. Renaming something renames it in your games too.

## Using it

Requirements: Windows 10 or 11 with Microsoft Edge or Google Chrome (the program shows its
interface in a browser window without the browser's toolbars; without either it falls back
to your default browser).

1. Download `Spirit.Island.Tracker.exe` from the
   [Releases](https://github.com/Kmkd12/spirit-island-tracker/releases) page and put it
   wherever you like. You can rename it.
2. Double-click it. The program is not code-signed, so Windows SmartScreen may ask for
   confirmation the first time.
3. Record games. Everything is saved as you type.

The program only listens on the local machine (`127.0.0.1`) and never contacts the internet.

### Where the data lives

Your data is appended to the program file. A running program cannot rewrite its own file,
so a double-click starts a copy of the program from
`%LOCALAPPDATA%\Spirit Island Tracker\`, and that copy rewrites the original file about a
second after each change. The same folder holds a small journal (so a crash or power cut
right after a change loses nothing) and a backup copy of the data.

*Help → Your data* in the program can save a copy of the data as a plain JSON file, save
the previous session's data, and load a copy back in.

### Updating to a newer version

Do **not** copy a new `.exe` over the old one: the old file is where your data is. Close
the tracker and let the new version install itself over the old file instead, which keeps
the data:

```powershell
& ".\Spirit.Island.Tracker.exe" --install "C:\path\to\your\Spirit Island Tracker.exe"
```

### Command line

| Option | What it does |
| --- | --- |
| `--install <target.exe>` | Put this version at `<target.exe>`, keeping the data that file holds |
| `--export <tracker.exe> <out.json>` | Write the data inside a program file to a JSON file |
| `--export-prev <tracker.exe> <out.json>` | The same for the previous session's data |
| `--data <file.json>` | Keep the data in a plain JSON file instead of in the program file |
| `--port <n>` | First port to try (default 47615; the next 19 are tried if it is taken) |
| `--serve` | Serve without opening a window and without exiting when windows close |

## Building

You need [Rust](https://www.rust-lang.org/tools/install) (stable) on Windows.

```powershell
cargo build --release
```

The result is `target\release\spirit-island-tracker.exe`. The only dependencies are `serde`
and `serde_json`; the HTTP server is written on the standard library and the interface is a
single HTML file compiled into the executable.

| Path | Contents |
| --- | --- |
| `src/engine.rs` | Data model, statistics and randomizer, following the workbook's formulas |
| `src/main.rs` | Storage inside the program file, the local HTTP server, starting the window |
| `src/default_state.json` | The content lists and settings a new tracker starts with |
| `ui/index.html` | The whole user interface (HTML, CSS and JavaScript in one file) |
| `tests/` | Scripts and test games used to check the engine against Excel |

## How closely it follows the workbook

The engine was checked against Excel itself: generated test games (three variants of a
62-game set, in `tests/data`) were filled into copies of the workbook through Excel,
recalculated, and about 230,000 resulting cells were compared with the engine's output
without a mismatch. The scripts in `tests/` did this; they need Excel and a copy of the
original workbook, which is not included here.

Since then the program deliberately departs from the workbook in a few places:

- A game without any spirit is not counted anywhere (the workbook still counted its
  adversary and scenario).
- The same adversary entered in both adversary slots is averaged once.
- Average score, date last played, the Overview and Players pages, the player × spirit
  grid, "how it ended", per-game notes and hand-typed scores are additions that the
  workbook does not have.
- The workbook's images are left out.

## Credits

- This program (code, interface, tests, documentation): written by AI — Anthropic's Claude,
  in Claude Code — at the direction of the repository owner.
- Original "Spirit Island Tracker" Excel workbook: BoardGameGeek user **thepov**.
- Layout and formatting that workbook builds on: BoardGameGeek user **MaxRE**.
- *Spirit Island*: R. Eric Reuss, Greater Than Games.
