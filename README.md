# image-twins

Find duplicate and near-duplicate images, even after they have been resized,
recompressed, brightened or watermarked.

![Uploading a mirrored, shrunk and watermarked copy of a photo: it is rejected as 95% similar and shown next to the original](docs/demo.gif)

## Install

```bash
cargo add image-twins
```

Or clone the repository and compare two photos of your own:

```bash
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
image-twins = { version = "0.1", features = ["laravel"] }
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
shown next to the photo it matched. See [demo/README.md](https://github.com/sonalidudhia/image-twins/tree/main/demo).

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

The photo is shrunk twice instead of once, and the 8 turns are done on the tiny
shrunk grid. On top of decoding the file, that takes about 2.3 ms instead of
1.2 ms for a 600x400 photo, and 120 ms instead of 62 ms for a 4000x3000 one
(Apple M1).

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

## Compared with PHP

Against [jenssegers/imagehash](https://github.com/jenssegers/imagehash), which
uses the same algorithm, on the same files (Apple M1, PHP 8.4 with JIT):

| | image-twins | PHP, GD | PHP, Imagick |
|---|---|---|---|
| Fingerprint a 600x400 JPEG | 2.3 ms | 3.2 ms | 3.8 ms |
| Fingerprint a 4000x3000 JPEG | 100 ms | 132 ms | 189 ms |
| Search 100,000 fingerprints in memory | 0.08 ms | 33 ms | (same) |

Accuracy is close: each library scores higher on some edits, and both get
every test pair right at 85%. Full results, caveats and how to run it:
[benchmark/README.md](https://github.com/sonalidudhia/image-twins/blob/main/benchmark/README.md).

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

## License

MIT, see [LICENSE](LICENSE). The test photos are public domain or CC0, see
`tests/fixtures/README.md`.
