use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::{Fingerprint, Match, Orientations, find_similar, find_similar_any_orientation};

// ─── The trait your models implement ─────────────────────────────────────────
//
// Rust topic: traits.
// A trait is a PHP interface that can also carry constants and default
// methods. Implementing `Fingerprintable` for `Post` is like
// `class Post implements Fingerprintable`. The difference: you can implement
// it for a type from another crate (your app's `Post`) without touching it.
//
// `const MORPH_TYPE` is an associated constant: every implementing type gives
// its own value, read as `Post::MORPH_TYPE`. Use the table name ("posts") so
// the `image-twins:index` command, which only knows table names, agrees.

/// A model whose images can be fingerprinted.
pub trait Fingerprintable {
    /// What goes in `fingerprintable_type`. Use the model's table name.
    const MORPH_TYPE: &'static str;

    /// What goes in `fingerprintable_id`, usually `self.id`.
    fn fingerprint_key(&self) -> u64;
}

// ─── The model ───────────────────────────────────────────────────────────────
//
// `#[model]` is an attribute macro: at compile time it reads this struct and
// writes the Eloquent-style code for it (`query()`, `find()`, typed columns
// such as `ImageFingerprint::fingerprint`...). Fields are the table's columns.

/// One stored fingerprint, linked to a model by type and id.
#[model(table = "image_fingerprints")]
pub struct ImageFingerprint {
    pub id: u64,
    pub fingerprintable_type: String,
    pub fingerprintable_id: u64,
    /// The 64 fingerprint bits stored as a signed BIGINT, see `Fingerprint::to_i64`.
    pub fingerprint: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ImageFingerprint {
    /// The stored value as a [`Fingerprint`].
    pub fn to_fingerprint(&self) -> Fingerprint {
        Fingerprint::from_i64(self.fingerprint)
    }

    // Rust topic: async functions.
    // `async fn` returns a "future": work that runs when awaited. Database
    // calls wait on the network, so they're async, and the caller writes
    // `.await` the way you'd `await` a promise in JavaScript. While one
    // request waits on the database, the server handles other requests.
    //
    // `M: Fingerprintable` is a trait bound: this accepts any model type that
    // implements the trait. The compiler makes one copy of the function per
    // model type, so there's no runtime cost.

    /// Save (or replace) the fingerprint of a model's image.
    pub async fn store_for<M: Fingerprintable>(
        model: &M,
        fingerprint: Fingerprint,
    ) -> laravel::Result<ImageFingerprint> {
        Self::store(M::MORPH_TYPE, model.fingerprint_key(), fingerprint).await
    }

    /// Save (or replace) a fingerprint by type and id. The index command uses
    /// this because it reads plain table rows, not models.
    pub async fn store(
        morph_type: &str,
        id: u64,
        fingerprint: Fingerprint,
    ) -> laravel::Result<ImageFingerprint> {
        // Same as Eloquent's `updateOrCreate`: the condition finds the row,
        // `create!` lists the values to save.
        ImageFingerprint::update_or_create(
            ImageFingerprint::fingerprintable_type.eq(morph_type)
                & ImageFingerprint::fingerprintable_id.eq(id),
            create!(ImageFingerprint {
                fingerprintable_type: morph_type,
                fingerprintable_id: id,
                fingerprint: fingerprint.to_i64(),
            }),
        )
        .await
    }

    /// Ids of `M` models whose image is at least `threshold` percent similar
    /// to `fingerprint`, most similar first.
    ///
    /// The comparison runs in Rust rather than SQL: counting differing bits
    /// needs `BIT_COUNT` on MySQL, a cast on PostgreSQL and isn't built into
    /// SQLite, and this way the same code works everywhere. Every fingerprint
    /// of that type is loaded (8 bytes each); step 3 replaces this with a
    /// BK-tree for large tables.
    pub async fn similar_to<M: Fingerprintable>(
        fingerprint: Fingerprint,
        threshold: u8,
    ) -> laravel::Result<Vec<Match<u64>>> {
        Self::similar_to_type(M::MORPH_TYPE, fingerprint, threshold).await
    }

    /// Like [`similar_to`](Self::similar_to), but also finds mirrored and
    /// rotated copies. Build the `Orientations` from the image being checked.
    pub async fn similar_to_any_orientation<M: Fingerprintable>(
        orientations: &Orientations,
        threshold: u8,
    ) -> laravel::Result<Vec<Match<u64>>> {
        let candidates = Self::fingerprints_of(M::MORPH_TYPE).await?;
        Ok(find_similar_any_orientation(
            orientations,
            candidates,
            threshold,
        ))
    }

    pub(crate) async fn similar_to_type(
        morph_type: &str,
        fingerprint: Fingerprint,
        threshold: u8,
    ) -> laravel::Result<Vec<Match<u64>>> {
        let candidates = Self::fingerprints_of(morph_type).await?;
        Ok(find_similar(fingerprint, candidates, threshold))
    }

    /// Every stored `(model id, fingerprint)` of one type.
    pub(crate) async fn fingerprints_of(
        morph_type: &str,
    ) -> laravel::Result<Vec<(u64, Fingerprint)>> {
        let rows = ImageFingerprint::query()
            .filter(ImageFingerprint::fingerprintable_type.eq(morph_type))
            .get()
            .await?;

        // Turn each row into the `(key, fingerprint)` pair the search wants.
        Ok(rows
            .iter()
            .map(|row| (row.fingerprintable_id, row.to_fingerprint()))
            .collect())
    }
}
