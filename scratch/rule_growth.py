import itertools, time
import numpy as np

# word convention: tuples low-digit-first internally, printed msb-first


def outs(w, c):
    o = []
    for d in w:
        t = 9 * d + c
        o.append(t % 10)
        c = t // 10
    return tuple(o)


def dies_within(w, depth):
    # conservative: independent forall over carry-in (0..8) at every level
    for c in range(9):
        o = outs(w, c)
        if 0 in o:
            continue
        if depth == 1 or not dies_within(o, depth - 1):
            return False
    return True


def has_known_factor(w, known, maxlen):
    L = len(w)
    for i in range(L):
        for j in range(i + 1, min(i + maxlen, L) + 1):
            if w[i:j] in known:
                return True
    return False


def minimal_words(depth, maxlen, alphabet=range(10)):
    found = set()
    for L in range(1, maxlen + 1):
        t0 = time.time()
        for w in itertools.product(alphabet, repeat=L):
            if has_known_factor(w, found, L - 1):
                continue
            if dies_within(w, depth):
                found.add(w)
        print(f'  depth {depth} len {L}: cumulative {len(found)} minimal words '
              f'({time.time()-t0:.0f}s)', flush=True)
    return found


def fmt(w):
    return ''.join(map(str, reversed(w)))


def growth_rate(forbidden, m):
    # spectral radius of the zeroless (digits 1..9) subshift avoiding `forbidden`
    # states: (m-1)-grams low-first over 1..9
    digits = list(range(1, 10))
    states = list(itertools.product(digits, repeat=m - 1))
    idx = {s: i for i, s in enumerate(states)}
    src, dst = [], []
    for s in states:
        for a in digits:
            full = s + (a,)  # low-first, new char is most significant
            # check factors ending at the new char
            bad = any(full[i:] in forbidden for i in range(len(full)))
            if not bad:
                src.append(idx[s])
                dst.append(idx[full[1:]])
    src = np.array(src); dst = np.array(dst)
    v = np.ones(len(states))
    lam = 0.0
    for _ in range(400):
        nv = np.zeros(len(states))
        np.add.at(nv, dst, v[src])
        tot = nv.sum()
        lam = tot / v.sum()
        v = nv / tot * len(states)
    return lam


print('=== depth 1 ===', flush=True)
R1 = minimal_words(1, 4)
print(f'|R1| = {len(R1)}, lengths {sorted(set(len(w) for w in R1))}')

print('=== depth 2 ===', flush=True)
D2 = minimal_words(2, 6)
new2 = D2 - R1
print(f'|D2 minimal| = {len(D2)}, new beyond R1: {len(new2)}')
from collections import Counter
print('new-rule length distribution:', dict(Counter(len(w) for w in new2)))
samples = sorted(fmt(w) for w in new2)
print('sample new rules:', samples[:15], '...')

print('=== growth rates (zeroless subshift entropy) ===', flush=True)
lam0 = 9.0
lam1 = growth_rate(R1, 4)
lam2 = growth_rate(D2, max(len(w) for w in D2))
print(f'lambda_0 (zeroless, no rules)  = {lam0:.6f}')
print(f'lambda_1 (avoid R1)            = {lam1:.6f}')
print(f'lambda_2 (avoid D2 minimal)    = {lam2:.6f}')
print(f'per-digit survival entropy h_t = log10(lambda_t): '
      f'{np.log10(lam0):.4f}, {np.log10(lam1):.4f}, {np.log10(lam2):.4f}')
