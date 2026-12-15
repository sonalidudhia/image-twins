# image-twins
Duplicate / near-duplicate image detection for Laravel Rust, built while
learning Rust. Owner is an experienced Laravel/PHP dev, new to Rust: explain
Rust concepts briefly when introducing them, and keep the teaching comments
in the code.

## Current state
- Step 1 done: `Fingerprint` (64-bit dHash via image_hasher, HashAlg::Gradient 8x8),
  `distance`, `similarity` (percent), `is_similar`, i64/hex storage helpers,
  `DEFAULT_THRESHOLD = 85`.
- dHash was chosen over pHash after measuring on real photos: pHash dropped to
  54% on a watermark; dHash stayed at 93%+.
- Tests use public-domain photos in tests/fixtures (credits in its README).

## Roadmap
2. Laravel Rust integration: service provider, migration (fingerprint BIGINT
   column table), model trait/derive, `similar_to()` query, `not_duplicate`
   validation rule, index command for existing images.
3. BK-tree for fast lookup across many fingerprints; detect mirrored/rotated copies.
4. demo/ app: upload page showing "94% similar to #12".
5. Benchmark vs PHP (jenssegers/imagehash), README with GIF, publish to crates.io, video.

## Rules
- Never modify dependency source code; fixes go upstream.
- Never lower thresholds or weaken tests to make them pass; report measured numbers.
- Run `cargo test`, `cargo clippy --all-targets`, `cargo fmt` before every commit.
