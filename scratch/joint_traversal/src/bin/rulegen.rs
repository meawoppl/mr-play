//! Open-ended death-rule generator: streams antidictionaries of ever-growing
//! look-ahead depth for each configured multiplier until a time budget runs
//! out. Rule generation is unbounded along two axes — depth t (compose more
//! x m steps; minimal rule length grows as t+2, counts grow exponentially)
//! and the multiplier itself (any element of the digit monoid). This walks
//! the depth axis, which is where the certification power compounds.
//!
//! Each completed (multiplier, depth) tier is written to
//! rules_m<multiplier>_t<depth>.txt (one rule per line, most-significant
//! digit first) and summarized on stdout. The next tier is only started if
//! the projected cost (~9x the previous tier) fits the remaining budget.
//!
//! Usage: rulegen [multipliers=789] [budget_secs=120]

use joint_traversal::minimal_death_words;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let multipliers: Vec<u32> = args
        .get(1)
        .map_or("789", |a| a.as_str())
        .bytes()
        .map(|b| (b - b'0') as u32)
        .collect();
    let budget_secs: f64 = args.get(2).map_or(120.0, |a| a.parse().unwrap());
    assert!(multipliers.iter().all(|&m| (2..=9).contains(&m)));

    let t0 = Instant::now();
    println!(
        "streaming death antidictionaries for multipliers {:?}, budget {}s",
        multipliers, budget_secs
    );
    println!(
        "{:>4} {:>6} {:>8} {:>9} {:>10}  output",
        "mult", "depth", "rules", "max len", "tier time"
    );

    let mut depth = 1u32;
    loop {
        let mut tier_cost = 0.0;
        for &m in &multipliers {
            let t_tier = Instant::now();
            let rules = minimal_death_words(depth, m);
            let dt = t_tier.elapsed().as_secs_f64();
            tier_cost += dt;
            let maxlen = rules.iter().map(|r| r.len()).max().unwrap_or(0);
            let path = format!("rules_m{}_t{}.txt", m, depth);
            let body: String = rules
                .iter()
                .map(|w| {
                    w.iter()
                        .rev()
                        .map(|d| (b'0' + d) as char)
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(&path, body + "\n").unwrap();
            println!(
                "{:>4} {:>6} {:>8} {:>9} {:>9.2}s  {}",
                m,
                depth,
                rules.len(),
                maxlen,
                dt,
                path
            );
        }
        // each extra depth widens the light cone by one digit: ~9x the word
        // space and a deeper carry recursion — project before committing
        let projected = tier_cost * 9.0;
        if t0.elapsed().as_secs_f64() + projected > budget_secs {
            println!(
                "\nstopping: depth {} complete in {:.1}s; depth {} projected ~{:.0}s exceeds budget",
                depth,
                t0.elapsed().as_secs_f64(),
                depth + 1,
                projected
            );
            break;
        }
        depth += 1;
    }
}
