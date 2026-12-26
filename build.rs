//! The icon and the version of registr.exe.
include!("packaging/resource.rs");
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/resource.rs");
    resource("packaging/icons/registr.ico", "Registr, command line");
}
