"""Compare the Rust engine's output with the values Excel calculated for the same games."""
import sys, json, re

dump_dir, stats_path, state_path, gap_index = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
out = json.load(open(stats_path, encoding="utf-8"))
st, trace = out["stats"], out["trace"]
state = json.load(open(state_path, encoding="utf-8"))


def col2num(c):
    n = 0
    for ch in c:
        n = n * 26 + ord(ch) - 64
    return n


def load(name):
    cells = {}
    with open(f"{dump_dir}/{name}.tsv", encoding="utf-8") as f:
        for line in f:
            ref, t, formula, val = line.rstrip("\n").split("\t")
            m = re.match(r"([A-Z]+)(\d+)$", ref)
            cells[(int(m.group(2)), col2num(m.group(1)))] = (t, val.replace("\\n", "\n"))
    return cells


total = bad = 0
examples = {}


def check(section, where, excel, mine):
    """excel = (type, text) or None; mine = number, string or None (blank)"""
    global total, bad
    total += 1
    t, v = excel if excel else ("", "")
    ok = False
    if mine is None or mine == "":
        ok = v == ""
    elif isinstance(mine, str):
        ok = v == mine
    else:
        try:
            ok = t not in ("s", "str") or True
            ok = abs(float(v) - float(mine)) < 1e-9
        except ValueError:
            ok = False
    if not ok:
        bad += 1
        examples.setdefault(section, [])
        if len(examples[section]) < 6:
            examples[section].append(f"{where}: excel={v!r} mine={mine!r}")


L = st["lists"]
names, advs, sces = L["names"], L["adversaries"], L["scenarios"]
n, na, ns = len(names), len(advs), len(sces)

# Reference lists
ref = load("Reference")
for i in range(249):
    check("names", f"C{i+2}", ref.get((i + 2, 3)), names[i] if i < n else "")
for i in range(49):
    check("adversary list", f"J{i+2}", ref.get((i + 2, 10)), advs[i] if i < na else "")
for i in range(69):
    check("scenario list", f"L{i+2}", ref.get((i + 2, 12)), sces[i] if i < ns else "")
for i in range(99):
    check("spirit list", f"E{i+2}", ref.get((i + 2, 5)), L["spirits"][i] if i < len(L["spirits"]) else "")
for i in range(69):
    check("aspect list", f"G{i+2}", ref.get((i + 2, 7)), L["aspects"][i]["name"] if i < len(L["aspects"]) else "")

# Games
g = load("Games")
for k, calc in enumerate(st["games"]):
    row = 3 + k + (1 if k >= gap_index else 0)
    check("game players", f"AW{row}", g.get((row, col2num("AW"))), calc["players"])
    check("game difficulty", f"AJ{row}", g.get((row, col2num("AJ"))), calc["difficulty"])
    check("game score", f"AQ{row}", g.get((row, col2num("AQ"))), calc["score"])

# Spirits
sp = load("Spirits")
for i, r in enumerate(st["spirits"]):
    row = 3 + i
    check("spirits", f"A{row}", sp.get((row, 1)), r["label"])
    check("spirits", f"B{row}", sp.get((row, 2)), r["name"])
    for c, k in zip("CDEFG", ["games", "wins", "rate", "maxDiff", "maxScore"]):
        check("spirits", f"{c}{row}", sp.get((row, col2num(c))), r[k])


def matrix(section, sheet, m, key, rows, cols, r0=2, c0=2):
    cells = load(sheet)
    arr = m[key]
    valid = m["valid"]
    for r in range(rows):
        for c in range(cols):
            x = r * cols + c
            mine = arr[x] if (not valid or valid[x]) else "-"
            check(section, f"{sheet}!R{r+r0}C{c+c0}", cells.get((r + r0, c + c0)), mine)


m = st["spiritCombos"]
for sheet, key in [("Spirit_Combo_Plays", "plays"), ("Spirit_Combo_Wins", "wins"), ("Spirit_Combo_Highest_Difficulty", "hi"), ("Spirit_Combo_Highest_Score", "score"), ("Spirit_Combo_Win_Rate", "rate")]:
    matrix("spirit combos " + key, sheet, m, key, n, n)

ad = load("Adversaries")
for i, r in enumerate(st["adversaries"]):
    row = 3 + i
    check("adversaries", f"B{row}", ad.get((row, 2)), r["name"])
    for c, k in zip("CDEFGO", ["games", "wins", "rate", "maxLvl", "maxWinLvl", "maxScore"]):
        check("adversaries", f"{c}{row}", ad.get((row, col2num(c))), r[k])
    for l in range(7):
        check("adversaries", f"diff{l} row {row}", ad.get((row, 8 + l)), r["diff"][l])
m = st["adversaryCombos"]
for sheet, key in [("Adversary_Plays", "plays"), ("Adversary_Wins", "wins"), ("Adversary_Highest_Level", "hi"), ("Adversary_Highest_Score", "score"), ("Adversary_Win_Rate", "rate")]:
    matrix("adversary combos " + key, sheet, m, key, na, n)

sc = load("Scenarios")
for i, r in enumerate(st["scenarios"]):
    row = 3 + i
    check("scenarios", f"B{row}", sc.get((row, 2)), r["name"])
    for c, k in zip("CDEFG", ["games", "wins", "rate", "diff", "maxScore"]):
        check("scenarios", f"{c}{row}", sc.get((row, col2num(c))), r[k])
m = st["scenarioCombos"]
for sheet, key in [("Scenario_Plays", "plays"), ("Scenario_Wins", "wins"), ("Scenario_Highest_Score", "score"), ("Scenario_Win_Rate", "rate")]:
    matrix("scenario combos " + key, sheet, m, key, ns, n)
m = st["advSce"]
for sheet, key in [("AdvSce_Plays", "plays"), ("AdvSce_Wins", "wins"), ("AdvSce_Highest_Level", "hi"), ("AdvSce_Highest_Score", "score"), ("AdvSce_Win_Rate", "rate")]:
    matrix("adv-sce " + key, sheet, m, key, ns, na)

# Spirit-Adversary-Scenario: calculation blocks at rows 140 / 271 / 402 / 533, visible block at row 6
sas = load("Spirit_Adversary_Scenario_Combo")
m = st["sas"]
rows = min(m["rows"], 128)
for r in range(rows):
    a, s = divmod(r, ns)
    check("sas labels", f"A{r+6}", sas.get((r + 6, 1)), advs[a])
    check("sas labels", f"B{r+6}", sas.get((r + 6, 2)), sces[s])
    for c in range(n):
        x = r * n + c
        for base, key in [(140, "plays"), (271, "wins"), (402, "hi"), (533, "score")]:
            check("sas " + key, f"R{r+base}C{c+3}", sas.get((r + base, c + 3)), m[key][x])
        check("sas visible (Plays)", f"R{r+6}C{c+3}", sas.get((r + 6, c + 3)), m["plays"][x])

# Randomizer weights for the picks Excel had on screen when it saved
if trace["adversary"]:
    for i, w in enumerate(trace["adversary"]):
        check("weights adversary", f"R{i+3}", ad.get((i + 3, col2num("R"))), w)
    for i, w in enumerate(trace["scenario"]):
        check("weights scenario", f"J{i+3}", sc.get((i + 3, col2num("J"))), w)
    for k, c in enumerate(["J", "M", "P", "S", "V", "Y"]):
        for i, w in enumerate(trace["spirits"][k]):
            check(f"weights spirit {k+1}", f"{c}{i+3}", sp.get((i + 3, col2num(c))), w)
    rz = load("Randomizer")
    for l in range(7):
        check("randomizer difficulty", f"F{l+2}", rz.get((l + 2, 6)), out["random"]["difficulty"][l])

print(f"{total} cells compared, {bad} mismatches; lists: {n} names, {na} adversaries, {ns} scenarios")
for k, v in examples.items():
    print(" ", k)
    for e in v:
        print("    ", e)
