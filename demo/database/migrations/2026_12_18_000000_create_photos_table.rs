use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("photos", |table| {
            table.id();
            // Path on the `public` disk, e.g. `photos/8f3a...jpg`.
            table.string("path");
            table.timestamps();
        })
        .await
}
