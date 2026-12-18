use image_twins::Fingerprint;
use image_twins::integration::{ImageFingerprint, NotDuplicate};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;

use crate::models::Photo;

/// What the page gets for each photo. Only these fields reach the browser.
#[derive(Serialize)]
struct PhotoCard {
    id: u64,
    url: String,
}

/// The upload page: a form and every photo uploaded so far, newest first.
pub async fn index() -> laravel::Result<Page> {
    let disk = storage::disk("public")?;
    let mut photos = Vec::new();
    for photo in Photo::query().latest(Photo::id).get().await? {
        photos.push(PhotoCard {
            id: photo.id,
            url: disk.url(&photo.path).await?,
        });
    }
    Ok(inertia::render("Photos/Index", props! { photos }))
}

/// The form. `NotDuplicate` runs before the handler: a re-upload of an
/// existing photo (resized, watermarked, mirrored, rotated...) never gets
/// here, and the page shows "looks 94% similar to an existing image (#12)".
#[laravel::input]
#[validate(anyone)]
pub struct StorePhoto {
    #[validate(required, image, max_kilobytes(10240), NotDuplicate::of::<Photo>())]
    pub photo: UploadedFile,
}

pub async fn store(Valid(input): Valid<StorePhoto>) -> laravel::Result<Redirect> {
    let bytes = input.photo.bytes().await?;
    // The rule already decoded this image, so this can't fail in practice.
    let Ok(fingerprint) = Fingerprint::from_bytes(&bytes) else {
        return Err(laravel::abort(422));
    };

    let path = input.photo.store("photos").disk("public").await?;
    let photo = create!(Photo { path: path }).await?;
    ImageFingerprint::store_for(&photo, fingerprint).await?;

    inertia::flash("success", format!("Added as #{}.", photo.id))?;
    Ok(Redirect::back())
}
