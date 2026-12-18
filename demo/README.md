# image-twins demo

A small Laravel Rust app: upload a photo, then try uploading it again
resized, recompressed, watermarked, mirrored or rotated. The copy is rejected
with "The photo looks 100% similar to an existing image (#1, mirrored)." and
shown next to the photo it matched.

It uses the crate in the parent folder (`image-twins = { path = ".." }`).

## Run it

Needs Rust 1.99+, Node.js and the [Laravel CLI](https://laravel.com/rust/docs).

```bash
cd demo
cp .env.example .env
laravel key:generate
npm install
laravel migrate
laravel dev
```

Then open http://127.0.0.1:8000. It uses SQLite (`storage/app/database.sqlite`).

## Where image-twins is used

- `src/app.rs`: registers `ImageTwinsServiceProvider` (migration + command).
- `src/models/photo.rs`: `impl Fingerprintable for Photo`.
- `src/http/handlers/photos.rs`: `NotDuplicate::of::<Photo>()` on the upload,
  `ImageFingerprint::store_for` after saving.
- `resources/js/pages/Photos/Index.tsx`: the page.
- `tests/photos.rs`: upload, duplicate, mirrored, rotated, not-an-image and
  `image-twins:index` tests.

## Tests

```bash
cargo test
```
