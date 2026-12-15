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
- Step 2 done (first version), behind the `laravel` Cargo feature, in
  `src/integration/`: `ImageTwinsServiceProvider` (migration + command),
  `image_fingerprints` table (morphs + BIGINT fingerprint, unique per model),
  `ImageFingerprint` model (`store_for`, `similar_to::<M>`), `Fingerprintable`
  trait (MORPH_TYPE = table name), `NotDuplicate::of::<M>()` rule,
  `image-twins:index <table> <column> --root` command. Core has `find_similar`.
- Similarity search is a linear scan in Rust (portable; SQL popcount differs
  per database). BK-tree replaces it in step 3.
- laravel-rust's `database` feature doesn't compile without a driver, so
  dev-dependencies enable `database-sqlite` for this crate's own tests.
- End-to-end tests (upload, duplicate rejection, index command) were run in a
  throwaway Laravel Rust app, not in this repo yet; the demo/ app (step 4)
  should carry them.
- Checks: `cargo test`, `cargo clippy --all-targets`, and the same two with
  `--features laravel`.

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
