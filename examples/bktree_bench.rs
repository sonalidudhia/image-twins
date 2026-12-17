//! How much faster is a BK-tree than checking every fingerprint?
//!
//!     cargo run --release --example bktree_bench
//!
//! Uses random fingerprints, which is the hard case for a BK-tree: real photo
//! collections have clusters (near-copies, similar shots) that it skips
//! more easily. Always benchmark with `--release`: debug builds are often
//! 10-50x slower and say nothing about real speed.

use std::time::{Duration, Instant};

use image_twins::{BkTree, Fingerprint, find_similar};

/// Deterministic pseudo-random numbers (xorshift), so every run is the same.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn main() {
    let mut random = Xorshift(0x2545_F491_4F6C_DD1D);
    const QUERIES: usize = 200;

    println!(
        "{:>9} {:>9} {:>12} {:>12} {:>10} {:>14}",
        "images", "threshold", "linear scan", "BK-tree", "speed-up", "tree compares"
    );

    for size in [10_000, 100_000, 1_000_000] {
        // Rust topic: ranges + `map` + `collect`, like `collect(range(0, $n))->map(...)`.
        let items: Vec<(u64, Fingerprint)> = (0..size as u64)
            .map(|id| (id, Fingerprint::from_i64(random.next() as i64)))
            .collect();

        let build = Instant::now();
        let tree: BkTree<u64> = items.iter().copied().collect();
        let build_time = build.elapsed();

        // Search for near-copies of stored fingerprints (2 bits flipped), the
        // realistic "is this upload already here?" question.
        let queries: Vec<Fingerprint> = (0..QUERIES)
            .map(|i| {
                let stored = items[(i * 7919) % size].1.to_i64() as u64;
                Fingerprint::from_i64((stored ^ 0b101) as i64)
            })
            .collect();

        for threshold in [95, 85] {
            let linear = time(|| {
                for &q in &queries {
                    std::hint::black_box(find_similar(q, items.iter().copied(), threshold));
                }
            });
            let bk = time(|| {
                for &q in &queries {
                    std::hint::black_box(tree.find(q, threshold));
                }
            });
            let compares: usize = queries
                .iter()
                .map(|&q| tree.comparisons(q, threshold))
                .sum::<usize>()
                / QUERIES;

            println!(
                "{size:>9} {threshold:>8}% {:>12} {:>12} {:>9.1}x {:>13.1}%",
                per_query(linear, QUERIES),
                per_query(bk, QUERIES),
                linear.as_secs_f64() / bk.as_secs_f64(),
                compares as f64 * 100.0 / size as f64,
            );
        }
        println!("{:>9} (tree built in {build_time:.2?})", "");
    }
}

/// Run `work` once and return how long it took.
// Rust topic: closures as arguments. `impl FnMut()` accepts any closure that
// takes nothing and may change what it captured.
fn time(mut work: impl FnMut()) -> Duration {
    let start = Instant::now();
    work();
    start.elapsed()
}

fn per_query(total: Duration, queries: usize) -> String {
    format!("{:.2?}", total / queries as u32)
}
