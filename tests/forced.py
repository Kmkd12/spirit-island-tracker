import sys, json
cells = {}
for line in open(sys.argv[1] + "/Randomizer.tsv", encoding="utf-8"):
    ref, t, f, v = line.rstrip("\n").split("\t")
    cells[ref] = v
out = {"adversary": cells.get("C2", ""), "scenario": cells.get("C3", ""),
       "spirits": [cells.get(f"C{r}", "") for r in range(4, 10)], "difficulty": [0] * 7}
json.dump(out, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False)
print(out, "| include:", cells.get("A2"), cells.get("A3"), cells.get("A4"))
