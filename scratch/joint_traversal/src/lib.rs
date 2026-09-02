//! Death-rule generation and DFA compilation for multiplicative persistence.
//!
//! For any integer multiplier m, N -> m*N is a finite-state transducer on
//! decimal digits (state = carry, bounded by m-1). "Contains a 0 within t
//! applications of x m" is therefore a regular property; quantifying over all
//! carries entering a window yields sound death certificates, and the minimal
//! forbidden factors form the antidictionary. Everything here is parameterized
//! by (multiplier, look-ahead depth), so rule generation extends without bound
//! along both axes.

use std::collections::{HashMap, HashSet};

/// Certain output digits of a window under x m given the carry entering it.
/// Words are least-significant-digit first throughout.
pub fn outs(w: &[u8], carry_in: u32, m: u32) -> Vec<u8> {
    let mut c = carry_in;
    w.iter()
        .map(|&d| {
            let t = m * d as u32 + c;
            c = t / 10;
            (t % 10) as u8
        })
        .collect()
}

/// True if every embedding of `w` yields a 0 digit within `depth` x m steps,
/// for every possible carry entering the window at every level (conservative).
pub fn dies_within(w: &[u8], depth: u32, m: u32) -> bool {
    for c in 0..m {
        let o = outs(w, c, m);
        if o.contains(&0) {
            continue;
        }
        if depth == 1 || !dies_within(&o, depth - 1, m) {
            return false;
        }
    }
    true
}

pub fn has_known_factor(w: &[u8], known: &HashSet<Vec<u8>>, max_rule_len: usize) -> bool {
    for i in 0..w.len() {
        for j in i + 1..=(i + max_rule_len).min(w.len()) {
            if known.contains(&w[i..j]) {
                return true;
            }
        }
    }
    false
}

/// Minimal forbidden factors (antidictionary) over zeroless digits 1..=9 for
/// death within `depth` applications of x m. Light cone gives max rule length
/// depth + 2; we search one further as margin.
pub fn minimal_death_words(depth: u32, m: u32) -> Vec<Vec<u8>> {
    let maxlen = depth as usize + 3;
    let mut found: Vec<Vec<u8>> = Vec::new();
    let mut known: HashSet<Vec<u8>> = HashSet::new();
    for len in 1..=maxlen {
        let mut w = vec![1u8; len];
        loop {
            if !has_known_factor(&w, &known, len - 1) && dies_within(&w, depth, m) {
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

/// Union of the antidictionaries for several multipliers, re-minimalized
/// across the union (a word is dropped if another kept word is a factor).
pub fn union_rules(depth: u32, multipliers: &[u32]) -> (Vec<(u32, usize)>, Vec<Vec<u8>>) {
    let mut per_m = Vec::new();
    let mut all: HashSet<Vec<u8>> = HashSet::new();
    for &m in multipliers {
        let rules = minimal_death_words(depth, m);
        per_m.push((m, rules.len()));
        all.extend(rules);
    }
    let mut sorted: Vec<Vec<u8>> = all.into_iter().collect();
    sorted.sort_by_key(|w| (w.len(), w.clone()));
    let mut kept: HashSet<Vec<u8>> = HashSet::new();
    let mut out = Vec::new();
    for w in sorted {
        if !has_known_factor(&w, &kept, w.len() - 1) {
            kept.insert(w.clone());
            out.push(w);
        }
    }
    (per_m, out)
}

/// DFA scanning tail digits low-to-high. Rules are stored low-first, which is
/// exactly the reversed (right-to-left) orientation this scan needs.
pub struct Dfa {
    pub delta: Vec<[u32; 9]>, // indexed by digit-1 for digits 1..=9
    pub dead: u32,
}

pub fn build_dfa(rules: &[Vec<u8>]) -> Dfa {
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
