<?php

// The PHP side of the comparison. Run the Rust side first: it writes the files.
// See ../README.md.

require __DIR__.'/vendor/autoload.php';

use Intervention\Image\Drivers\Gd\Driver as GdDriver;
use Intervention\Image\Drivers\Imagick\Driver as ImagickDriver;
use Intervention\Image\ImageManager;
use Jenssegers\ImageHash\Hash;
use Jenssegers\ImageHash\ImageHash;
use Jenssegers\ImageHash\Implementations\DifferenceHash;

ini_set('memory_limit', '1G');

const PHOTOS = ['astronaut', 'brick', 'chelsea', 'clock', 'coffee', 'coins', 'hubble_deep_field', 'rocket'];
const EDITS = ['resize' => 'png', 'jpeg40' => 'jpg', 'brighten' => 'png', 'watermark' => 'png', 'combined' => 'jpg'];

$dir = __DIR__.'/../../target/php-comparison';
is_file("$dir/fingerprints.txt") || exit("Run first: cargo run --release --example php_comparison\n");

/** Median time in milliseconds. */
function median(int $runs, callable $work): float
{
    $work(); // warm up
    $times = [];
    for ($i = 0; $i < $runs; $i++) {
        $start = hrtime(true);
        $work();
        $times[] = hrtime(true) - $start;
    }
    sort($times);

    return $times[intdiv($runs, 2)] / 1e6;
}

/** Same formula as image-twins: percent of the 64 bits that match, rounded. */
function similarity(Hash $a, Hash $b): int
{
    return (int) round((64 - $a->distance($b)) * 100 / 64);
}

$jit = function_exists('opcache_get_status') ? (opcache_get_status(false)['jit']['on'] ?? false) : false;
printf("PHP %s, JIT %s, gmp %s\n", PHP_VERSION, $jit ? 'on' : 'off', extension_loaded('gmp') ? 'on' : 'off');

$drivers = [];
extension_loaded('gd') && $drivers['GD'] = new GdDriver();
extension_loaded('imagick') && $drivers['Imagick'] = new ImagickDriver();

foreach ($drivers as $name => $driver) {
    $hasher = new ImageHash(new DifferenceHash(), new ImageManager($driver));

    echo "\n$name: fingerprint one image, from file bytes (median)\n";
    foreach (['original-coffee.jpg' => 200, 'large.jpg' => 15] as $file => $runs) {
        $bytes = file_get_contents("$dir/$file");
        printf("  %-20s %9.2f ms\n", $file, median($runs, fn () => $hasher->hash($bytes)));
    }

    echo "$name: lowest similarity after an edit\n";
    $originals = [];
    foreach (PHOTOS as $photo) {
        $originals[$photo] = $hasher->hash("$dir/original-$photo.jpg");
    }
    foreach (EDITS as $edit => $extension) {
        $scores = [];
        foreach (PHOTOS as $photo) {
            $scores[$photo] = similarity($originals[$photo], $hasher->hash("$dir/$edit-$photo.$extension"));
        }
        asort($scores);
        printf("  %-20s %3d%%  %s\n", $edit, reset($scores), key($scores));
    }
    $highest = 0;
    foreach (PHOTOS as $i => $a) {
        foreach (array_slice(PHOTOS, $i + 1) as $b) {
            $highest = max($highest, similarity($originals[$a], $originals[$b]));
        }
    }
    printf("  %-20s %3d%%  (highest)\n", 'different photos', $highest);
}

// Stored fingerprints, already loaded into memory, like on the Rust side.
$stored = array_map(
    fn (string $hex) => Hash::fromBits(implode('', array_map(
        fn (string $digit) => str_pad(decbin(hexdec($digit)), 4, '0', STR_PAD_LEFT),
        str_split($hex),
    ))),
    file("$dir/fingerprints.txt", FILE_IGNORE_NEW_LINES),
);
$bits = $stored[500]->toBits();
$bits[61] = $bits[61] === '1' ? '0' : '1';
$bits[63] = $bits[63] === '1' ? '0' : '1';
$query = Hash::fromBits($bits);

$search = function () use ($stored, $query): array {
    $matches = [];
    foreach ($stored as $id => $hash) {
        if ($query->distance($hash) <= 9) { // 85% of 64 bits
            $matches[] = $id;
        }
    }

    return $matches;
};
printf("\nSearch %d stored fingerprints (median)\n", count($stored));
printf("  %d match(es)           %9.3f ms\n", count($search()), median(15, $search));
