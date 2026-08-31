import itertools, random, re
import numpy as np
from collections import defaultdict
from rule_growth import minimal_words, fmt

ALPHA = '123456789'


def zeroless(rules):
    return sorted(fmt(w) for w in rules if 0 not in w)


def char_class(chars):
    runs, start, prev = [], None, None
    for c in chars:
        if start is None:
            start = prev = c
        elif ord(c) == ord(prev) + 1:
            prev = c
        else:
            runs.append((start, prev)); start = prev = c
    runs.append((start, prev))
    out = ''.join(a if a == b else f'{a}-{b}' for a, b in runs)
    return out


def build_regex(rules):
    groups = defaultdict(set)
    for r in rules:
        groups[r[:-1]].add(r[-1])
    branches = []
    for pre in sorted(groups, key=lambda p: (len(p), p)):
        chars = sorted(groups[pre])
        branches.append(pre + chars[0] if len(chars) == 1
                        else pre + '[' + char_class(chars) + ']')
    return '|'.join(branches)


def build_dfa(rules):
    ruleset = set(rules)
    prefixes = {''}
    for r in rules:
        for i in range(1, len(r)):
            prefixes.add(r[:i])
    states = sorted(prefixes, key=lambda s: (len(s), s))
    idx = {s: i for i, s in enumerate(states)}
    DEAD = len(states)

    def delta(s, a):
        t = s + a
        if any(t[i:] in ruleset for i in range(len(t))):
            return DEAD
        for i in range(len(t) + 1):
            if t[i:] in prefixes:
                return idx[t[i:]]

    table = [[delta(s, a) for a in ALPHA] for s in states]
    return table, DEAD


def minimize_count(table, DEAD):
    full = table + [[DEAD] * 9]
    n = len(full)
    cls = [1 if s == DEAD else 0 for s in range(n)]
    while True:
        sig, new = {}, []
        for s in range(n):
            key = (cls[s], tuple(cls[t] for t in full[s]))
            new.append(sig.setdefault(key, len(sig)))
        if new == cls:
            break
        cls = new
    return len(set(cls))


def sample_survivor(table, DEAD, length, rng):
    # right-eigenvector weighting => uniform-ish over accepted strings
    n = len(table)
    v = np.ones(n + 1); v[DEAD] = 0
    for _ in range(200):
        nv = np.zeros(n + 1)
        for s in range(n):
            for t in table[s]:
                if t != DEAD:
                    nv[s] += v[t]
        v = nv / nv.max()
    s, out = 0, []
    for _ in range(length):
        ws = [(a, v[table[s][i]]) for i, a in enumerate(ALPHA)
              if table[s][i] != DEAD]
        tot = sum(w for _, w in ws)
        r = rng.random() * tot
        for a, w in ws:
            r -= w
            if r <= 0:
                break
        out.append(a); s = table[s][ALPHA.index(a)]
    return ''.join(out)


R1z = zeroless(minimal_words(1, 4))
D2z = zeroless(minimal_words(2, 6))

re1_src, re2_src = build_regex(R1z), build_regex(D2z)
re1, re2 = re.compile(re1_src), re.compile(re2_src)
print(f'\ndepth-1 death regex ({len(re1_src)} chars, {len(R1z)} rules):')
print(' ', re1_src)
print(f'depth-2 death regex: {len(re2_src)} chars from {len(D2z)} rules')

for name, rules in (('S1', R1z), ('S2', D2z)):
    table, DEAD = build_dfa(rules)
    print(f'{name} survivor DFA: {len(table)+1} raw states, '
          f'{minimize_count(table, DEAD)} minimal states')

# --- traversal 1: hunt escapees among real SEN products (<= 60 digits) ---
tiers = defaultdict(int)
escapees = []
for s in range(61):
    for e in range(61 - s):
        for n in range(61 - s - e):
            st = str(7**s * 8**e * 9**n)
            if '0' in st:
                tiers['dead now'] += 1
            elif re1.search(st):
                tiers['certified dead in 1'] += 1
            elif re2.search(st):
                tiers['certified dead in 2'] += 1
            else:
                tiers['ESCAPES depth-2 rules'] += 1
                escapees.append((s, e, n, st))
print('\nSEN products <= 60 digits, classified by streaming regex scan:')
total = sum(tiers.values())
for k, v in tiers.items():
    print(f'  {k:24s} {v:6d} ({100*v/total:.2f}%)')

escapees.sort(key=lambda x: len(x[3]))
print('\nlargest depth-2 escapees:')
for s, e, n, st in escapees[-5:]:
    P = int(st)
    real = ('0' not in str(9 * P)) + ('0' not in str(81 * P))
    print(f'  7^{s} 8^{e} 9^{n} ({len(st)}d) survives {real}/2 real steps: {st}')
truth = sum(1 for s, e, n, st in escapees
            if '0' not in str(9 * int(st)) and '0' not in str(81 * int(st)))
print(f'escapees actually surviving both next steps: {truth}/{len(escapees)}')

# --- traversal 2: generative walk of the survivor language ---
table2, DEAD2 = build_dfa(D2z)
rng = random.Random(7)
print('\nrandom 40-digit strings that escape all depth-2 death rules:')
for _ in range(4):
    print(' ', sample_survivor(table2, DEAD2, 40, rng))
