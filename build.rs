// Cargo runs build.rs before compiling the crate. `migrations!` embeds the
// migration files at compile time, so tell Cargo to rebuild when they change.
fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
}
