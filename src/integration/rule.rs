use laravel::validation::{Field, RuleError, ValidationRule};

use super::model::{Fingerprintable, ImageFingerprint};
use crate::{DEFAULT_THRESHOLD, Orientation, Orientations, find_similar_any_orientation};

/// Validation rule: the uploaded image must not look like one already stored
/// for the same model type.
///
/// ```ignore
/// #[validate(required, image, NotDuplicate::of::<Post>())]
/// photo: UploadedFile,
///
/// // Stricter or looser than the default 85%:
/// #[validate(required, image, NotDuplicate::of::<Post>().threshold(90))]
/// ```
///
/// Put `image` before it so non-images are rejected before any database work.
#[derive(Debug, Clone, Copy)]
pub struct NotDuplicate {
    morph_type: &'static str,
    threshold: u8,
}

impl NotDuplicate {
    // Rust topic: `const fn` and turbofish.
    // `of::<Post>()` passes a type, not a value: the `::<>` ("turbofish")
    // tells the compiler which `M` to use, since there is no argument to guess
    // it from. `const fn` means it can run at compile time, which is why it
    // can sit inside an attribute.

    /// Compare against fingerprints stored for model `M`.
    pub const fn of<M: Fingerprintable>() -> Self {
        Self {
            morph_type: M::MORPH_TYPE,
            threshold: DEFAULT_THRESHOLD,
        }
    }

    /// Use a different similarity threshold (percent).
    ///
    /// Rust topic: builder methods taking `self` by value. `mut self` takes
    /// ownership, changes it, and hands it back, so calls can chain.
    pub const fn threshold(mut self, percent: u8) -> Self {
        self.threshold = percent;
        self
    }
}

// The trait declares `fn validate(..) -> impl Future<..> + Send`; writing it as
// `async fn` here is the shorthand. The compiler checks the future is `Send`
// (safe to move between threads), which a multi-threaded server needs.
impl ValidationRule for NotDuplicate {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        // Rust topic: `let ... else` and `Option::and_then`.
        // `field.value` is `Option<&InputValue>` (the field may be missing);
        // `and_then` runs `as_file` only when there is a value, giving
        // `Option<&UploadedFile>`. "If it's a file, call it `file`; otherwise
        // leave early": missing or not a file is for `required`/`image` to say.
        let Some(file) = field.value.and_then(|value| value.as_file()) else {
            return Ok(());
        };

        // `?` on an I/O error stops validation and reaches the error handler
        // (a 500), since it's a server problem, not the user's fault.
        let bytes = file.bytes().await?;

        // Fingerprint the upload in all 8 orientations, so a mirrored or
        // rotated re-upload is caught too (about 10 ms for a 640 px photo).
        let Ok(orientations) = Orientations::from_bytes(&bytes) else {
            return Err(field.reject("The :attribute must be an image."));
        };

        let candidates = ImageFingerprint::fingerprints_of(self.morph_type).await?;
        let matches = find_similar_any_orientation(&orientations, candidates, self.threshold);

        // `first()` returns `Option<&Match>`: the best match, if any.
        if let Some(best) = matches.first() {
            // Rust topic: `if` is an expression, so it can produce a value,
            // like PHP's ternary but with full blocks.
            let how = if best.orientation == Orientation::Original {
                String::new()
            } else {
                format!(", {}", best.orientation.describe())
            };
            return Err(field.reject(format!(
                "The :attribute looks {}% similar to an existing image (#{}{how}).",
                best.similarity, best.key
            )));
        }
        Ok(())
    }
}
