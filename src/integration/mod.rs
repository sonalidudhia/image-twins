//! Laravel Rust integration (step 2). Only compiled with the `laravel` feature.
//!
//! In your app:
//!
//! ```toml
//! image-twins = { version = "0.1", features = ["laravel"] }
//! ```
//!
//! ```ignore
//! // src/app.rs: register the provider (migration + command).
//! Application::configure().with_providers(|providers| {
//!     providers.add(image_twins::integration::ImageTwinsServiceProvider);
//! })
//!
//! // src/models/post.rs: say which table and id a model's images belong to.
//! impl Fingerprintable for Post {
//!     const MORPH_TYPE: &'static str = "posts";
//!     fn fingerprint_key(&self) -> u64 { self.id }
//! }
//!
//! // An upload form: reject photos that are already on the site.
//! #[validate(required, image, NotDuplicate::of::<Post>())]
//! photo: UploadedFile,
//!
//! // After saving the post, remember its fingerprint.
//! ImageFingerprint::store_for(&post, Fingerprint::from_bytes(&bytes)?).await?;
//!
//! // Find look-alikes.
//! let matches = ImageFingerprint::similar_to::<Post>(fingerprint, 85).await?;
//! ```

// Rust topic: modules.
// Each `mod x;` line pulls in the file `x.rs` next to this one, like a PHP
// namespace that maps to a folder. They're private by default; `pub use`
// re-exports the important names so users write
// `image_twins::integration::NotDuplicate` instead of the longer path.
mod command;
mod model;
mod provider;
mod rule;

pub use model::{Fingerprintable, ImageFingerprint};
pub use provider::ImageTwinsServiceProvider;
pub use rule::NotDuplicate;
