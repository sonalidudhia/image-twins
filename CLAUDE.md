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
  per database). Step 3 measured that a BK-tree is slower than the scan at
  the default 85% (radius 9 bits visits ~50% of nodes; 26 ms vs 0.7 ms per
  query on 1M fingerprints) and only 1.3-1.6x faster at 95%. `BkTree` exists
  in core (tested against the scan), but nothing uses it by default.
- Step 3: `Orientation` (8 rotations/mirrors), `Orientations::of/from_bytes`
  (8 fingerprints of the searched image; stored side unchanged),
  `find_similar_any_orientation`; `Match` has an `orientation` field.
  `NotDuplicate` checks all 8 and names the orientation in its message.
  Measured: any orientation 100%; mirrored + resize/watermark/JPEG 88%+;
  turned + edits drops to 80% on the brick wall (known-limitation test);
  different photos best-of-8 max 69%.
- On laravel-rust 0.4 (0.4 made `InputValue` opaque: use `as_file()`).
- laravel-rust's `database` feature (still in 0.4) doesn't compile without a driver, so
  dev-dependencies enable `database-sqlite` for this crate's own tests.
- Step 4 done: `demo/` is a Laravel Rust 0.4 app (Inertia + React, SQLite)
  using the crate via `path = ".."`. Upload page `/` (Photos/Index), POST
  `/photos` with `NotDuplicate`, side-by-side view of the match. Its
  `tests/photos.rs` holds the end-to-end tests. `demo/` is excluded from the
  published crate. `demo/AGENTS.md` has the app's own conventions.
- Step 5 in progress: PHP comparison done (`benchmark/README.md`, Rust side
  `examples/php_comparison.rs`; run PHP with `-n` or Xdebug skews it): hashing
  1.3-1.9x faster, in-memory search ~400x, accuracy about equal. README GIF in
  `docs/demo.gif`. Crate metadata + MIT LICENSE ready for crates.io.
- `Orientations::of` shrinks the photo twice (9x8 and 8x9) and turns the tiny
  grids instead of the photo: 120 ms instead of 630 ms at 12 MP, with
  bit-identical results (0 of 3,944 fingerprints changed; guarded by a test).
- Checks: `cargo test`, `cargo clippy --all-targets`, and the same two with
  `--features laravel`; in `demo/`: `cargo test`, `cargo clippy --all-targets`,
  `cargo fmt`, `npm run check`, `npm run types:check`.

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
