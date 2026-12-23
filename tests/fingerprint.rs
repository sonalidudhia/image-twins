//! Real-photo tests: does the fingerprint survive the edits people make when
//! they re-upload someone else's photo, and does it tell different photos
//! apart? Photos are public domain / CC0, see tests/fixtures/README.md.

use std::io::Cursor;
use std::path::PathBuf;

use image::{DynamicImage, ImageFormat, Rgb, imageops};
use image_twins::{DEFAULT_THRESHOLD, Fingerprint, Orientation, Orientations};

const PHOTOS: [&str; 8] = [
    "astronaut",
    "brick",
    "chelsea",
    "clock",
    "coffee",
    "coins",
    "hubble_deep_field",
    "rocket",
];

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn fixture(name: &str) -> PathBuf {
    // CARGO_MANIFEST_DIR is the package root, so tests work from any directory.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.jpg"))
}

fn photo(name: &str) -> DynamicImage {
    image::open(fixture(name)).expect("fixture exists")
}

fn fp(img: &DynamicImage) -> Fingerprint {
    Fingerprint::from_image(img)
}

fn resized(img: &DynamicImage, scale: f32) -> DynamicImage {
    let w = (img.width() as f32 * scale) as u32;
    let h = (img.height() as f32 * scale) as u32;
    img.resize_exact(w, h, imageops::FilterType::Triangle)
}

fn jpeg(img: &DynamicImage, quality: u8) -> DynamicImage {
    let mut buf = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    img.to_rgb8().write_with_encoder(encoder).unwrap();
    image::load_from_memory_with_format(&buf, ImageFormat::Jpeg).unwrap()
}

/// Cut `percent` off every edge.
fn cropped(img: &DynamicImage, percent: f32) -> DynamicImage {
    let dx = (img.width() as f32 * percent / 100.0) as u32;
    let dy = (img.height() as f32 * percent / 100.0) as u32;
    img.crop_imm(dx, dy, img.width() - 2 * dx, img.height() - 2 * dy)
}

/// Stamp a solid white "watermark" box in the bottom-right corner.
fn watermarked(img: &DynamicImage) -> DynamicImage {
    let mut out = img.to_rgb8();
    let (w, h) = out.dimensions();
    for y in h * 88 / 100..h * 96 / 100 {
        for x in w * 70 / 100..w * 96 / 100 {
            out.put_pixel(x, y, Rgb([255, 255, 255]));
        }
    }
    DynamicImage::ImageRgb8(out)
}

/// Run one edit on every photo and return the lowest similarity, plus which photo.
// Rust topic: passing a function as an argument. `impl Fn(&DynamicImage) -> DynamicImage`
// accepts any closure with that shape, like a PHP `callable` with a type.
fn worst_case(edit: impl Fn(&DynamicImage) -> DynamicImage) -> (u8, &'static str) {
    PHOTOS
        .iter()
        .map(|&name| {
            let original = photo(name);
            (fp(&original).similarity(&fp(&edit(&original))), name)
        })
        .min()
        .unwrap()
}

// ─── Same photo, edited: should match ────────────────────────────────────────

#[test]
fn identical_image_is_100_percent() {
    let img = photo("coffee");
    assert_eq!(fp(&img).similarity(&fp(&img)), 100);
}

#[test]
fn survives_resizing_to_a_quarter() {
    let (s, name) = worst_case(|img| resized(img, 0.25));
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn survives_heavy_jpeg_compression() {
    let (s, name) = worst_case(|img| jpeg(img, 40));
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn survives_brightness_change() {
    let (s, name) = worst_case(|img| img.brighten(25));
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn survives_a_watermark() {
    let (s, name) = worst_case(watermarked);
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn survives_resize_plus_watermark_plus_jpeg() {
    // The realistic re-upload: downloaded, shrunk, watermarked, saved again.
    let (s, name) = worst_case(|img| jpeg(&watermarked(&resized(img, 0.5)), 60));
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn survives_trimming_the_edges() {
    // 1% off every side, e.g. a border removed when re-saving.
    let (s, name) = worst_case(|img| cropped(img, 1.0));
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

// ─── Different photos: should NOT match ──────────────────────────────────────

#[test]
fn different_photos_stay_below_the_threshold() {
    let prints: Vec<(Fingerprint, &str)> = PHOTOS.iter().map(|&n| (fp(&photo(n)), n)).collect();
    for (i, (a, name_a)) in prints.iter().enumerate() {
        for (b, name_b) in &prints[i + 1..] {
            let s = a.similarity(b);
            assert!(
                s < DEFAULT_THRESHOLD,
                "{name_a} and {name_b} look {s}% similar"
            );
        }
    }
}

// ─── Known limitations, documented as tests ──────────────────────────────────

#[test]
fn a_single_fingerprint_does_not_see_a_mirrored_copy() {
    // A plain dHash does not see a flipped copy as the same photo, which is
    // why searches use `Orientations` (see `turned_or_mirrored_copies_are_found_and_named`).
    let img = photo("astronaut");
    let s = fp(&img).similarity(&fp(&img.fliph()));
    assert!(
        s < DEFAULT_THRESHOLD,
        "mirrored copy unexpectedly matched at {s}%"
    );
}

#[test]
fn bigger_crops_of_repeating_textures_can_slip_below_the_threshold() {
    // Cropping shifts the comparison grid. On ordinary photos a 2% crop still
    // matches, but on a repeating pattern like a brick wall it can drop under
    // the default. Recorded here so the README can be honest about it.
    let (s, _) = worst_case(|img| cropped(img, 2.0));
    assert!(
        s < DEFAULT_THRESHOLD,
        "2% crops now always match ({s}%): update the README"
    );
    let brick = photo("brick");
    let photo_like = photo("coffee");
    assert!(fp(&photo_like).similarity(&fp(&cropped(&photo_like, 2.0))) >= DEFAULT_THRESHOLD);
    assert!(fp(&brick).similarity(&fp(&cropped(&brick, 2.0))) < DEFAULT_THRESHOLD);
}

// ─── Reading from bytes and disk ─────────────────────────────────────────────

#[test]
fn from_path_matches_from_image() {
    assert_eq!(
        Fingerprint::from_path(fixture("rocket")).unwrap(),
        fp(&photo("rocket"))
    );
}

#[test]
fn from_bytes_matches_from_image() {
    let img = photo("clock");
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    assert_eq!(Fingerprint::from_bytes(&png).unwrap(), fp(&img));
}

#[test]
fn garbage_bytes_return_an_error() {
    assert!(Fingerprint::from_bytes(b"definitely not an image").is_err());
}

#[test]
fn missing_file_returns_an_error() {
    assert!(Fingerprint::from_path("does/not/exist.jpg").is_err());
}

// ─── Turned and flipped copies (step 3) ──────────────────────────────────────
//
// `Orientations::of` fingerprints the uploaded image in all 8 orientations;
// the stored side stays one plain fingerprint per image.

#[test]
fn turning_the_small_grid_equals_turning_the_photo() {
    // `Orientations::of` shrinks first and turns after, which is much faster.
    // It must give the same bits as turning the full-size photo.
    for name in PHOTOS {
        let photo = photo(name);
        for (turn, fingerprint) in Orientations::of(&photo).iter() {
            assert_eq!(fingerprint, fp(&turn.apply(&photo)), "{name} {turn:?}");
        }
    }
}

#[test]
fn turned_or_mirrored_copies_are_found_and_named() {
    for name in PHOTOS {
        let original = photo(name);
        let stored = fp(&original);
        for turn in Orientation::ALL {
            let (s, found) = Orientations::of(&turn.apply(&original)).best_similarity(&stored);
            assert!(s >= DEFAULT_THRESHOLD, "{name} {turn:?}: only {s}% similar");
            assert_eq!(found, turn, "{name}: {turn:?} reported as {found:?}");
        }
    }
}

#[test]
fn a_mirrored_reupload_with_edits_is_found() {
    // The common real case: flipped to dodge duplicate checks, then shrunk,
    // watermarked and re-saved. Measured lowest: 88% (brick).
    let (s, name) = PHOTOS
        .iter()
        .map(|&name| {
            let original = photo(name);
            let copy = jpeg(&watermarked(&resized(&original.fliph(), 0.5)), 60);
            (
                Orientations::of(&copy).best_similarity(&fp(&original)).0,
                name,
            )
        })
        .min()
        .unwrap();
    assert!(s >= DEFAULT_THRESHOLD, "{name}: only {s}% similar");
}

#[test]
fn different_photos_stay_below_the_threshold_in_any_orientation() {
    // Trying 8 orientations gives 8 chances of a false match. Measured
    // highest: 69% (clock vs rocket), against 66% for plain fingerprints.
    for name_a in PHOTOS {
        let turned = Orientations::of(&photo(name_a));
        for name_b in PHOTOS.iter().filter(|&&b| b != name_a) {
            let (s, turn) = turned.best_similarity(&fp(&photo(name_b)));
            assert!(
                s < DEFAULT_THRESHOLD,
                "{name_a} and {name_b} look {s}% similar ({turn:?})"
            );
        }
    }
}

#[test]
fn turned_and_heavily_edited_textures_can_slip_below_the_threshold() {
    // Known limitation, measured: turned + resized + watermarked + JPEG copies
    // stay at 86%+ on ordinary photos, but the brick wall drops to 80%
    // (rotated 270° and mirrored) and the Hubble field to 83%. Recorded so the
    // README stays honest.
    let worst = |name: &str| {
        let original = photo(name);
        let stored = fp(&original);
        Orientation::ALL
            .iter()
            .map(|turn| {
                let copy = jpeg(&watermarked(&resized(&turn.apply(&original), 0.5)), 60);
                Orientations::of(&copy).best_similarity(&stored).0
            })
            .min()
            .unwrap()
    };
    assert!(worst("coffee") >= DEFAULT_THRESHOLD);
    let brick = worst("brick");
    assert!(
        brick < DEFAULT_THRESHOLD,
        "turned + edited bricks now always match ({brick}%): update the README"
    );
}
