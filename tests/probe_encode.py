"""Turn Excel's colour probe into a compact JS literal: palette + one char per cell, per tag and sheet."""
import sys, json, collections
rows = [l.rstrip("\n").split("\t") for l in open(sys.argv[1], encoding="utf-8-sig") if l.strip()]
tag = sys.argv[2]
pal, out, first = [], collections.OrderedDict(), {}
for t, sheet, addr, hexc, text in rows:
    if t != tag:
        continue
    if hexc not in pal:
        pal.append(hexc)
    out.setdefault(sheet, []).append(chr(48 + pal.index(hexc)))
    first.setdefault(sheet, []).append(text)
print(json.dumps({"pal": pal, "cells": {k: "".join(v) for k, v in out.items()}, "head": {k: v[:6] for k, v in first.items()}}, ensure_ascii=False))
