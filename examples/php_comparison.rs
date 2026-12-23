//! The Rust side of the comparison with PHP's jenssegers/imagehash.
//!
//!     cargo run --release --example php_comparison
//!     php benchmark/php/bench.php        (see benchmark/README.md)
//!
//! This side runs first: it writes the test images and random fingerprints to
//! `target/php-comparison/`, so PHP measures exactly the same files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, Rgb, imageops::FilterType};
use image_twins::{DEFAULT_THRESHOLD, Fingerprint, find_similar};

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
const EDITS: [&str; 5] = ["resize", "jpeg40", "brighten", "watermark", "combined"];

// Rust topic: `Box<dyn Error>` means "any error type". Handy in small programs
// where `?` meets several kinds of errors; libraries use their own error enum.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("target/php-comparison");
    fs::create_dir_all(&out)?;
    write_images(root, &out)?;

    println!("Fingerprint one image, from file bytes (median)");
    for file in ["original-coffee.jpg", "large.jpg"] {
        let bytes = fs::read(out.join(file))?;
        let runs = if file == "large.jpg" { 15 } else { 200 };
        let time = median(runs, || {
            std::hint::black_box(Fingerprint::from_bytes(&bytes).unwrap());
        });
        println!("  {file:<20} {:>9.2} ms", time.as_secs_f64() * 1000.0);
    }

    println!("Lowest similarity after an edit");
    let read = |name: String| Fingerprint::from_path(out.join(name));
    let mut originals = Vec::new();
    for photo in PHOTOS {
        originals.push(read(format!("original-{photo}.jpg"))?);
    }
    for edit in EDITS {
        let mut lowest = (100, "");
        for (photo, original) in PHOTOS.iter().zip(&originals) {
            let copy = read(format!("{edit}-{photo}.{}", extension(edit)))?;
            lowest = lowest.min((original.similarity(&copy), photo));
        }
        println!("  {edit:<20} {:>3}%  {}", lowest.0, lowest.1);
    }
    let mut highest = 0;
    for (i, a) in originals.iter().enumerate() {
        for b in &originals[i + 1..] {
            highest = highest.max(a.similarity(b));
        }
    }
    println!("  {:<20} {highest:>3}%  (highest)", "different photos");

    println!("Search {} stored fingerprints (median)", 100_000);
    let mut random = 0x2545_F491_4F6C_DD1D_u64;
    let stored: Vec<(u64, Fingerprint)> = (0..100_000)
        .map(|id| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            (id, Fingerprint::from_i64(random as i64))
        })
        .collect();
    let lines: Vec<String> = stored.iter().map(|(_, f)| f.to_hex()).collect();
    fs::write(out.join("fingerprints.txt"), lines.join("\n"))?;

    let query = Fingerprint::from_i64(stored[500].1.to_i64() ^ 0b101);
    let search = || find_similar(query, stored.iter().copied(), DEFAULT_THRESHOLD);
    let time = median(200, || {
        std::hint::black_box(search());
    });
    println!(
        "  {} match(es)           {:>9.3} ms",
        search().len(),
        time.as_secs_f64() * 1000.0
    );
    Ok(())
}

fn extension(edit: &str) -> &'static str {
    // Edits that aren't about JPEG are saved losslessly, so nothing else changes.
    match edit {
        "jpeg40" | "combined" => "jpg",
        _ => "png",
    }
}

/// The same edits as tests/fingerprint.rs, saved as files.
fn write_images(root: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    for photo in PHOTOS {
        let source: PathBuf = root.join(format!("tests/fixtures/{photo}.jpg"));
        fs::copy(&source, out.join(format!("original-{photo}.jpg")))?;
        let img = image::open(&source)?;

        resized(&img, 0.25).save(out.join(format!("resize-{photo}.png")))?;
        img.brighten(25)
            .save(out.join(format!("brighten-{photo}.png")))?;
        watermarked(&img).save(out.join(format!("watermark-{photo}.png")))?;
        save_jpeg(&img, 40, &out.join(format!("jpeg40-{photo}.jpg")))?;
        let combined = watermarked(&resized(&img, 0.5));
        save_jpeg(&combined, 60, &out.join(format!("combined-{photo}.jpg")))?;
    }

    // A 12-megapixel file, the size a phone uploads.
    let large = image::open(root.join("tests/fixtures/coffee.jpg"))?.resize_exact(
        4000,
        3000,
        FilterType::CatmullRom,
    );
    save_jpeg(&large, 90, &out.join("large.jpg"))
}

fn save_jpeg(
    img: &DynamicImage,
    quality: u8,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(fs::File::create(path)?);
    img.to_rgb8()
        .write_with_encoder(JpegEncoder::new_with_quality(file, quality))?;
    Ok(())
}

fn resized(img: &DynamicImage, scale: f32) -> DynamicImage {
    let w = (img.width() as f32 * scale) as u32;
    let h = (img.height() as f32 * scale) as u32;
    img.resize_exact(w, h, FilterType::Triangle)
}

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

/// Run `work` a few times and return the middle time, which ignores hiccups.
fn median(runs: usize, mut work: impl FnMut()) -> Duration {
    work(); // warm up
    let mut times: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .collect();
    times.sort();
    times[runs / 2]
}
