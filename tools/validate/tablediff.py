#!/usr/bin/env python3
"""Row-by-row diff of extracted DataTables between two game builds (FORMAT 4 data roots).

    python3 tools/validate/tablediff.py <old root> <new root> [<table path> ...]

A root is a folder like ~/.local/share/dr-planner/game/27356602. Table paths are relative to data/extracted/tables
(for example DwarvenRealms/Data/LocalizedDataTables/DT_Attributes.json). Without table paths, every table that
differs is listed (game texts aside), then diffed. Text keys, namespaces and source strings are skipped: only
values and localized texts are shown.
"""
import filecmp
import json
import os
import sys


def rows(root, table):
    d = json.load(open(os.path.join(root, 'data/extracted/tables', table)))
    if isinstance(d, list):
        for e in d:
            if isinstance(e, dict) and 'Rows' in e:
                return e['Rows']
        return {str(i): e for i, e in enumerate(d)}
    return d.get('Rows', d) if isinstance(d, dict) else {}


def flat(x, pre=''):
    out = {}
    if isinstance(x, dict):
        for k, v in x.items():
            out.update(flat(v, f'{pre}.{k}' if pre else k))
    elif isinstance(x, list):
        for i, v in enumerate(x):
            out.update(flat(v, f'{pre}[{i}]'))
    else:
        out[pre] = x
    return out


def skipped(field):
    return field.endswith('.Key') or 'SourceString' in field or 'Namespace' in field


def changed_tables(old, new):
    base_old, base_new = (os.path.join(r, 'data/extracted/tables') for r in (old, new))
    out = []
    for dirpath, _, files in os.walk(base_new):
        rel_dir = os.path.relpath(dirpath, base_new)
        if rel_dir.startswith('Localization'):
            continue
        for f in files:
            rel = os.path.normpath(os.path.join(rel_dir, f))
            a = os.path.join(base_old, rel)
            if not os.path.exists(a) or not filecmp.cmp(a, os.path.join(base_new, rel), shallow=False):
                out.append(rel)
    return sorted(out)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    old, new = sys.argv[1], sys.argv[2]
    tables = sys.argv[3:] or changed_tables(old, new)
    for t in tables:
        try:
            a, b = rows(old, t), rows(new, t)
        except (OSError, json.JSONDecodeError) as e:
            print(f'== {t}: {e}')
            continue
        print(f'== {t}: {len(a)} -> {len(b)} rows')
        for k in sorted(set(a) | set(b)):
            if k not in a:
                print('  +', k)
                continue
            if k not in b:
                print('  -', k)
                continue
            fa, fb = flat(a[k]), flat(b[k])
            ch = [f'{f}: {str(fa.get(f))[:110]!r} -> {str(fb.get(f))[:110]!r}' for f in sorted(set(fa) | set(fb)) if fa.get(f) != fb.get(f) and not skipped(f)]
            if ch:
                print('  ~', k, '|', ' ; '.join(ch[:6]), '…' if len(ch) > 6 else '')


if __name__ == '__main__':
    main()
