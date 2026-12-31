//! The image of the server is built from what `.dockerignore` lets through: every file the program carries inside has to be there.
use std::path::{Path, PathBuf};

fn sources(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()).flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).filter(|path| path.extension().is_some_and(|end| end == "rs")).collect()
}

#[test]
fn files_carried_inside_get_into_the_image() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rules = std::fs::read_to_string(root.join(".dockerignore")).unwrap();
    let open: Vec<&str> = rules.lines().filter_map(|line| line.strip_prefix('!')).collect();
    let mut seen = 0;
    for file in sources(&root.join("src")) {
        let text = std::fs::read_to_string(&file).unwrap();
        for part in text.split("include_str!(\"").skip(1).chain(text.split("include_bytes!(\"").skip(1)) {
            let Some(outside) = part.split('"').next().and_then(|path| path.rsplit_once("../")).map(|path| path.1) else { continue };
            // a file of a folder beside src/, whatever the depth of the module that asks for it
            if !root.join(outside).is_file() { continue }
            seen += 1;
            assert!(open.iter().any(|rule| outside == *rule || outside.starts_with(&format!("{rule}/"))), "{}: {outside} не попадёт в образ, добавьте в .dockerignore", file.display());
        }
    }
    assert!(seen > 10, "{seen}");
}
