# Comparison with PHP's jenssegers/imagehash

Both libraries use the same algorithm here: a 64-bit dHash from a 9x8 grid. So
this compares two implementations, not two kinds of hash. The Rust side writes
the test images and 100,000 random fingerprints; PHP then reads the same files.

## Run it

```bash
cargo run --release --example php_comparison
cd benchmark/php && composer install && cd ../..
php -n -d opcache.enable_cli=1 -d opcache.jit=tracing -d opcache.jit_buffer_size=64M benchmark/php/bench.php
```

`php -n` skips `php.ini`, so Xdebug stays off and the JIT can turn on. This
matters: with Xdebug loaded, the PHP search measured 90 ms instead of 33 ms.
`-n` only works if gd, imagick and gmp are built into your PHP, as in Laravel
Herd. Otherwise, disable Xdebug some other way. The first line of the output
says whether the JIT and gmp are on.

## Results

Apple M1, PHP 8.4.25 (JIT and gmp on), jenssegers/imagehash 0.11.0 with
intervention/image 3.11.10, measured 2026-12-23. Median times.

| Speed | image-twins | PHP, GD | PHP, Imagick |
|---|---|---|---|
| Fingerprint a 600x400 JPEG | 2.3 ms | 3.2 ms | 3.8 ms |
| Fingerprint a 4000x3000 JPEG | 100 ms | 132 ms | 189 ms |
| Search 100,000 fingerprints in memory | 0.08 ms | 33 ms | (same) |

| Lowest similarity over 8 photos | image-twins | PHP (GD and Imagick) |
|---|---|---|
| Resized to 25% | 100% | 94% |
| JPEG quality 40 | 91% | 98% |
| Brightness +25 | 100% | 98% |
| Watermark box | 92% | 94% |
| Resized + watermarked + JPEG | 89% | 92% |
| Most similar *different* photos (lower is better) | 66% | 63% |

## Reading the results

- **Fingerprinting** is 1.3-1.9x faster. Much of the time goes into decoding
  the JPEG and shrinking it, which PHP also does in compiled C code.
- **Searching** is about 400x faster. Rust compares two integers; the PHP
  library compares two strings of 64 zeros and ones through gmp. A PHP app can
  avoid this loop by storing the hash as an integer and letting the database
  count the bits (for example MySQL's `BIT_COUNT`), which isn't measured here.
- **Accuracy** is close. PHP scores higher on JPEG, watermark and combined
  edits, image-twins on resizing and brightness. At the 85% threshold both
  get every pair right. Eight photos are too few to rank them.
- The 4000x3000 photo is an enlarged copy of `coffee.jpg`, so it holds less
  detail than a real 12-megapixel photo.
