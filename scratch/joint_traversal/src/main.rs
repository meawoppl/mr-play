//! Joint traversal: hunt for exponent triples (s, e, n) whose product
//! 7^s * 8^e * 9^n ends in a digit tail that escapes the death rules.
//!
//! Self-contained: first generates the death-rule antidictionary (minimal
//! digit windows certified to produce a 0 within `rule_depth` applications of
//! x9, quantified over all carries), compiles it to a DFA, then runs the
//! right-to-left lifting search. A frontier node is a residue class (s, e, n)
//! mod D_j with D_j = 4 * 5^(j-1); given 2-saturation (3e >= depth) the class
//! determines the product's last j digits. Each level refines every class
//! 125-fold (5 shifts per exponent), computes the newly determined digit, and
//! keeps only children whose digit is nonzero and whose DFA state stays
//! alive. Values and exponents are GMP integers (rug), values reduced mod
//! 10^depth, so deep runs get FFT-grade multiplication. Level expansion fans
//! out across cores with rayon; children are collected as compact
//! (parent, combo, state) refs and only materialized into full nodes after
//! beam selection. Witnesses are dumped in full to witness_<depth>.txt.
//!
//! Usage: joint-traversal [tail_depth=200] [beam=40000] [seed=1] [rule_depth=2]

use rayon::prelude::*;
use rug::Integer;
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------- death rules

/// Certain output digits of a window under x9 given the carry entering it.
/// Words are least-significant-digit first throughout.
fn outs(w: &[u8], carry_in: u8) -> Vec<u8> {
    let mut c = carry_in;
    w.iter()
        .map(|&d| {
            let t = 9 * d + c;
            c = t / 10;
            t % 10
        })
        .collect()
}

/// True if every embedding of `w` yields a 0 digit within `depth` x9 steps,
/// for every possible carry entering the window at every level (conservative).
fn dies_within(w: &[u8], depth: u32) -> bool {
    for c in 0..9 {
        let o = outs(w, c);
        if o.contains(&0) {
            continue;
        }
        if depth == 1 || !dies_within(&o, depth - 1) {
            return false;
        }
    }
    true
}

fn has_known_factor(w: &[u8], known: &HashSet<Vec<u8>>, max_rule_len: usize) -> bool {
    for i in 0..w.len() {
        for j in i + 1..=(i + max_rule_len).min(w.len()) {
            if known.contains(&w[i..j]) {
                return true;
            }
        }
    }
    false
}

/// Minimal forbidden factors (antidictionary) over zeroless digits 1..=9.
/// Light cone gives max rule length depth + 2; we search one further as margin.
fn minimal_death_words(depth: u32) -> Vec<Vec<u8>> {
    let maxlen = depth as usize + 3;
    let mut found: Vec<Vec<u8>> = Vec::new();
    let mut known: HashSet<Vec<u8>> = HashSet::new();
    for len in 1..=maxlen {
        let mut w = vec![1u8; len];
        loop {
            if !has_known_factor(&w, &known, len - 1) && dies_within(&w, depth) {
                known.insert(w.clone());
                found.push(w.clone());
            }
            let mut pos = 0;
            loop {
                if pos == len {
                    break;
                }
                if w[pos] < 9 {
                    w[pos] += 1;
                    break;
                }
                w[pos] = 1;
                pos += 1;
            }
            if pos == len {
                break;
            }
        }
    }
    found
}

// ------------------------------------------------------------------ tail DFA

/// DFA scanning tail digits low-to-high. Rules are stored low-first, which is
/// exactly the reversed (right-to-left) orientation this scan needs.
struct Dfa {
    delta: Vec<[u32; 9]>, // indexed by digit-1 for digits 1..=9
    dead: u32,
}

fn build_dfa(rules: &[Vec<u8>]) -> Dfa {
    let ruleset: HashSet<&[u8]> = rules.iter().map(|r| r.as_slice()).collect();
    let mut prefixes: HashSet<Vec<u8>> = HashSet::new();
    prefixes.insert(Vec::new());
    for r in rules {
        for i in 1..r.len() {
            prefixes.insert(r[..i].to_vec());
        }
    }
    let mut states: Vec<Vec<u8>> = prefixes.iter().cloned().collect();
    states.sort_by_key(|s| (s.len(), s.clone()));
    let index: HashMap<&[u8], u32> = states
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_slice(), i as u32))
        .collect();
    let dead = states.len() as u32;

    let delta = states
        .iter()
        .map(|s| {
            let mut row = [dead; 9];
            for (di, row_entry) in row.iter_mut().enumerate() {
                let mut t = s.clone();
                t.push(di as u8 + 1);
                if (0..t.len()).any(|i| ruleset.contains(&t[i..])) {
                    continue; // completes a death rule
                }
                let hit = (0..=t.len()).find(|&i| prefixes.contains(&t[i..])).unwrap();
                *row_entry = index[&t[hit..]];
            }
            row
        })
        .collect();
    Dfa { delta, dead }
}

// ------------------------------------------------------------------ search

#[derive(Clone)]
struct Node {
    val: Integer,
    state: u32,
    s: Integer,
    e: Integer,
    n: Integer,
}

/// Compact child reference: full nodes are materialized only after the beam cut.
struct Child {
    parent: u32,
    combo: u8,
    state: u32,
}

struct XorShift(u64);
impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn tail_string(v: &Integer, depth: usize) -> String {
    let s = v.to_string();
    if s.len() >= depth {
        s[s.len() - depth..].to_string()
    } else {
        format!("{}{}", "0".repeat(depth - s.len()), s)
    }
}

/// Digit at decimal position j of v (v already reduced mod 10^depth).
fn digit_at(v: &Integer, p10j: &Integer) -> u8 {
    let q = Integer::from(v / p10j);
    q.mod_u(10) as u8
}

fn abbrev(s: &str) -> String {
    if s.len() <= 44 {
        s.to_string()
    } else {
        format!("{}...{} ({} digits)", &s[..20], &s[s.len() - 20..], s.len())
    }
}

fn verify(node: &Node, depth: usize, dfa: &Dfa, m: &Integer) -> bool {
    let (v7, (v8, v9)) = rayon::join(
        || Integer::from(7).pow_mod(&node.s, m).unwrap(),
        || {
            rayon::join(
                || Integer::from(8).pow_mod(&node.e, m).unwrap(),
                || Integer::from(9).pow_mod(&node.n, m).unwrap(),
            )
        },
    );
    let fresh = Integer::from(&v7 * &v8) * &v9 % m;
    if fresh != node.val {
        return false;
    }
    let tail = tail_string(&node.val, depth);
    let mut state = 0u32;
    for ch in tail.bytes().rev() {
        let d = ch - b'0';
        if d == 0 {
            return false;
        }
        state = dfa.delta[state as usize][(d - 1) as usize];
        if state == dfa.dead {
            return false;
        }
    }
    true
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let depth: usize = args.get(1).map_or(200, |a| a.parse().unwrap());
    let beam: usize = args.get(2).map_or(40_000, |a| a.parse().unwrap());
    let seed: u64 = args.get(3).map_or(1, |a| a.parse().unwrap());
    let rule_depth: u32 = args.get(4).map_or(2, |a| a.parse().unwrap());
    // lifts sampled per node per level (125 = exhaustive); deep runs want ~25
    let combo_k: usize = args.get(5).map_or(125, |a| a.parse().unwrap());
    assert!(depth >= 2 && combo_k >= 1 && combo_k <= 125);

    let t0 = std::time::Instant::now();
    let rules = minimal_death_words(rule_depth);
    let dfa = build_dfa(&rules);
    println!(
        "generated {} minimal death rules (depth {}, max len {}) in {:.2?}; DFA {} states + dead",
        rules.len(),
        rule_depth,
        rules.iter().map(|r| r.len()).max().unwrap_or(0),
        t0.elapsed(),
        dfa.delta.len(),
    );
    println!(
        "tail depth={} beam={} seed={} threads={} (GMP-backed values)",
        depth,
        beam,
        seed,
        rayon::current_num_threads(),
    );

    // values live mod 10^(depth+1)
    let m = Integer::from(Integer::u_pow_u(10, depth as u32 + 1));

    // 2-saturation: e representatives satisfy 3e >= depth so P == 0 mod 2^depth
    let sat_k = (depth as u64 + 11) / 12;
    let mut frontier: Vec<Node> = Vec::new();
    for s_res in 0..4u64 {
        for e_res in 0..4u64 {
            for n_res in 0..4u64 {
                let s = Integer::from(s_res);
                let e = Integer::from(e_res + 4 * sat_k);
                let n = Integer::from(n_res);
                let val = Integer::from(7).pow_mod(&s, &m).unwrap()
                    * Integer::from(8).pow_mod(&e, &m).unwrap()
                    * Integer::from(9).pow_mod(&n, &m).unwrap()
                    % &m;
                let d = val.mod_u(10) as u8;
                if d == 0 {
                    continue;
                }
                let state = dfa.delta[0][(d - 1) as usize];
                if state != dfa.dead {
                    frontier.push(Node {
                        val,
                        state,
                        s,
                        e,
                        n,
                    });
                }
            }
        }
    }
    println!("level  1: frontier {}", frontier.len());

    let mut d_period = Integer::from(4);
    let mut x7 = Integer::from(7).pow_mod(&d_period, &m).unwrap();
    let mut x8 = Integer::from(8).pow_mod(&d_period, &m).unwrap();
    let mut x9 = Integer::from(9).pow_mod(&d_period, &m).unwrap();
    let mut p10j = Integer::from(10); // 10^j at level j
    let mut rng = XorShift(seed | 1);
    let mut rate_sum = 0.0;
    let mut rate_count = 0u32;
    let t_search = std::time::Instant::now();
    let report_every = if depth > 50000 {
        200
    } else if depth > 5000 {
        1000
    } else if depth > 500 {
        100
    } else {
        25
    };

    for j in 1..depth {
        let chain = |x: &Integer| {
            let mut p: Vec<Integer> = vec![Integer::from(1)];
            for t in 1..5 {
                p.push(Integer::from(&p[t - 1] * x) % &m);
            }
            p
        };
        let (p7, (p8, p9)) =
            rayon::join(|| chain(&x7), || rayon::join(|| chain(&x8), || chain(&x9)));
        // exhaustive lifts at combo_k = 125; otherwise a per-level random sample
        let mut lift_ids: Vec<usize> = (0..125).collect();
        if combo_k < 125 {
            for i in 0..combo_k {
                let r = i + (rng.next() as usize) % (125 - i);
                lift_ids.swap(i, r);
            }
            lift_ids.truncate(combo_k);
        }
        let combos: Vec<(Integer, u64, u64, u64)> = lift_ids
            .into_par_iter()
            .map(|ci| {
                let (ts, te, tn) = (ci / 25, (ci / 5) % 5, ci % 5);
                (
                    Integer::from(&p7[ts] * &p8[te]) * &p9[tn] % &m,
                    ts as u64,
                    te as u64,
                    tn as u64,
                )
            })
            .collect();

        let dfa_ref = &dfa;
        let combos_ref = &combos;
        let m_ref = &m;
        let p10j_ref = &p10j;
        let mut children: Vec<Child> = frontier
            .par_iter()
            .enumerate()
            .flat_map_iter(|(pi, node)| {
                combos_ref
                    .iter()
                    .enumerate()
                    .filter_map(move |(ci, combo)| {
                        let val = Integer::from(&node.val * &combo.0) % m_ref;
                        let d = digit_at(&val, p10j_ref);
                        if d == 0 {
                            return None;
                        }
                        let state = dfa_ref.delta[node.state as usize][(d - 1) as usize];
                        if state == dfa_ref.dead {
                            return None;
                        }
                        Some(Child {
                            parent: pi as u32,
                            combo: ci as u8,
                            state,
                        })
                    })
            })
            .collect();

        let total = frontier.len() * combos.len();
        let alive = children.len();
        let rate = alive as f64 / total as f64;
        rate_sum += rate;
        rate_count += 1;
        if alive > beam {
            for i in 0..beam {
                let r = i + (rng.next() as usize) % (alive - i);
                children.swap(i, r);
            }
            children.truncate(beam);
        }
        if (j + 1) % report_every == 0 || j < 4 {
            println!(
                "level {:6}: children {:>8}  alive {:>8}  pass {:.4}  kept {}  [{:.1?}]",
                j + 1,
                total,
                alive,
                rate,
                children.len(),
                t_search.elapsed()
            );
        }
        if children.is_empty() {
            println!("frontier extinct at level {}", j + 1);
            return;
        }

        let frontier_ref = &frontier;
        let d_ref = &d_period;
        frontier = children
            .par_iter()
            .map(|ch| {
                let parent = &frontier_ref[ch.parent as usize];
                let (c, ts, te, tn) = &combos_ref[ch.combo as usize];
                Node {
                    val: Integer::from(&parent.val * c) % m_ref,
                    state: ch.state,
                    s: Integer::from(&parent.s) + Integer::from(d_ref * ts),
                    e: Integer::from(&parent.e) + Integer::from(d_ref * te),
                    n: Integer::from(&parent.n) + Integer::from(d_ref * tn),
                }
            })
            .collect();

        d_period *= 5;
        // x^5 = p[4] * x, reusing the chain built above
        let (n7, (n8, n9)) = rayon::join(
            || Integer::from(&p7[4] * &x7) % &m,
            || {
                rayon::join(
                    || Integer::from(&p8[4] * &x8) % &m,
                    || Integer::from(&p9[4] * &x9) % &m,
                )
            },
        );
        x7 = n7;
        x8 = n8;
        x9 = n9;
        p10j *= 10;
    }

    println!(
        "\nsearch time {:.2?}; mean per-level pass rate: {:.4}",
        t_search.elapsed(),
        rate_sum / rate_count as f64
    );
    let unique: HashSet<String> = frontier
        .iter()
        .map(|node| tail_string(&node.val, depth))
        .collect();
    println!(
        "final frontier: {} classes, {} distinct {}-digit escaping tails",
        frontier.len(),
        unique.len(),
        depth
    );

    let n_witness = frontier.len().min(2);
    let mut dump = String::new();
    println!("\nwitnesses (verified by independent recomputation):");
    for node in frontier.iter().take(n_witness) {
        let (s, e, n) = (node.s.to_string(), node.e.to_string(), node.n.to_string());
        let tail = tail_string(&node.val, depth);
        println!(
            "  7^s 8^e 9^n with\n    s={}\n    e={}\n    n={}\n    tail ...{} ({} digits)\n    [verify: {}]",
            abbrev(&s),
            abbrev(&e),
            abbrev(&n),
            &tail[tail.len() - 40.min(tail.len())..],
            tail.len(),
            verify(node, depth, &dfa, &m)
        );
        dump.push_str(&format!("s={}\ne={}\nn={}\ntail={}\n\n", s, e, n, tail));
    }
    let path = format!("witness_{}.txt", depth);
    std::fs::write(&path, dump).unwrap();
    println!("full witnesses written to {}", path);
}
