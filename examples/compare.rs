//! Try it on your own photos:
//!
//!     cargo run --release --example compare -- photo-a.jpg photo-b.jpg
//!
//! Rust topics: reading command-line args, `match` on a `Result`,
//! and returning `Result` from `main` so `?` works there too.

use std::time::Instant;

use image_twins::{DEFAULT_THRESHOLD, Fingerprint};

fn main() -> Result<(), image_twins::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `match` on a slice pattern: exactly two arguments, or show usage.
    let (path_a, path_b) = match args.as_slice() {
        [a, b] => (a, b),
        _ => {
            eprintln!("usage: cargo run --release --example compare -- <image-a> <image-b>");
            std::process::exit(2);
        }
    };

    let started = Instant::now();
    let a = Fingerprint::from_path(path_a)?;
    let b = Fingerprint::from_path(path_b)?;
    let elapsed = started.elapsed();

    let similarity = a.similarity(&b);
    println!("{path_a}: {a}");
    println!("{path_b}: {b}");
    println!(
        "similarity: {similarity}% ({} of 64 bits differ)",
        a.distance(&b)
    );
    println!(
        "verdict: {}",
        if similarity >= DEFAULT_THRESHOLD {
            "same photo"
        } else {
            "different photos"
        }
    );
    println!("time: {elapsed:.2?} to decode and fingerprint both images");
    Ok(())
}
