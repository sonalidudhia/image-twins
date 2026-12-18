use image::{DynamicImage, ImageFormat};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn fixture_path(name: &str) -> String {
    format!("{}/../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> Attachment {
    Attachment::from_path(fixture_path(name))
}

fn edited(name: &str, edit: impl Fn(DynamicImage) -> DynamicImage) -> Attachment {
    let mut bytes = Vec::new();
    edit(image::open(fixture_path(name)).unwrap())
        .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Jpeg)
        .unwrap();
    Attachment::from_data(bytes, "copy.jpg")
}

async fn upload(app: &Application, photo: Attachment) -> TestResponse {
    app.post("/photos").from("/").attach("photo", photo).await
}

/// Upload `first`, then `second`, and return the error shown for the second.
async fn rejection(app: &Application, first: Attachment, second: Attachment) -> String {
    upload(app, first).await.assert_redirect_to("/");
    let response = upload(app, second).await;
    response.assert_redirect_back_with_errors(&["photo"]);
    let mut message = String::new();
    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .satisfies("errors.photo", |m: String| {
            message = m;
            true
        });
    message
}

#[laravel::test]
async fn the_page_lists_uploaded_photos(app: Application) {
    let _disk = storage::fake("public").unwrap();
    upload(&app, fixture("coffee.jpg")).await;
    upload(&app, fixture("chelsea.jpg")).await;

    app.get("/")
        .await
        .assert_inertia()
        .component("Photos/Index")
        .has_count("photos", 2)
        .equals("photos.0.id", 2);
}

#[laravel::test]
async fn a_new_photo_is_stored_and_fingerprinted(app: Application) {
    let _disk = storage::fake("public").unwrap();
    let response = upload(&app, fixture("coffee.jpg")).await;
    response.assert_redirect_to("/");
    app.assert_database_count("photos", 1).await;
    app.assert_database_count("image_fingerprints", 1).await;
    app.get("/")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash("success", "Added as #1.");
}

#[laravel::test]
async fn a_resized_brightened_copy_is_rejected(app: Application) {
    let _disk = storage::fake("public").unwrap();
    let message = rejection(
        &app,
        fixture("coffee.jpg"),
        edited("coffee.jpg", |img| img.thumbnail(200, 200).brighten(20)),
    )
    .await;
    assert!(message.contains("similar to an existing image (#1"), "{message}");
    app.assert_database_count("photos", 1).await;
}

#[laravel::test]
async fn a_mirrored_copy_is_rejected_and_named(app: Application) {
    let _disk = storage::fake("public").unwrap();
    let message = rejection(&app, fixture("coffee.jpg"), edited("coffee.jpg", |img| img.fliph())).await;
    assert!(message.contains("(#1, mirrored)"), "{message}");
}

#[laravel::test]
async fn a_rotated_copy_is_rejected_and_named(app: Application) {
    let _disk = storage::fake("public").unwrap();
    let message = rejection(
        &app,
        fixture("astronaut.jpg"),
        edited("astronaut.jpg", |img| img.rotate90()),
    )
    .await;
    assert!(message.contains("(#1, rotated 90° clockwise)"), "{message}");
}

#[laravel::test]
async fn a_different_photo_is_accepted(app: Application) {
    let _disk = storage::fake("public").unwrap();
    upload(&app, fixture("coffee.jpg")).await.assert_redirect_to("/");
    upload(&app, fixture("chelsea.jpg")).await.assert_redirect_to("/");
    app.assert_database_count("image_fingerprints", 2).await;
}

#[laravel::test]
async fn a_file_that_is_not_an_image_is_rejected(app: Application) {
    let _disk = storage::fake("public").unwrap();
    upload(&app, Attachment::from_data(b"not an image".to_vec(), "notes.jpg"))
        .await
        .assert_redirect_back_with_errors(&["photo"]);
    app.assert_database_count("photos", 0).await;
}

#[laravel::test]
async fn the_index_command_fingerprints_existing_photos(app: Application) {
    laravel::db::table("photos")
        .insert([
            laravel::db::values! { path: "coffee.jpg" },
            laravel::db::values! { path: "rocket.jpg" },
            laravel::db::values! { path: "missing.jpg" },
        ])
        .await
        .unwrap();
    let root = format!("{}/../tests/fixtures", env!("CARGO_MANIFEST_DIR"));

    app.command_args(["image-twins:index", "photos", "path", "--root", &root])
        .await
        .assert_successful()
        .assert_error_output_contains("Indexed 2 images, skipped 1.");
    app.assert_database_count("image_fingerprints", 2).await;
}
