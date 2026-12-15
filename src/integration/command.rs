use std::path::PathBuf;

use laravel::console::{Console, command};
use laravel::db;

use super::model::ImageFingerprint;
use crate::Fingerprint;

/// Fingerprint images that were uploaded before image-twins was installed.
///
/// Reads `<column>` from every row of `<table>`, opens that file under
/// `--root`, and stores its fingerprint with the table name as the type.
///
/// Example: laravel image-twins:index posts image_path --root storage/app/public
//
// Rust topic: attribute macros on functions. `#[command]` turns this function
// into an artisan-style command. The arguments become CLI arguments (parsed
// by the `clap` crate), and the `///` doc comment above becomes `--help`.
// `console` is injected by the framework, like a type-hinted parameter in a
// Laravel `handle()` method.
#[command("image-twins:index")]
pub async fn index(
    table: String,
    column: String,
    #[arg(long, default_value = "storage/app/public")] root: PathBuf,
    console: &mut Console,
) -> laravel::Result<u8> {
    // Table and column names can't be bound like values, so they end up in
    // the SQL text. Only allow plain identifiers to rule out SQL injection.
    for name in [&table, &column] {
        if !is_identifier(name) {
            console.error(format!("`{name}` is not a valid table or column name."));
            return Ok(1);
        }
    }

    // A tuple type `(i64, Option<String>)` reads two columns per row.
    // `Option<String>` because the image column may be NULL.
    let rows = db::table(table.as_str())
        .select([String::from("id"), column.clone()])
        .order_by(db::col("id"))
        .get::<(i64, Option<String>)>()
        .await?;

    let (mut indexed, mut skipped) = (0_u32, 0_u32);

    for (id, path) in rows {
        let Some(path) = path else {
            skipped += 1;
            continue;
        };

        // `match` is PHP's `match` with superpowers: every case must be
        // handled, and it can pull values out (`Ok(fp)` / `Err(error)`).
        match Fingerprint::from_path(root.join(&path)) {
            Ok(fingerprint) => {
                let id = u64::try_from(id).unwrap_or_default();
                ImageFingerprint::store(&table, id, fingerprint).await?;
                indexed += 1;
            }
            Err(error) => {
                console.warn(format!("#{id} {path}: {error}"));
                skipped += 1;
            }
        }
    }

    console.success(format!("Indexed {indexed} images, skipped {skipped}."));
    Ok(0)
}

/// Letters, digits and underscores, not starting with a digit.
fn is_identifier(name: &str) -> bool {
    // Rust topic: iterators. `chars()` walks the string; `all` is like
    // PHP's `array_all` and stops at the first `false`.
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::is_identifier;

    #[test]
    fn identifiers() {
        assert!(is_identifier("posts"));
        assert!(is_identifier("image_path"));
        assert!(!is_identifier(""));
        assert!(!is_identifier("1posts"));
        assert!(!is_identifier("posts; drop table users"));
        assert!(!is_identifier("posts.id"));
    }
}
