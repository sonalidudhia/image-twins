# image-twins

Find duplicate and near-duplicate images, even after they have been resized,
recompressed, brightened or watermarked.

> Work in progress. Done: fingerprint core, Laravel Rust integration (behind
> the `laravel` feature), mirrored/rotated detection, and a demo app.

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

## In a Laravel Rust app

```toml
image-twins = { git = "https://github.com/sonalidudhia/image-twins", features = ["laravel"] }
```

```rust
// src/app.rs
.with_providers(|providers| {
    providers.add(image_twins::integration::ImageTwinsServiceProvider);
})

// your model
impl Fingerprintable for Post {
    const MORPH_TYPE: &'static str = "posts"; // the table name
    fn fingerprint_key(&self) -> u64 { self.id }
}

// a form: reject re-uploads of existing photos
#[validate(required, image, NotDuplicate::of::<Post>())]
photo: UploadedFile,

// after saving, remember the fingerprint
ImageFingerprint::store_for(&post, Fingerprint::from_bytes(&bytes)?).await?;

// look-alikes, most similar first
let matches = ImageFingerprint::similar_to::<Post>(fingerprint, 85).await?;
```

Then `laravel migrate`, and fingerprint images uploaded before:

```bash
laravel image-twins:index posts image_path --root storage/app/public
```

## Demo app

`demo/` is a Laravel Rust app with an upload page: upload a photo, then a
resized, watermarked, mirrored or rotated copy, and the copy is rejected and
shown next to the photo it matched. See [demo/README.md](demo/README.md).

## How it works

Each image becomes a 64-bit "difference hash" (dHash): the image is shrunk to a
9x8 grayscale grid and each pixel is compared with its right-hand neighbour.
Two fingerprints are compared by counting how many of the 64 bits differ.

## What it catches, measured

Tested on eight public-domain photos (see `tests/fixtures`), with the
dependency versions in `Cargo.lock`:

| Edit | Lowest similarity |
|---|---|
| Resized to 25% | 100% |
| JPEG quality 40 | 91% (brick wall) |
| Brightness +25 | 100% |
| Watermark box | 92% (brick wall) |
| Resized + watermarked + re-saved as JPEG | 89% (brick wall) |
| Most similar pair of *different* photos | 66% |

Different JPEG decoder versions can shift a fingerprint by a bit or so, so
these numbers can move by a point or two after `cargo update`.

The default threshold is **85%**.

### Mirrored and rotated copies

Searching with `Orientations` fingerprints the uploaded image in all 8
orientations (4 rotations, each mirrored or not); stored fingerprints don't
change. The `NotDuplicate` rule does this automatically.

| Edit | Lowest similarity |
|---|---|
| Any of the 8 orientations | 100% |
| Mirrored + resized + watermarked + re-saved as JPEG | 88% |
| Rotated or flipped vertically + resized + watermarked + JPEG | 80% (brick wall) |
| Most similar pair of *different* photos, best of 8 orientations | 69% |

It costs 8 hashes instead of 1: about 11 ms instead of 1 ms for a 640 px photo.

```rust
use image_twins::{Orientations, find_similar_any_orientation};

let upload = Orientations::from_bytes(&uploaded_file_bytes)?;
for m in find_similar_any_orientation(&upload, stored_fingerprints, 85) {
    println!("#{} {}% ({})", m.key, m.similarity, m.orientation.describe());
}
```

### Fast lookup: BK-tree vs checking everything

`BkTree` indexes fingerprints so a search can skip branches that can't
match. Measured with `cargo run --release --example bktree_bench` on random
fingerprints (Apple Silicon):

| Images | Threshold | Check everything | BK-tree |
|---|---|---|---|
| 1,000,000 | 95% | 0.70 ms | 0.55 ms |
| 1,000,000 | 85% | 0.70 ms | 26 ms |

At the default 85% a match may differ in 9 of 64 bits, which is too wide for
the tree to skip much: it still visits about half the nodes, and jumping
around memory costs more than the plain scan's tight loop. Checking a million
fingerprints one by one takes under a millisecond, so `find_similar` stays
the default and the Laravel integration uses it.

## Known limits

- **Turned and heavily edited textures:** a rotated or vertically flipped
  copy that is also resized, watermarked and re-saved stays at 86%+ on
  ordinary photos, but repeating textures can drop below the threshold (brick
  wall: 80%). Mirrored left to right stays at 88%+.
- **Crops:** trimming about 1% off the edges still matches. Larger crops
  usually still match on ordinary photos, but on repeating textures (a brick
  wall, for example) a 2% crop can fall below the threshold.
- It finds *the same photo*, not *similar-looking scenes*. Two different
  photos of the same building are different photos.
