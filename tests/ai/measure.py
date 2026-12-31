"""How well a language model answers questions on the data: the same questions for every model, right answers are counted by queries of ours.
python3 measure.py <registr> <examples/savdo> <folder for the base> [here|claude|other <model> [address]]
Without a model it only makes the base and checks that our own queries give rows. A key: REGISTR_AI_KEY. Other questions: QUESTIONS=tests/ai/questions2.txt; the third file was written before the program saw it, so it tells more."""
import json, os, re, shutil, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).parent
def run(*a):
    r = subprocess.run([str(x) for x in a], capture_output=True, text=True)
    return r.returncode, r.stdout, r.stderr.strip()
def cell(t):
    t = t.strip().replace('\u00a0', '').replace('\u202f', '')
    n = t.replace(' ', '').replace(',', '.')
    return str(round(float(n), 2)) if re.fullmatch(r'-?\d+(\.\d+)?', n) else t.lower()
def rows(t): return [[cell(c) for c in l.split('\t')] for l in t.rstrip('\n').split('\n')[1:]]
def alike(want, got):
    """Every row that is due is there with all its values, in any order of columns, and there are no others."""
    left = list(got)
    if len(want) != len(got): return False
    for w in want:
        k = next((k for k, g in enumerate(left) if all(c in g for c in w)), None)
        if k is None: return False
        left.pop(k)
    return True

exe, savdo, to = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), Path(sys.argv[3])
cfg, base = to / 'cfg', to / 'base.db'
if not base.exists():
    to.mkdir(parents=True, exist_ok=True)
    shutil.copytree(savdo, cfg, dirs_exist_ok=True)
    m = cfg / 'CommonModules/Торговля/Ext/Module.bsl'
    m.write_text(m.read_text(encoding='utf-8-sig') + (HERE / 'seed.bsl').read_text(), encoding='utf-8-sig')
    c, o, e = run(exe, 'call', cfg, base, 'Торговля.ДанныеДляИзмерения')
    if c: sys.exit(e or o)
all_ = [q.strip().split('\n', 1) for q in open(os.environ.get('QUESTIONS', HERE / 'questions.txt')).read().split('\n\n') if q.strip()]
if len(sys.argv) > 4:
    c, o, e = run(exe, 'ask', cfg, base, '--set', *sys.argv[4:])
    if c: sys.exit(e)
good, table = 0, []
for q, own in all_:
    c, o, e = run(exe, 'query', cfg, base, own)
    if c or not rows(o): sys.exit(f'{q}: {e or "нет строк"}')
    if len(sys.argv) < 5: print(q, rows(o)[:3]); continue
    t = time.time(); c, got, e = run(exe, 'ask', cfg, base, q); t = time.time() - t
    head, query, shown = (got.split('\n\n', 1) + ['', ''])[0], '', ''
    if c == 0 and '\n\n' in got:
        body = got.split('\n\n', 1)[1]; k = body.rfind('\n\n'); query, shown = body[:k], body[k + 2:]
    ok = c == 0 and bool(shown) and alike(rows(o), rows(shown))
    good += ok; table.append(dict(question=q, ok=ok, seconds=round(t, 1), text=head if c == 0 else e, query=query, got=shown, want=o))
    (to / 'result.json').write_text(json.dumps(table, ensure_ascii=False, indent=1))
    print('+' if ok else '-', f'{t:5.1f} s', q, '' if ok else (e or head)[:160], flush=True)
if table:
    print(f'{good} / {len(table)}, {sum(x["seconds"] for x in table) / len(table):.1f} s')
