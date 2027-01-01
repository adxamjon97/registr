//! The studio starts a program on a base that is not there yet, with an extension. Alone in its file: it sets a variable of the whole process.
use registr::debug::{Stops, Studio, VAR};
use registr::ext_own::{asked, create, settle};
use registr::{interp::Interp, users::Login};
use std::path::Path;

#[test]
fn a_new_base_with_an_extension_reaches_the_studio() {
    let folder = std::env::temp_dir().join(format!("registr-first-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let (extension, base) = (folder.join("Soliq"), folder.join("new.db").to_string_lossy().into_owned());
    create(&extension, &root, "Soliq").unwrap();

    let studio = Studio::listen(Stops::default(), || {}).unwrap();
    std::env::set_var(VAR, studio.address());
    settle(&root, &base, Login::Env, &asked([(extension, true)])).unwrap();
    // the studio listens for one program: what puts the extension in must not take its place
    let opened = Interp::open(&root, &base);
    std::env::remove_var(VAR);
    let extensions = opened.map(|interp| interp.extensions().unwrap().len());
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(extensions, Ok(1), "the program has not reached the studio");
}
