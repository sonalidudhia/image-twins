use laravel::db::Transaction;

/// One row per fingerprinted image. `morphs` adds `fingerprintable_type` and
/// `fingerprintable_id`, like `$table->morphs()` in PHP Laravel, so any model
/// (posts, products, users...) can have fingerprints without changing its table.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("image_fingerprints", |table| {
            table.id();
            table.morphs("fingerprintable");
            table.big_integer("fingerprint").index();
            table.timestamps();
            table.unique(["fingerprintable_type", "fingerprintable_id"]);
        })
        .await
}
