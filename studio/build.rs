//! Windows gives the main thread 1 MB of stack; code of a configuration that calls itself 400 deep needs more, as Linux gives.
//! It also takes the icon and the version of the program from here.
include!("../packaging/resource.rs");
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../packaging/resource.rs");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") == "windows" {
        println!("cargo:rustc-link-arg-bins={}", if var("CARGO_CFG_TARGET_ENV") == "msvc" { "/STACK:16777216" } else { "-Wl,--stack,16777216" });
    }
    resource("../packaging/icons/registr.ico", "Registr");
}
