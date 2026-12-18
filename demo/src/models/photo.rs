use image_twins::integration::Fingerprintable;
use laravel::model::model;
use laravel::time::Timestamp;

/// An uploaded photo. Its fingerprint lives in `image_fingerprints`.
#[model]
pub struct Photo {
    pub id: u64,
    pub path: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

// Three lines connect the model to image-twins: which `fingerprintable_type`
// to store (the table name) and which id.
impl Fingerprintable for Photo {
    const MORPH_TYPE: &'static str = "photos";

    fn fingerprint_key(&self) -> u64 {
        self.id
    }
}
