//! What 1C:Enterprise 8.5.4 asks of the examples when it loads them from files, found by a load in it.
use std::path::{Path, PathBuf};

fn files(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).unwrap().flatten().flat_map(|entry| if entry.path().is_dir() { files(&entry.path()) } else { vec![entry.path()] }).filter(|file| file.extension().is_some_and(|end| end == "xml")).collect()
}

/// Examples of this copy of the source: not every copy has all.
fn shown() -> impl Iterator<Item = &'static str> { ["savdo", "biznes", "markaz"].into_iter().filter(|example| Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join(example).is_dir()) }

#[test]
fn objects_name_their_types_and_parts() {
    const TYPED: [&str; 10] = ["Catalog", "Document", "Enum", "Report", "Constant", "AccumulationRegister", "InformationRegister", "ChartOfAccounts", "ChartOfCharacteristicTypes", "AccountingRegister"];
    const PARTED: [&str; 7] = ["Catalog", "Document", "Enum", "Report", "AccumulationRegister", "InformationRegister", "Subsystem"];
    for example in shown() {
        let mut seen = 0;
        for file in files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join(example)) {
            let text = std::fs::read_to_string(&file).unwrap();
            let Some((_, body)) = text.split_once("<MetaDataObject").and_then(|parts| parts.1.split_once(">")) else { continue };
            let tag = body.trim_start().trim_start_matches('<').split([' ', '>']).next().unwrap();
            let opened = |tag: &str| text.matches(&format!("<{tag} uuid=")).count();
            let rows = opened("TabularSection");
            let wanted = usize::from(TYPED.contains(&tag)) + rows;
            if tag != "Configuration" { assert_eq!(text.matches("<InternalInfo>").count(), wanted, "InternalInfo: {}", file.display()) }
            if PARTED.contains(&tag) { assert!(text.contains("\n\t\t<ChildObjects"), "ChildObjects: {}", file.display()) }
            seen += wanted;
        }
        assert!(seen > 15, "{example}: {seen}");
    }
}

#[test]
fn a_role_that_starts_the_client_opens_its_window() {
    for role in ["savdo/Roles/Администратор", "savdo/Roles/Продавец", "biznes/Roles/Администратор", "biznes/Roles/Продавец", "markaz/Roles/Администратор", "markaz/Roles/Поддержка"].into_iter().filter(|role| shown().any(|example| role.starts_with(example))) {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join(role).join("Ext/Rights.xml")).unwrap();
        assert!(text.contains("<name>MainWindowModeNormal</name><value>true</value>"), "{role}");
    }
}
