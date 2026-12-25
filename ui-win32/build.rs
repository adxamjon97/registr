//! Asks Windows for the current look of controls and for sharp text on every screen.
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("Registr")).expect("manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
