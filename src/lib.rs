//! image-twins: find duplicate and near-duplicate images.
//!
//! Step 1 (this file): turn an image into a 64-bit fingerprint and compare
//! two fingerprints. Laravel integration (model trait, validation rule,
//! migration) comes in step 2 and builds on top of this.
//!
//! How it works, in one paragraph: the image is shrunk to a tiny 9x8
//! grayscale grid, and each pixel is compared with its right-hand neighbour.
//! Brighter gives a 1, darker gives a 0, which makes 64 bits (a "difference
//! hash", or dHash). Resizing, recompressing, brightening or watermarking a
//! photo barely changes which neighbour is brighter, so the bits stay nearly
//! the same, while a different photo changes many of them. Comparing two
//! fingerprints is counting the bits that differ.
//!
//! Measured on real public-domain photos (see tests/fixtures, README table):
//! resize, JPEG, brightness and watermark edits stay at 91% or higher,
//! resize + watermark + JPEG together stay at 89% or higher, and the most
//! similar pair of genuinely different photos reached 66%.

use std::path::Path;

use image::{DynamicImage, GrayImage, imageops, imageops::FilterType};
use image_hasher::{HashAlg, HasherConfig};

// ─── Errors ──────────────────────────────────────────────────────────────────
//
// Rust topic: enums + `Result` + `thiserror`.
// Rust has no exceptions. A function that can fail returns `Result<T, E>`,
// and `E` is usually an enum listing every way it can fail. `thiserror`
// writes the boring `Display`/`Error` code for us from the `#[error]` lines.
// `#[from]` lets the `?` operator convert an `image::ImageError` into ours
// automatically, the way a PHP exception would bubble up.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read or decode the image: {0}")]
    Image(#[from] image::ImageError),

    #[error("fingerprint must be 16 hexadecimal characters, got {0:?}")]
    InvalidHex(String),
}

// ─── Fingerprint ─────────────────────────────────────────────────────────────
//
// Rust topic: structs, `derive`, `Copy`.
// A "newtype": a struct wrapping one value so the compiler won't let you mix
// a fingerprint up with any other number. `u64` is exactly 64 bits, so the
// whole fingerprint fits in one database BIGINT column.
//
// `#[derive(...)]` auto-generates common behaviour: `Copy`/`Clone` (cheap to
// duplicate, so no ownership headaches), `PartialEq`/`Eq`/`Hash` (can be
// compared and used as a HashMap key), `Debug` (printable with {:?}).

/// A 64-bit perceptual fingerprint of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(u64);

/// Number of bits in a fingerprint. Used to turn a distance into a percentage.
const BITS: u32 = 64;

/// Suggested similarity (in percent) above which two images count as the
/// same photo. Chosen from measurements; re-measured on 2026-12-18 with the
/// locked dependencies: edited copies stay at 89 or higher, different photos
/// at 66 or lower.
pub const DEFAULT_THRESHOLD: u8 = 85;

impl Fingerprint {
    // Rust topic: borrowing.
    // `&DynamicImage` means "let me look at your image, I won't take it or
    // change it". The caller keeps ownership and can keep using the image.

    /// Fingerprint an image that is already decoded in memory.
    pub fn from_image(image: &DynamicImage) -> Self {
        Self::from_grid(&shrink(&image.to_luma8(), GRID_WIDTH, GRID_HEIGHT))
    }

    /// Fingerprint a photo that is already shrunk to the 9x8 grayscale grid.
    pub(crate) fn from_grid(grid: &DynamicImage) -> Self {
        // Gradient = difference hash (dHash): 64 bits from an 8x8 comparison
        // grid. In our measurements it handled watermarks and brightness
        // changes far better than the DCT-based "pHash", while still keeping
        // different photos apart. The library shrinks images itself, but
        // leaves one that is already 9x8 as it is.
        let hasher = HasherConfig::new()
            .hash_size(8, 8)
            .hash_alg(HashAlg::Gradient)
            .to_hasher();

        let hash = hasher.hash_image(grid);

        // The library gives us 8 bytes; pack them into one u64.
        // `try_into` turns a byte slice into a fixed `[u8; 8]` array. It can
        // only fail if the size isn't 8, which our config rules out, so
        // `expect` documents that assumption instead of silently ignoring it.
        let bytes: [u8; 8] = hash
            .as_bytes()
            .try_into()
            .expect("an 8x8 hash is always exactly 8 bytes");

        Fingerprint(u64::from_be_bytes(bytes))
    }

    // Rust topic: generics + trait bounds, and the `?` operator.
    // `impl AsRef<Path>` accepts anything that can act as a path: `&str`,
    // `String`, `PathBuf`... like a PHP type hint that takes several types.
    // `?` means "if this failed, return the error now; otherwise unwrap it".

    /// Read an image file from disk and fingerprint it.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, Error> {
        let image = image::open(path)?;
        Ok(Self::from_image(&image))
    }

    /// Fingerprint raw file bytes, e.g. an uploaded file's contents.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let image = image::load_from_memory(bytes)?;
        Ok(Self::from_image(&image))
    }

    /// How many of the 64 bits differ (the Hamming distance).
    /// 0 means identical, around 32 means unrelated images.
    pub fn distance(&self, other: &Fingerprint) -> u32 {
        // XOR leaves a 1 wherever the bits differ; count those 1s.
        // Both are single CPU instructions, which is why comparing is so fast.
        (self.0 ^ other.0).count_ones()
    }

    /// Similarity as a percentage, 100 = identical.
    pub fn similarity(&self, other: &Fingerprint) -> u8 {
        similarity_from_distance(self.distance(other))
    }

    /// True when the two images are at least `threshold` percent similar.
    pub fn is_similar(&self, other: &Fingerprint, threshold: u8) -> bool {
        self.similarity(other) >= threshold
    }

    // ── Storage helpers ──────────────────────────────────────────────────────
    // Databases have signed 64-bit integers, not unsigned. Reinterpreting the
    // same 64 bits as i64 (and back) loses nothing.

    /// The fingerprint as a signed integer, for a BIGINT column.
    pub fn to_i64(self) -> i64 {
        self.0 as i64
    }

    /// Rebuild a fingerprint read from a BIGINT column.
    pub fn from_i64(value: i64) -> Self {
        Fingerprint(value as u64)
    }

    /// The fingerprint as 16 hex characters, handy for logs and JSON.
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }

    /// Parse a fingerprint from 16 hex characters.
    pub fn from_hex(hex: &str) -> Result<Self, Error> {
        if hex.len() != 16 {
            return Err(Error::InvalidHex(hex.to_string()));
        }
        // `map_err` converts the parse error into our own error type.
        u64::from_str_radix(hex, 16)
            .map(Fingerprint)
            .map_err(|_| Error::InvalidHex(hex.to_string()))
    }
}

// Rust topic: implementing a standard trait.
// Implementing `Display` makes `println!("{}", fingerprint)` work, the way
// `__toString()` works in PHP.
impl std::fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// The grid a photo is shrunk to: 9 pixels per row give 8 left/right comparisons.
pub(crate) const GRID_WIDTH: u32 = 9;
pub(crate) const GRID_HEIGHT: u32 = 8;

/// Shrink a grayscale photo to a tiny grid. This is the slow part of
/// fingerprinting, because it reads every pixel of the photo.
pub(crate) fn shrink(gray: &GrayImage, width: u32, height: u32) -> DynamicImage {
    imageops::resize(gray, width, height, FilterType::Lanczos3).into()
}

/// Percent similarity for a number of differing bits.
fn similarity_from_distance(distance: u32) -> u8 {
    let same_bits = BITS - distance;
    // Integer maths: 0..=64 bits scaled to 0..=100, rounded.
    ((same_bits * 100 + BITS / 2) / BITS) as u8
}

/// The most bits two fingerprints may differ by and still be at least
/// `threshold` percent similar. `None` when no distance qualifies (above 100%).
///
/// Rust topic: `Option`. Rust has no `null`; a value that may be missing is
/// `Option<T>`: either `Some(value)` or `None`, and the compiler makes the
/// caller handle both.
pub(crate) fn similarity_to_max_distance(threshold: u8) -> Option<u32> {
    // Similarity only drops as distance grows, so the first qualifying
    // distance counting down from 64 is the largest one.
    (0..=BITS)
        .rev()
        .find(|&distance| similarity_from_distance(distance) >= threshold)
}

// ─── Searching a list ────────────────────────────────────────────────────────
//
// Rust topic: generics.
// `K` is a placeholder type chosen by the caller, like a PHP template type in
// PHPStan's `@template K`. Here it is whatever identifies an image: a database
// id (`u64`), a file name (`&str`)... The `Copy` bound says K must be cheap to
// duplicate, so we can hand it back without worrying about ownership.
// `impl IntoIterator<Item = ...>` accepts a Vec, an array, or a lazy iterator.

/// One image that looks like the one searched for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match<K> {
    /// The caller's identifier for the image, such as a database id.
    pub key: K,
    /// How similar it is, in percent.
    pub similarity: u8,
    /// How the searched image is turned or flipped compared to this one.
    /// Always `Original` unless the search tried every orientation.
    pub orientation: Orientation,
}

/// Every candidate at least `threshold` percent similar to `target`, most
/// similar first.
///
/// This checks every candidate one by one (a "linear scan"). Comparing two
/// fingerprints takes a few nanoseconds, so this is fine for tens of thousands
/// of images; step 3 adds a BK-tree for millions.
pub fn find_similar<K: Copy>(
    target: Fingerprint,
    candidates: impl IntoIterator<Item = (K, Fingerprint)>,
    threshold: u8,
) -> Vec<Match<K>> {
    let mut matches: Vec<Match<K>> = candidates
        .into_iter()
        .map(|(key, fingerprint)| Match {
            key,
            similarity: target.similarity(&fingerprint),
            orientation: Orientation::Original,
        })
        .filter(|m| m.similarity >= threshold)
        .collect();

    // `sort_by_key` sorts by whatever the closure returns, like Laravel's
    // `sortBy('similarity')`. Wrapping it in `Reverse` flips the order, so the
    // highest similarity comes first. The sort is stable: equal similarities
    // keep the caller's original order.
    matches.sort_by_key(|m| std::cmp::Reverse(m.similarity));
    matches
}

/// Like [`find_similar`], but also finds mirrored and rotated copies: every
/// candidate is compared with all 8 orientations of the target, and the best
/// one counts.
pub fn find_similar_any_orientation<K: Copy>(
    target: &Orientations,
    candidates: impl IntoIterator<Item = (K, Fingerprint)>,
    threshold: u8,
) -> Vec<Match<K>> {
    let mut matches: Vec<Match<K>> = candidates
        .into_iter()
        .map(|(key, fingerprint)| {
            // Rust topic: destructuring. A function returning a tuple can be
            // unpacked straight into names, like PHP's `[$a, $b] = f()`.
            let (similarity, orientation) = target.best_similarity(&fingerprint);
            Match {
                key,
                similarity,
                orientation,
            }
        })
        .filter(|m| m.similarity >= threshold)
        .collect();
    matches.sort_by_key(|m| std::cmp::Reverse(m.similarity));
    matches
}

// ─── Laravel Rust integration ────────────────────────────────────────────────
//
// Rust topic: conditional compilation.
// `#[cfg(feature = "laravel")]` means this module only exists when the app
// turns on the `laravel` feature in its Cargo.toml. Apps that just want the
// fingerprint maths don't download or compile the framework at all.

#[cfg(feature = "laravel")]
pub mod integration;

// ─── Fast lookup and orientations (step 3) ───────────────────────────────────

mod bktree;
mod orientation;

pub use bktree::BkTree;
pub use orientation::{Orientation, Orientations};

// Unit tests for the pure maths live next to the code, Rust-style.
// Image-based tests are in tests/fingerprint.rs.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_fingerprints_are_100_percent_similar() {
        let a = Fingerprint(0xDEAD_BEEF_0000_FFFF);
        assert_eq!(a.distance(&a), 0);
        assert_eq!(a.similarity(&a), 100);
    }

    #[test]
    fn opposite_fingerprints_are_0_percent_similar() {
        let a = Fingerprint(0);
        let b = Fingerprint(u64::MAX);
        assert_eq!(a.distance(&b), 64);
        assert_eq!(a.similarity(&b), 0);
    }

    #[test]
    fn one_different_bit_is_98_percent() {
        let a = Fingerprint(0b1000);
        let b = Fingerprint(0b0000);
        assert_eq!(a.distance(&b), 1);
        assert_eq!(a.similarity(&b), 98);
    }

    #[test]
    fn i64_round_trip_keeps_every_bit() {
        let a = Fingerprint(u64::MAX - 7); // top bit set: negative as i64
        assert!(a.to_i64() < 0);
        assert_eq!(Fingerprint::from_i64(a.to_i64()), a);
    }

    #[test]
    fn hex_round_trip() {
        let a = Fingerprint(0x0123_4567_89ab_cdef);
        assert_eq!(a.to_hex(), "0123456789abcdef");
        assert_eq!(Fingerprint::from_hex("0123456789abcdef").unwrap(), a);
    }

    #[test]
    fn bad_hex_is_an_error_not_a_panic() {
        assert!(Fingerprint::from_hex("xyz").is_err());
        assert!(Fingerprint::from_hex("zzzzzzzzzzzzzzzz").is_err());
    }

    #[test]
    fn find_similar_keeps_matches_above_the_threshold_best_first() {
        let target = Fingerprint(0);
        let candidates = [
            (1_u64, Fingerprint(0b1111)), // 4 bits off: 94%
            (2, Fingerprint(u64::MAX)),   // every bit off: 0%
            (3, Fingerprint(0)),          // identical: 100%
            (4, Fingerprint(0x3ff)),      // 10 bits off: 84%
        ];
        let found = find_similar(target, candidates, 85);
        assert_eq!(
            found,
            vec![
                Match {
                    key: 3,
                    similarity: 100,
                    orientation: Orientation::Original,
                },
                Match {
                    key: 1,
                    similarity: 94,
                    orientation: Orientation::Original,
                },
            ]
        );
    }

    #[test]
    fn threshold_to_max_distance_matches_similarity() {
        // 85% allows 9 differing bits: 55/64 rounds to 86%, 54/64 to 84%.
        assert_eq!(similarity_to_max_distance(85), Some(9));
        assert_eq!(similarity_to_max_distance(100), Some(0));
        assert_eq!(similarity_to_max_distance(0), Some(64));
        assert_eq!(similarity_to_max_distance(101), None);
        for threshold in 0..=100 {
            let max = similarity_to_max_distance(threshold).unwrap();
            assert!(similarity_from_distance(max) >= threshold);
            if max < BITS {
                assert!(similarity_from_distance(max + 1) < threshold);
            }
        }
    }

    #[test]
    fn find_similar_on_nothing_finds_nothing() {
        let none: Vec<(u64, Fingerprint)> = Vec::new();
        assert!(find_similar(Fingerprint(0), none, 85).is_empty());
    }
}
