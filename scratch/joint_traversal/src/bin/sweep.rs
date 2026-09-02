//! Exhaustive multiplicative-persistence sweep of all numbers below 10^N.
//!
//! Every number reduces (product-preservingly) to a canonical digit multiset:
//! a prefix from {"", 2, 3, 4, 6, 26, 36, 46} followed by 7^s 8^e 9^n, or a
//! 5-run family {5^f, 3*5^f} followed by 7^s 9^n (a 5 beside any even digit
//! caps persistence at 2, so those multisets are skipped). Sweeping the
//! canonical multisets therefore finds the exact persistence spectrum of the
//! full range. Results are deduplicated by digit histogram.
//!
//! Usage: sweep [max_digits=100]

use rayon::prelude::*;
use rug::Integer;
use std::collections::{HashMap, HashSet};

type Hist = [u8; 10];

fn persistence(mut v: Integer) -> u32 {
    let mut p = 0u32;
    while v >= 10 {
        let s = v.to_string();
        let mut prod = Integer::from(1);
        let mut acc: u128 = 1;
        for b in s.bytes() {
            acc *= (b - b'0') as u128;
            if acc == 0 {
                break;
            }
            if acc > u128::MAX / 10 {
                prod *= Integer::from(acc);
                acc = 1;
            }
        }
        prod *= Integer::from(acc);
        v = prod;
        p += 1;
    }
    p
}

fn pow_small(base: u32, exp: u32) -> Integer {
    Integer::from(Integer::u_pow_u(base, exp))
}

/// Candidate = digit histogram; persistence = 1 + persistence(digit product).
fn eval(hist: Hist) -> u32 {
    let mut prod = Integer::from(1);
    for (d, &count) in hist.iter().enumerate().skip(2) {
        if count > 0 {
            prod *= pow_small(d as u32, count as u32);
        }
    }
    1 + persistence(prod)
}

fn smallest_from_hist(hist: &Hist) -> String {
    let mut s = String::new();
    for (d, &count) in hist.iter().enumerate() {
        for _ in 0..count {
            s.push((b'0' + d as u8) as char);
        }
    }
    s
}

fn hist_of(prefix: &[u8], fives: u8, sevens: u8, eights: u8, nines: u8) -> Hist {
    let mut h = [0u8; 10];
    for &d in prefix {
        h[d as usize] += 1;
    }
    h[5] += fives;
    h[7] += sevens;
    h[8] += eights;
    h[9] += nines;
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let max_digits: usize = args.get(1).map_or(100, |a| a.parse().unwrap());
    println!(
        "sweeping all numbers below 10^{} via canonical multisets ({} threads)",
        max_digits,
        rayon::current_num_threads()
    );
    let t0 = std::time::Instant::now();

    const SEN_PREFIXES: [&[u8]; 8] = [&[], &[2], &[3], &[4], &[6], &[2, 6], &[3, 6], &[4, 6]];
    const FIVE_PREFIXES: [&[u8]; 2] = [&[], &[3]];

    // per-shell maps p -> set of histograms, merged at the end
    let shard: Vec<HashMap<u32, HashSet<Hist>>> = (2..=max_digits)
        .into_par_iter()
        .map(|total| {
            let mut local: HashMap<u32, HashSet<Hist>> = HashMap::new();
            let mut record = |h: Hist, p: u32| {
                if p >= 3 {
                    local.entry(p).or_default().insert(h);
                }
            };
            for prefix in SEN_PREFIXES {
                if prefix.len() > total {
                    continue;
                }
                let r = (total - prefix.len()) as u8;
                for s in 0..=r {
                    for e in 0..=(r - s) {
                        let h = hist_of(prefix, 0, s, e, r - s - e);
                        record(h, eval(h));
                    }
                }
            }
            for prefix in FIVE_PREFIXES {
                if prefix.len() + 1 > total {
                    continue;
                }
                let r = (total - prefix.len()) as u8;
                for f in 1..=r {
                    for s in 0..=(r - f) {
                        let h = hist_of(prefix, f, s, 0, r - f - s);
                        record(h, eval(h));
                    }
                }
            }
            local
        })
        .collect();

    let mut by_p: HashMap<u32, HashSet<Hist>> = HashMap::new();
    for local in shard {
        for (p, hs) in local {
            by_p.entry(p).or_default().extend(hs);
        }
    }

    let mut ps: Vec<u32> = by_p.keys().copied().collect();
    ps.sort();
    println!(
        "\npersistence spectrum over all numbers < 10^{} (canonical multisets, deduplicated):",
        max_digits
    );
    for &p in &ps {
        let hs = &by_p[&p];
        let mut examples: Vec<String> = hs.iter().map(smallest_from_hist).collect();
        examples.sort_by_key(|s| (s.len(), s.clone()));
        let min_digits = examples[0].len();
        print!(
            "  p={:2}: {:>7} multisets, smallest has {:>3} digits",
            p,
            hs.len(),
            min_digits
        );
        if p >= 8 {
            print!("  e.g. {}", examples[0]);
        }
        println!();
    }
    let max_p = *ps.last().unwrap();
    println!(
        "\nmaximum persistence below 10^{}: {}  (elapsed {:.2?})",
        max_digits,
        max_p,
        t0.elapsed()
    );
}
