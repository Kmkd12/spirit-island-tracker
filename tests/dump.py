import sys, re, os, json
import xml.etree.ElementTree as ET

NS = '{http://schemas.openxmlformats.org/spreadsheetml/2006/main}'
root = sys.argv[1]
out = sys.argv[2]
os.makedirs(out, exist_ok=True)

# shared strings
ss = []
for ev, el in ET.iterparse(os.path.join(root, 'xl', 'sharedStrings.xml')):
    if el.tag == NS + 'si':
        ss.append(''.join(t.text or '' for t in el.iter(NS + 't')))
        el.clear()

wb = ET.parse(os.path.join(root, 'xl', 'workbook.xml')).getroot()
rels = ET.parse(os.path.join(root, 'xl', '_rels', 'workbook.xml.rels')).getroot()
relmap = {r.get('Id'): r.get('Target') for r in rels}
RID = '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id'
sheets = [(s.get('name'), relmap[s.get(RID)], s.get('state') or 'visible') for s in wb.iter(NS + 'sheet')]

summary = []
for name, target, state in sheets:
    path = os.path.join(root, 'xl', target)
    ncell = nform = nshared = 0
    dim = None
    rows = {}
    shared = {}
    fname = re.sub(r'[^A-Za-z0-9]+', '_', name)
    with open(os.path.join(out, fname + '.tsv'), 'w', encoding='utf-8') as fo:
        for ev, el in ET.iterparse(path, events=('end',)):
            if el.tag == NS + 'dimension':
                dim = el.get('ref')
            elif el.tag == NS + 'c':
                ncell += 1
                ref = el.get('r')
                t = el.get('t')
                f = el.find(NS + 'f')
                v = el.find(NS + 'v')
                val = v.text if v is not None else None
                if t == 's' and val is not None:
                    val = ss[int(val)]
                elif t == 'inlineStr':
                    val = ''.join(x.text or '' for x in el.iter(NS + 't'))
                ftxt = None
                if f is not None:
                    nform += 1
                    ftxt = f.text
                    if f.get('t') == 'shared':
                        si = f.get('si')
                        if ftxt:
                            shared[si] = (ref, ftxt, f.get('ref'))
                            ftxt = '[shared %s master %s] %s' % (si, f.get('ref'), ftxt)
                        else:
                            nshared += 1
                            ftxt = '[shared %s of %s]' % (si, shared.get(si, ('?',))[0])
                    elif f.get('t') == 'array':
                        ftxt = '[array %s] %s' % (f.get('ref'), ftxt)
                if val is not None or ftxt is not None:
                    fo.write('%s\t%s\t%s\t%s\n' % (ref, t or '', (ftxt or '').replace('\n', '\\n'), (val or '').replace('\n', '\\n').replace('\t', ' ')))
            elif el.tag == NS + 'row':
                el.clear()
    summary.append((name, target, state, dim, ncell, nform))
    print('%-34s %-24s %-8s %-14s cells=%-8d formulas=%d' % (name, target, state, dim, ncell, nform))
