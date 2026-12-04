"""Build the app's default state JSON from the dumped Content/Settings sheets.

The workbook's image links are left out: the program shows no images."""
import sys, json, re, collections

dump_dir, out_path = sys.argv[1], sys.argv[2]


def load(name):
    cells = {}
    with open(f"{dump_dir}/{name}.tsv", encoding="utf-8") as f:
        for line in f:
            ref, t, formula, val = line.rstrip("\n").split("\t")
            m = re.match(r"([A-Z]+)(\d+)$", ref)
            cells[(m.group(1), int(m.group(2)))] = val
    return cells


c = load("Content")
s = load("Settings")
rows = sorted({r for (_, r) in c if r >= 2})


def num(v):
    if v is None or v == "":
        return None
    f = float(v)
    return int(f) if f == int(f) else f


state = collections.OrderedDict()
state["settings"] = {"aspects": s.get(("B", 2), "Separate")}
content = collections.OrderedDict()
content["sets"] = [{"name": c[("A", r)], "owned": c.get(("B", r), "No") == "Yes"} for r in rows if c.get(("A", r))]
content["spirits"] = [
    {"name": c[("D", r)], "set": c.get(("E", r), ""), "image": ""} for r in rows if c.get(("D", r))
]
content["aspects"] = [
    {"name": c[("I", r)], "spirit": c.get(("J", r), ""), "set": c.get(("K", r), "")} for r in rows if c.get(("I", r))
]
content["adversaries"] = [
    {
        "name": c[("N", r)],
        "set": c.get(("O", r), ""),
        "image": "",
        "diff": [num(c.get((col, r))) for col in "QRSTUVW"],
    }
    for r in rows
    if c.get(("N", r))
]
content["scenarios"] = [
    {"name": c[("Z", r)], "set": c.get(("AA", r), ""), "image": "", "diff": num(c.get(("AC", r)))}
    for r in rows
    if c.get(("Z", r))
]
state["content"] = content
state["games"] = []
state["notes"] = {"spirits": {}, "adversaries": {}, "scenarios": {}}
state["randomizer"] = {"adversary": True, "scenario": False, "spirits": 2}
state["views"] = {
    "spiritCombos": "Plays",
    "adversaryCombos": "Plays",
    "scenarioCombos": "Plays",
    "advSce": "Plays",
    "sas": "Plays",
}
with open(out_path, "w", encoding="utf-8", newline="\n") as f:
    json.dump(state, f, ensure_ascii=False, indent=1)
print({k: len(v) for k, v in content.items()})
