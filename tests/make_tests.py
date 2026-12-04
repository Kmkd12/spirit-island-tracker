"""Generate deterministic test games: cells.tsv for the Excel filler and state JSONs for the Rust engine."""
import sys, json, random, copy

default_path, out_dir = sys.argv[1], sys.argv[2]
st = json.load(open(default_path, encoding="utf-8"))
C = st["content"]
rnd = random.Random(20261203)

spirits = [s["name"] for s in C["spirits"]]
aspects_of = {}
for a in C["aspects"]:
    key = next((s for s in spirits if s.lower() == a["spirit"].lower()), a["spirit"])
    aspects_of.setdefault(key, []).append(a["name"])
advs = [a["name"] for a in C["adversaries"]]
scens = [s["name"] for s in C["scenarios"]]
players = ["Ming", "Bea", "Cy", "Dee", "Eli", "Fay"]


def game(sp, **kw):
    g = {
        "date": kw.get("date", ""),
        "players": [{"name": "", "spirit": "", "aspect": ""} for _ in range(6)],
        "thematic": kw.get("thematic", False),
        "adv1": kw.get("adv1", ""),
        "lvl1": kw.get("lvl1"),
        "adv2": kw.get("adv2", ""),
        "lvl2": kw.get("lvl2"),
        "scenario": kw.get("scenario", ""),
        "diffMod": kw.get("diffMod"),
        "win": kw.get("win", False),
        "used": kw.get("used"),
        "left": kw.get("left"),
        "dahan": kw.get("dahan"),
        "blight": kw.get("blight"),
        "scoreMod": kw.get("scoreMod"),
    }
    for i, (slot, s, a) in enumerate(sp):
        g["players"][slot] = {"name": players[slot], "spirit": s, "aspect": a}
    return g


R = "River Surges in Sunlight"
L = "Lightning's Swift Strike"
SH = "Shadows Flicker like Flame"
V = "Vital Strength of the Earth"
TH = "Thunderspeaker"
OC = "Ocean's Hungry Grasp"
HZ = "Devouring Teeth Lurk Underfoot"
HZ2 = "Sun-Bright Whirlwind"
BP, EN, SW, FR, HL, RU, SC, HM = advs
games = [
    game([(0, R, "")], win=True, used=7, left=5, dahan=9, blight=1, date="2026-11-01"),
    game([(0, L, "Immense"), (1, V, "")], adv1=BP, lvl1=3, win=True, used=8, left=4, dahan=11, blight=3),
    game([(0, R, "Immense"), (1, SH, "Dark Fire")], adv1=EN, lvl1=2, win=False, used=10, dahan=4, blight=7),
    game([(0, TH, ""), (2, OC, "Deeps")], adv1=SW, lvl1=2, adv2=SW, lvl2=4, scenario="Blitz", win=True, used=6, left=6, dahan=14, blight=2),
    game([(0, R, "Sunshine"), (1, L, ""), (2, V, "Might")], adv1=FR, lvl1=5, adv2=RU, lvl2=1, scenario="Dahan Insurrection", win=False, used=11, dahan=3, blight=9, thematic=True),
    game([(1, SH, "")], adv2=SC, lvl2=6, win=True, used=9, left=3, dahan=5, blight=0),
    game([(i, s, "") for i, s in enumerate([R, L, SH, V, TH, OC])], adv1=HL, lvl1=4, scenario="Second Wave", win=True, used=9, left=3, dahan=25, blight=8, diffMod=2),
    game([(0, V, "Resilience")], adv1=HM, lvl1=0, win=False, used=0, dahan=1, blight=20, diffMod=-5, scoreMod=-30),
    game([(0, L, ""), (1, L, "Wind")], adv1=BP, win=True, used=5, left=7, dahan=8, blight=2, scenario="Destiny Unfolds"),
    game([], adv1=EN, lvl1=3, scenario="Blitz", win=True),
    None,  # blank row gap
    game([(0, HZ, ""), (1, HZ2, "")], adv1=SW, lvl1=1, scenario="Guard the Isle's Heart", win=True, used=7, left=5, dahan=6, blight=1),
    game([(3, HZ, ""), (5, R, "Travel")], adv1=SW, lvl1=6, adv2=EN, lvl2=6, scenario="Surges of Colonization - Larger Surges", win=True, used=12, left=0, dahan=2, blight=5, thematic=True, diffMod=1.5),
]
pool = [R, L, SH, V, TH, OC, HZ, "A Spread of Rampant Green", "Bringer of Dreams and Nightmares", "Sharp Fangs Behind the Leaves", "Keeper of the Forbidden Wilds", "Heart of the Wildfire"]
apool = [BP, EN, SW, HM]
spool = ["Blitz", "Second Wave", "Ward the Shores", "Destiny Unfolds"]
for _ in range(50):
    n = rnd.choice([1, 1, 2, 2, 2, 3, 3, 4])
    chosen = rnd.sample(pool, n)
    slots = sorted(rnd.sample(range(6), n))
    sp = []
    for slot, s in zip(slots, chosen):
        a = ""
        r = rnd.random()
        if r < 0.4 and s in aspects_of:
            a = rnd.choice(aspects_of[s])
        elif r < 0.45:
            a = rnd.choice(C["aspects"])["name"]
        sp.append((slot, s, a))
    kw = {}
    r = rnd.random()
    if r < 0.75:
        kw["adv1"] = rnd.choice(apool)
        if rnd.random() < 0.9:
            kw["lvl1"] = rnd.randint(0, 6)
    if rnd.random() < 0.2:
        kw["adv2"] = rnd.choice(apool)
        kw["lvl2"] = rnd.randint(0, 6)
    if rnd.random() < 0.5:
        kw["scenario"] = rnd.choice(spool)
    kw["win"] = rnd.random() < 0.6
    kw["thematic"] = rnd.random() < 0.2
    kw["used"] = rnd.randint(3, 12)
    if kw["win"]:
        kw["left"] = 12 - kw["used"]
    kw["dahan"] = rnd.randint(0, 20)
    kw["blight"] = rnd.randint(0, 12)
    if rnd.random() < 0.15:
        kw["diffMod"] = rnd.choice([-2, -1, 1, 2, 3])
    if rnd.random() < 0.1:
        kw["scoreMod"] = rnd.choice([-10, -3, 4, 15])
    games.append(game(sp, **kw))


def col(n):  # 1-based -> letters
    s = ""
    while n:
        n, r = divmod(n - 1, 26)
        s = chr(65 + r) + s
    return s


cells = []
for i, g in enumerate(games):
    row = 3 + i
    if g is None:
        continue
    if g["date"]:
        cells.append((f"A{row}", "s", g["date"]))
    for p, pl in enumerate(g["players"]):
        base = 2 + 4 * p
        if pl["spirit"]:
            cells.append((f"{col(base)}{row}", "s", pl["name"]))
            cells.append((f"{col(base + 2)}{row}", "s", pl["spirit"]))
        if pl["aspect"]:
            cells.append((f"{col(base + 3)}{row}", "s", pl["aspect"]))
    cells.append((f"Z{row}", "s", "Yes" if g["thematic"] else "No"))
    for key, c, t in [("adv1", "AB", "s"), ("lvl1", "AC", "n"), ("adv2", "AE", "s"), ("lvl2", "AF", "n"), ("scenario", "AH", "s"), ("diffMod", "AI", "n"), ("used", "AL", "n"), ("left", "AM", "n"), ("dahan", "AN", "n"), ("blight", "AO", "n"), ("scoreMod", "AP", "n")]:
        v = g[key]
        if v is None or v == "":
            continue
        cells.append((f"{c}{row}", t, v))
    cells.append((f"AK{row}", "s", "Yes" if g["win"] else "No"))

with open(f"{out_dir}/cells.tsv", "w", encoding="utf-8", newline="\n") as f:
    for a, t, v in cells:
        f.write(f"{a}\t{t}\t{v}\n")

real = [g for g in games if g is not None]
a = copy.deepcopy(st)
a["games"] = real
json.dump(a, open(f"{out_dir}/stateA.json", "w", encoding="utf-8"), ensure_ascii=False)
b = copy.deepcopy(a)
b["settings"]["aspects"] = "Combine"
for s in b["content"]["sets"]:
    if s["name"] == "Horizons":
        s["owned"] = False
json.dump(b, open(f"{out_dir}/stateB.json", "w", encoding="utf-8"), ensure_ascii=False)
print(len(real), "games,", len(cells), "cells")
