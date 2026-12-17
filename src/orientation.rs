//! Finding mirrored and rotated copies.
//!
//! A dHash compares each pixel with its right-hand neighbour, so flipping or
//! turning a photo scrambles the bits. The fix: keep storing one fingerprint
//! per image, but when *searching*, fingerprint the uploaded image in all 8
//! ways it can be turned and flipped. If someone mirrored an original before
//! re-uploading, mirroring the upload back gives the original's fingerprint.

use image::DynamicImage;

use crate::Fingerprint;

// Rust topic: enums as a closed list of cases.
// Like a PHP 8.1 backed enum, but a `match` on it must handle every case: add
// a ninth orientation and the compiler points at every match that forgot it.

/// How a copy was turned or flipped compared to the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// Not turned or flipped.
    Original,
    /// Mirrored left to right.
    MirroredHorizontally,
    /// Mirrored top to bottom.
    MirroredVertically,
    /// Turned a quarter turn clockwise.
    Rotated90,
    /// Turned upside down.
    Rotated180,
    /// Turned a quarter turn counter-clockwise.
    Rotated270,
    /// Turned 90° clockwise, then mirrored left to right.
    Rotated90Mirrored,
    /// Turned 270° clockwise, then mirrored left to right.
    Rotated270Mirrored,
}

impl Orientation {
    /// All eight, `Original` first.
    pub const ALL: [Orientation; 8] = [
        Orientation::Original,
        Orientation::MirroredHorizontally,
        Orientation::MirroredVertically,
        Orientation::Rotated90,
        Orientation::Rotated180,
        Orientation::Rotated270,
        Orientation::Rotated90Mirrored,
        Orientation::Rotated270Mirrored,
    ];

    /// Turn/flip an image this way.
    pub fn apply(self, image: &DynamicImage) -> DynamicImage {
        match self {
            Orientation::Original => image.clone(),
            Orientation::MirroredHorizontally => image.fliph(),
            Orientation::MirroredVertically => image.flipv(),
            Orientation::Rotated90 => image.rotate90(),
            Orientation::Rotated180 => image.rotate180(),
            Orientation::Rotated270 => image.rotate270(),
            Orientation::Rotated90Mirrored => image.rotate90().fliph(),
            Orientation::Rotated270Mirrored => image.rotate270().fliph(),
        }
    }

    /// The orientation that undoes this one. Mirrors undo themselves; a
    /// quarter turn clockwise is undone by a quarter turn counter-clockwise.
    pub fn inverse(self) -> Orientation {
        match self {
            Orientation::Rotated90 => Orientation::Rotated270,
            Orientation::Rotated270 => Orientation::Rotated90,
            // `other` catches every remaining case: they're their own inverse.
            other => other,
        }
    }

    /// A short description for messages, such as "mirrored".
    pub fn describe(self) -> &'static str {
        match self {
            Orientation::Original => "original",
            Orientation::MirroredHorizontally => "mirrored",
            Orientation::MirroredVertically => "flipped upside down",
            Orientation::Rotated90 => "rotated 90° clockwise",
            Orientation::Rotated180 => "rotated 180°",
            Orientation::Rotated270 => "rotated 90° counter-clockwise",
            Orientation::Rotated90Mirrored | Orientation::Rotated270Mirrored => {
                "rotated and mirrored"
            }
        }
    }
}

/// The fingerprints of one image in all 8 orientations, for searching.
///
/// Store `Fingerprint::from_image` as usual; build this only for the image
/// you're looking up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Orientations {
    /// `(how the upload was turned before hashing, its fingerprint)`.
    variants: [(Orientation, Fingerprint); 8],
}

impl Orientations {
    /// Fingerprint `image` in every orientation (8 hashes instead of 1).
    pub fn of(image: &DynamicImage) -> Self {
        // Rust topic: `array::map`. Turns `[Orientation; 8]` into
        // `[(Orientation, Fingerprint); 8]` without allocating a Vec.
        let variants =
            Orientation::ALL.map(|turn| (turn, Fingerprint::from_image(&turn.apply(image))));
        Self { variants }
    }

    /// Decode image file bytes (an upload) and fingerprint every orientation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::Error> {
        Ok(Self::of(&image::load_from_memory(bytes)?))
    }

    /// The fingerprint of the image as uploaded.
    pub fn original(&self) -> Fingerprint {
        self.variants[0].1
    }

    /// How similar `stored` is to the best-matching orientation, and how the
    /// upload was turned relative to the stored original.
    pub fn best_similarity(&self, stored: &Fingerprint) -> (u8, Orientation) {
        // Rust topic: `max_by_key` on an iterator, like Laravel's
        // `$collection->sortByDesc(...)->first()` in one pass. Ties keep the
        // last maximum, so iterate in reverse to prefer `Original`.
        let (similarity, turn) = self
            .variants
            .iter()
            .rev()
            .map(|(turn, fingerprint)| (fingerprint.similarity(stored), *turn))
            .max_by_key(|&(similarity, _)| similarity)
            .expect("there are always 8 variants");
        // We turned the *upload* by `turn` to line it up with the original,
        // so the upload itself is the original turned by the inverse.
        (similarity, turn.inverse())
    }

    /// The 8 `(orientation, fingerprint)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Orientation, Fingerprint)> + '_ {
        self.variants.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    /// A test picture of 10x10-pixel blocks with pseudo-random brightness,
    /// so every orientation gives a clearly different fingerprint. (A smooth
    /// gradient doesn't: several orientations hash to nearly the same bits.)
    fn picture() -> DynamicImage {
        let image = RgbImage::from_fn(90, 60, |x, y| {
            let block = (x / 10) * 7 + (y / 10) * 13;
            let brightness = (block * 97 % 251) as u8;
            Rgb([brightness, brightness, brightness])
        });
        DynamicImage::ImageRgb8(image)
    }

    #[test]
    fn inverse_undoes_every_orientation() {
        let image = picture();
        for turn in Orientation::ALL {
            let back = turn.inverse().apply(&turn.apply(&image));
            assert_eq!(back.to_rgb8(), image.to_rgb8(), "{turn:?}");
        }
    }

    #[test]
    fn every_transformed_copy_is_found_and_named() {
        let original = Fingerprint::from_image(&picture());
        for turn in Orientation::ALL {
            let copy = turn.apply(&picture());
            let (similarity, found) = Orientations::of(&copy).best_similarity(&original);
            assert_eq!(similarity, 100, "{turn:?}");
            assert_eq!(found, turn, "{turn:?}");
        }
    }
}
