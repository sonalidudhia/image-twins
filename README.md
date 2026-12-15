# image-twins

Find duplicate and near-duplicate images, even after they have been resized,
recompressed, brightened or watermarked.

> Work in progress. This is step 1: the fingerprint core in plain Rust.
> Laravel Rust integration (model trait, `not_duplicate` validation rule,
> migration, index command) comes next.

## Try it

```bash
cargo test
cargo run --release --example compare -- photo-a.jpg photo-b.jpg
```

## Usage

```rust
use image_twins::{Fingerprint, DEFAULT_THRESHOLD};

let original = Fingerprint::from_path("listing-12.jpg")?;
let upload = Fingerprint::from_bytes(&uploaded_file_bytes)?;

if upload.is_similar(&original, DEFAULT_THRESHOLD) {
    println!("looks {}% similar to listing #12", upload.similarity(&original));
}

// Store it in a BIGINT column and read it back:
let stored: i64 = upload.to_i64();
let restored = Fingerprint::from_i64(stored);
```

## How it works

Each image becomes a 64-bit "difference hash" (dHash): the image is shrunk to a
9x8 grayscale grid and each pixel is compared with its right-hand neighbour.
Two fingerprints are compared by counting how many of the 64 bits differ.

## What it catches, measured

Tested on eight public-domain photos (see `tests/fixtures`):

| Edit | Lowest similarity |
|---|---|
| Resized to 25% | 97% |
| JPEG quality 40 | 96% |
| Brightness +25 | 94% |
| Watermark box | 93% |
| Resized + watermarked + re-saved as JPEG | 85% |
| Most similar pair of *different* photos | 77% |

The default threshold is **85%**.

## Known limits

- **Mirrored or rotated copies are not detected yet.** Planned for step 3.
- **Crops:** trimming about 1% off the edges still matches. Larger crops
  usually still match on ordinary photos, but on repeating textures (a brick
  wall, for example) a 2% crop can fall below the threshold.
- It finds *the same photo*, not *similar-looking scenes*. Two different
  photos of the same building are different photos.
