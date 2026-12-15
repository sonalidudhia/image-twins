use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

// `migrations!` is a macro that runs at compile time: it finds the files in
// database/migrations (relative to this crate's Cargo.toml) and generates a
// function `migrations()` that returns them, baked into the binary. There are
// no PHP-style files to publish: the migration ships inside the package.
laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the `image_fingerprints` migration and the `image-twins:index`
/// command. Add it in `src/app.rs` with `.with_providers(...)`.
///
/// Rust topic: unit structs. `struct X;` has no fields; it exists only to
/// carry trait implementations, like an empty PHP class with methods.
pub struct ImageTwinsServiceProvider;

// Same idea as a Laravel PHP ServiceProvider. `config`, `register` and `boot`
// all have default (empty) bodies in the trait, so we only write `register`.
impl ServiceProvider for ImageTwinsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());

        // Finds everything in this crate marked with `#[command]` (and other
        // discoverable attributes). `CARGO_CRATE_NAME` is "image_twins",
        // filled in by Cargo at compile time.
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
