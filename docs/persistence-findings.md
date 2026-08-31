# Multiplicative Persistence: Findings and Techniques

Results from an investigation into multiplicative persistence built on top of this
repo's Java search machinery, extending it with a rewrite-rule theory of "death
rules," a formal-language analysis of how those rules grow, modular sieves, and a
Rust joint traversal that constructs rule-escaping digit tails up to 100,000
digits. Supporting code lives in `scratch/` (Python explorations) and
`scratch/joint_traversal/` (Rust tooling).

## 1. Background: the canonical-form search

Multiplicative persistence: repeatedly replace a number by the product of its
digits; persistence = steps until a single digit. The open conjecture (OEIS
[A003001](https://oeis.org/A003001)) is that base-10 persistence is bounded at 11,
with record holder `277777788888899`.

The Java miner searches only canonical candidates: a prefix from
`{∅, 2, 3, 4, 6, 26, 35, 55…}` followed by 7s, 8s, 9s. This works because every
digit-product-preserving rewrite (`22→4`, `23→6`, `34→26`, `66→49`, drop 1s, sort,
kill on 0 or 5-with-even) reduces any candidate to that form, collapsing the
search space from 10^N to O(N²) per digit length.

**Why exactly those prefixes.** A zeroless, five-less product is 2^a·3^b·7^d. The
form `prefix · 7^s 8^e 9^m` encodes d = s, a = 3e + prefix, b = 2m + prefix, and
the six prefixes are precisely the residue classes:

| prefix | a mod 3 | b mod 2 |
|--------|---------|---------|
| ∅      | 0       | 0       |
| 2      | 1       | 0       |
| 4      | 2       | 0       |
| 3      | 0       | 1       |
| 6      | 1       | 1       |
| 26     | 2       | 1       |

One representative per achievable (a, b, d) triple — the rewrite system is
*complete* for its invariant (the digit product). No further product-preserving
rule can shrink the space below this quotient. The 5-run families cover the
disjoint odd-only world 3^b·5^c·7^d.

## 2. Death rules: local patterns that certify death

### 2.1 The zero-run isolation lemma

If P contains a run of k zeros, split P = H·10^(p+k) + L with L < 10^p. For any
multiplier m with j decimal digits:

    P·m = H·m·10^(p+k) + L·m,   with L·m < 10^(p+j)

so the top k − j zeros of the run survive. High and low halves never exchange
carries: a zero run of length k survives multiplication by 9^n whenever
⌊n·log₁₀9⌋ + 1 < k. Verified over 37,820 SEN triples with zero violations; used
incrementally along ×9 chains it certifies 29% of the ≤60-digit SEN space dead
with no digit scanning.

### 2.2 The differencing law and the 72 minimal rules

Since 9N = 10N − N, **the digits of 9N are the adjacent differences of N's
digits** (with borrows). A zero appears in 9N exactly where N has a
near-equal descending adjacent pair. Brute force over all windows (quantifying
over every carry 0–8 entering the window) yields exactly **72 minimal one-step
death words**:

- `00` — but a *single* `0` is not fatal (105·9 = 945: an incoming carry heals it)
- `78`, `89` (89·9 = 801)
- families `aab` (b > a) and `a(a+1)c` (c ≤ a+1): `112`…`122`, `223`…`233`, …,
  `779`, plus `010`, `011`

Restricted to zeroless scanning contexts (rules containing `0` can never fire on
a live number), the working set is 63 rules, compressible to a 105-character
regex:

    78|89|779|11[2-9]|12[1-2]|22[3-9]|23[1-3]|33[4-9]|34[1-4]|44[5-9]|45[1-5]|55[6-9]|56[1-6]|66[7-9]|67[1-7]

Measured on zeroless SEN products ≤ 40 digits: pure substring scanning certifies
81.5% dead-next-step — 97.6% of the actual next-step deaths — with zero false
kills.

### 2.3 Digit runs

- 1-runs are transparent windows: 111111·7 = 777777.
- Every nonzero digit-run collapses to a 9-run under ×9 (a·9 = 10a − a):
  222222·9 = 1**99999**8.
- 9-runs self-persist and are the exact dual of 0-runs: 0-runs absorb carries
  (death certificates), 9-runs absorb borrows (local nonzero certificates).
  The bi-infinite all-9s word is a fixed point of ×9.

### 2.4 Every multiplier generates rules: the general framework

Nothing above is special to 9. For **any** integer m, N → m·N is a finite-state
transducer on decimal digits (state = carry, bounded by m−1), so "contains a 0
within t applications of ×m" is a regular property and the same ∀-carry
certification + antidictionary extraction runs mechanically. In stencil terms,
m's base-10 expansion convolves N's digits: ×9 = shift minus identity
(differences), ×8 = 10N − 2N (differences with doubling), ×11 = 10N + N
(adjacent sums — the schoolbook trick), ×99/×101 = banded 3-tap stencils.

One-step antidictionaries per single-digit multiplier (zeroless words):

| m | rules | λ (survivor growth) | note |
|---|-------|---------------------|------|
| 2 | 4     | 8.53                | loosest; mirror of ×5 (2·5 = 10) |
| 5 | 4     | 8.53                | |
| 3 | 9     | 8.27                | |
| 4 | 17    | 8.27                | |
| 6 | 30    | 8.19                | |
| 7 | 42    | 8.04                | |
| 8 | 52    | 8.14                | gcd(8,10)=2: half the carry states forbid nothing, the rest forbid two digits |
| 9 | 63    | **8.00**            | gcd(9,10)=1: bijective digit map, exactly one forbidden successor per state — the tightest |

Rule count and rule strength don't track each other (×8 has more words than ×7
but a looser language); what matters is forbidden-transition mass per state,
governed by the multiplicative structure of m mod 10.

For persistence the relevant multipliers are the digits themselves: appending
digit d to a candidate multiplies its product by d, so the multiplier monoid is
the 7-smooth numbers 2^a·3^b·5^c·7^d — and the products P live in the same
monoid. The whole investigation is the antidictionary functor applied to the
7-smooth monoid acting on base-10 strings.

**Direction-complete certificates.** In the SEN lattice, ×9 rules certify death
along the n-axis, ×8 along e, ×7 along s. Their union (depth 2: 228 + 309 + 419
rules → 452 after cross-minimalization, a 261-state DFA) certifies a tail clean
in *all three* extension directions; the traversal pass rate under the union
filter is 0.461 (vs 0.713 for ×9 alone), and escaping tails remain plentiful.
Beyond the union there are **triple-fatal windows** — 5,748 minimal words
(e.g. `112386`) certifying that P·7, P·8, *and* P·9 all contain zeros, i.e. the
candidate is a one-step dead end in every direction. 58.3% of zeroless SEN
products ≤ 40 digits contain one. (Scope: this kills the three immediate
lattice neighbors, not the cone recursively.)

## 3. The antidictionary tower: how death rules grow

Multiplication by 9 is a finite-state transducer (carry ∈ 0..8 is the state), so
"contains a 0 within t more ×9 steps" is a **regular language** for every t. The
survivor languages S₀ ⊋ S₁ ⊋ S₂ ⊋ … form a decreasing chain of regular
languages; the rules at level t are the minimal forbidden factors (the
*antidictionary*). Minimality is complete: a rule is redundant iff it contains
another rule as a contiguous factor.

Measured (zeroless alphabet; the ∀-carry quantification is conservative, so
these are sound under-approximations):

| t | max rule length ℓ_t | minimal rules (zeroless) | λ_t (growth rate) | h_t = log₁₀ λ_t |
|---|--------------------|--------------------------|-------------------|------------------|
| 0 | 1 (`0`)            | 1                        | 9                 | 0.954            |
| 1 | 3                  | 63 (72 with 0s)          | **8.000000**      | 0.903            |
| 2 | 4                  | 356 new (564 with 0s)    | 7.132             | 0.853            |
| 3 | 5                  | 2,321 total              | ≈ 6.38            | ≈ 0.805          |

- **Light cone: ℓ_t = t + 2 exactly.** ×9 is a radius-1 CA-style map; certified
  information moves one digit per step.
- **Rule counts grow exponentially:** |R_t| ≈ 0.1 · λ_{t−1}^{t+2} — about 10% of
  the still-legal windows get outlawed each generation.
- **λ₁ = 8 exactly:** from the differencing law, each (digit, borrow) state
  forbids exactly one of 9 successors — uniform out-degree 8.
- **Entropy decays by ≈ 8/9 per level** — each extra level of foresight costs
  one-ninth of the remaining per-digit freedom.
- **The tower cannot settle the conjecture:** S_∞ = ⋂S_t contains the all-9s
  fixed point, so λ_t ≥ 1 forever. Combinatorial survivors exist; the open
  question is whether the arithmetic orbit {2^a 3^b 7^c} can live in the
  shrinking core — the same shape as Furstenberg ×2×3 and Erdős's
  ternary-digits-of-2^n problems.

**The tower is mechanically extensible without bound.** The `rulegen` binary
streams antidictionaries of increasing depth for any multiplier set under a
time budget. Measured tiers (all confirming ℓ_t = t + 2):

| depth t | ×7 rules | ×8 rules | ×9 rules | max len | tier time |
|---------|----------|----------|----------|---------|-----------|
| 1       | 42       | 52       | 63       | 3       | ms        |
| 2       | 228      | 309      | 419      | 4       | ms        |
| 3       | 1,017    | 1,673    | 2,321    | 5       | 0.7 s     |
| 4       | 4,140    | 7,448    | 10,821   | 6       | 14 s      |

Growth is ~4.7× per depth (cost ~9× per depth — one more digit of light cone).
Rule generation never exhausts; only certification *density* saturates, since
λ_t is bounded below by each map's survivor core.

The minimal DFAs are tiny: S₁ = 23 states, S₂ = 144 states — "certified alive
for 2 steps" is a single streaming pass.

## 4. Cheap sieves: attack from both ends

For P = 7^s·8^e·9^n:

- **Tail (RTL):** the last j digits are P mod 10^j — three modular
  exponentiations, O(log) cost. Periodic in the exponents with period 4·5^(j−1)
  (2, 3, 7 are units mod 5^j; the 2-part saturates), so entire residue classes
  can be sieved at once, wheel-style.
- **Head (LTR):** leading digits come from the fractional part of
  s·log₁₀7 + e·log₁₀8 + n·log₁₀9 — pure float arithmetic.

Measured on SEN products of 25–60 digits: 15-digit tail check kills 77.2%,
12-digit head check kills 69.7%, either kills 92.9%, zero false kills. Only ~7%
of candidates ever need the full product formed. Classifying all 39,711 SEN
products ≤ 60 digits with the depth-2 rule regex on top: 96.33% dead now, 3.44%
certified dying within 2 steps, and just **94 escapees (0.24%), the largest 19
digits** — beyond which every product in range is dead or certified dying. The
persistence-11 record's first product (13 digits) sits inside that escapee zone.

## 5. The joint traversal (Rust)

`scratch/joint_traversal/` — self-contained crate (deps: rayon, rug/GMP) that
combines the survivor DFA with modular tail lifting to *construct* exponent
triples whose products end in arbitrarily long rule-escaping tails, right to
left, without ever forming the full numbers.

**Algorithm.** A frontier node is a residue class (s, e, n) mod D_j,
D_j = 4·5^(j−1). Under 2-saturation (3e ≥ depth, so P ≡ 0 mod 2^depth) the
class determines P's last j digits. Each level refines a class 125-fold (5
shifts per exponent, via precomputed step multipliers 7^(tD), 8^(tD), 9^(tD)),
reads the newly determined digit, and keeps children that stay zeroless and
DFA-alive; a beam caps the frontier and lift-sampling (K of 125) bounds deep
runs. The binary generates its own death rules at any depth, builds the DFA,
runs the search, and re-verifies witnesses with independent pow_mod
recomputation. All results below were additionally cross-checked in Python with
native bigints and independently regenerated rules.

**Results — the pass rate never moves:**

| depth (digits) | beam | mean pass rate | λ₂/10 prediction | wall time |
|----------------|------|----------------|------------------|-----------|
| 48             | 40k  | 0.7187         | 0.7132           | 22 s      |
| 200            | 40k  | 0.7144         | 0.7132           | 25 s      |
| 10,000         | 64   | 0.7129         | 0.7132           | 47 min    |
| 100,000        | 8    | 0.7135         | 0.7132           | 4.4 h     |

(These runs used the ×9-only filter; under the stricter ×7/×8/×9 union filter —
now the default — the depth-200 rate is 0.4610, again matching the union
language's growth rate, with escaping tails still plentiful.)

The arithmetic family 2^a·3^b·7^c passes the combinatorial escape filter at
*exactly* the uniform-random rate, at every depth tested — across four orders of
magnitude. Deepest witnesses: 100,000-digit zeroless tails escaping all depth-2
rules, realized by exponent triples of 69,897 digits (= log₁₀ 4·5^99999), i.e.
5× longer than the published A003001 verification frontier (~20k digits).
Witness files: `witness_<depth>.txt`.

**Interpretation.** The RTL/tail constraints never bind, and the head is
independently satisfiable via logs. Both ends of a would-be high-persistence
number can always be made clean; everything that makes the conjecture true (if
it is) lives in the free-running middle digits, where no known structure exists.

**Performance notes.** Fixed-width base-10^9 limb arithmetic (no bigint crate)
carries the search to depth ~10k (schoolbook multiply, O(depth³) total). Beyond
that, GMP via `rug` is mandatory: at 100k digits a single mul/rem costs ~10 ms,
so the deep run also samples 25 of 125 lifts per node (unbiased for rate
statistics) and parallelizes the per-level power chains. Children are collected
as compact (parent, combo, state) refs and materialized only after the beam cut.

## 6. Exhaustive sweep: all numbers below 10^100

`scratch/joint_traversal/src/bin/sweep.rs` enumerates every canonical multiset
(8 SEN prefix families + 2 five-run families; 5-beside-even multisets are
provably capped at persistence 2 and skipped), which covers the exact
persistence spectrum of every number below 10^N. For N = 100, in **0.99 s**:

| persistence | multisets | smallest example    |
|-------------|-----------|---------------------|
| 3           | 14,474    | 39                  |
| 4           | 488       | 77                  |
| 5           | 179       | 679                 |
| 6           | 55        | 6788                |
| 7           | 16        | 68889               |
| 8           | 11        | 2677889             |
| 9           | 8         | 26888999            |
| 10          | 4         | 3778888999          |
| **11**      | **4**     | **277777788888899** |

Maximum persistence below 10^100: **11**. Every smallest example matches A003001
digit-for-digit. Exactly four digit-multisets in the entire range achieve
persistence 11, and nothing exceeds it.

## 7. Code map

| path | contents |
|------|----------|
| `scratch/rule_growth.py` | death-rule generation, antidictionary tower, subshift growth rates |
| `scratch/survivor_dfa.py` | rule→regex/DFA compilation, escapee census, survivor sampling |
| `scratch/joint_traversal/src/lib.rs` | multiplier-parametric rule generation, union minimalization, DFA compiler |
| `scratch/joint_traversal/src/main.rs` | RTL lifting search (`[depth] [beam] [seed] [rule_depth] [combo_k] [multipliers]`) |
| `scratch/joint_traversal/src/bin/sweep.rs` | exhaustive canonical sweep (`[max_digits]`) |
| `scratch/joint_traversal/src/bin/rulegen.rs` | open-ended antidictionary streamer (`[multipliers] [budget_secs]`) |

Build with `cargo build --release` in `scratch/joint_traversal/`. Reproduce the
headline runs with `joint-traversal 200 40000 1 2` (×7/×8/×9 union filter is
the default; pass `9` as the sixth argument for the historical ×9-only rates),
`joint-traversal 100000 8 1 2 25`, `sweep 100`, and `rulegen 789 120`.

## 8. Open directions

- Depth-4+ rule generation is cheap in Rust; the tower's λ_t trajectory (does
  h_t → 0 or stabilize above it?) is computable further out.
- Image-language trimming: rules whose windows cannot occur in any ×9 output
  are dead weight mid-chain; intersecting the antidictionary with the image
  language would prune the conservative rules.
- A Path-B style sweep (tail/head sieve + rule DFA + full persistence only for
  escapees) would push the exhaustive frontier far past 10^100 on one machine.
