//! The program of the command line, the window and the installer go out together, so they carry one version.

/// The version in the text of a manifest.
fn version(manifest: &str) -> Option<&str> { manifest.lines().find_map(|line| line.strip_prefix("version = ")) }

#[test]
fn window_has_the_version_of_the_core() {
    let window = version(include_str!("../studio/Cargo.toml"));
    assert_eq!(window, version(include_str!("../Cargo.toml")), "raise the version in both manifests");
}
