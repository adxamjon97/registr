use super::*;

/// A manifest as `aapt` writes it: the head, the table of texts, and something after it.
fn manifest(texts: &[&str]) -> Vec<u8> {
    let (mut offsets, mut body) = (vec![], vec![]);
    for text in texts {
        offsets.extend(word(body.len()));
        body.extend((text.encode_utf16().count() as u16).to_le_bytes());
        body.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    body.resize(body.len().next_multiple_of(4), 0);
    let size = 28 + offsets.len() + body.len();
    let after = [0x80, 1, 8, 0, 8, 0, 0, 0];
    let mut all = [&[3, 0, 8, 0][..], &word(8 + size + after.len()), &[1, 0, 28, 0]].concat();
    for number in [size, texts.len(), 0, 0, 28 + offsets.len(), 0] { all.extend(word(number)) }
    [all, offsets, body, after.to_vec()].concat()
}
fn common() -> Vec<u8> {
    write(&[
        Part { name: MANIFEST.into(), bytes: manifest(&["label", COMMON_NAME, COMMON_PACKAGE, "uz.ochiqregistr.app.BasesActivity"]), is_plain: false },
        Part { name: "res/mipmap-xxhdpi-v4/icon.png".into(), bytes: b"\x89PNG\r\n\x1a\nold".to_vec(), is_plain: true },
        Part { name: "META-INF/OLD.SF".into(), bytes: b"an old signature".to_vec(), is_plain: false },
    ])
}
fn app() -> App { App { name: "Склад Ş".into(), package: "ru.example.sklad".into(), picture: b"\x89PNG\r\n\x1a\nnew".to_vec(), server: "https://app.example.ru".into() } }
fn part<'parts>(parts: &'parts [Part], name: &str) -> &'parts [u8] { &parts.iter().find(|part| part.name == name).unwrap().bytes }

#[test]
fn an_own_program_has_its_name_picture_and_address() {
    let made = app().make(&common(), &Owner::new("Example").unwrap()).unwrap();
    let parts = read(&made).unwrap();
    assert_eq!(part(&parts, MANIFEST), manifest(&["label", "Склад Ş", "ru.example.sklad", "uz.ochiqregistr.app.BasesActivity"]), "the rest of the manifest stays");
    assert_eq!(part(&parts, "res/mipmap-xxhdpi-v4/icon.png"), app().picture, "the picture");
    assert_eq!(part(&parts, SERVER), b"https://app.example.ru", "the address");
    assert!(!parts.iter().any(|part| part.name.starts_with("META-INF/")), "the signature of the common program is gone");
}
#[test]
fn the_block_of_the_signature_stands_before_the_list() {
    let made = app().make(&common(), &Owner::new("Example").unwrap()).unwrap();
    let (_, _, list) = ending(&made).unwrap();
    assert_eq!(&made[list - MAGIC.len()..list], MAGIC, "the end of the block");
    let size = long(&made, list - MAGIC.len() - 8).unwrap();
    assert_eq!(long(&made, list - size - 8).unwrap(), size, "the size stands on both sides");
}
#[test]
fn plain_parts_begin_at_a_multiple_of_four() {
    let archive = write(&["a", "ab", "abc", "abcd"].map(|name| Part { name: name.into(), bytes: b"body".to_vec(), is_plain: true }));
    let places: Vec<usize> = archive.windows(4).enumerate().filter(|(_, piece)| *piece == b"body").map(|(at, _)| at).collect();
    assert_eq!(places.len(), 4, "all are there");
    assert!(places.iter().all(|at| at % 4 == 0), "{places:?}");
}
#[test]
fn the_key_is_made_once_and_kept() {
    let folder = std::env::temp_dir().join(format!("registr-apk-{}", std::process::id()));
    let file = folder.join("keys/ru.example.sklad.pem");
    let first = Owner::of_file(&file, "Example").unwrap();
    let second = Owner::of_file(&file, "Another").unwrap();
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions()) & 0o777, 0o600, "only for its person");
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((first.key, first.certificate), (second.key, second.certificate), "an update is taken only with the same certificate");
}
#[test]
fn what_is_wrong_is_said_before_the_work() {
    assert_eq!(app().check(), Ok(()), "a right one");
    for package in ["sklad", "ru.1c", "ru..sklad", "ru.example.склад", COMMON_PACKAGE] { assert!(App { package: package.into(), ..app() }.check().is_err(), "{package}") }
    for server in ["", "app.example.ru", "https://", "https://a@b.ru", "https://app.example.ru/way", "ftp://app.example.ru"] { assert!(App { server: server.into(), ..app() }.check().is_err(), "{server}") }
    assert!(App { name: " ".into(), ..app() }.check().is_err(), "a name");
    assert!(App { picture: b"GIF89a".to_vec(), ..app() }.check().is_err(), "a picture");
}
#[test]
fn a_damaged_file_is_an_error() {
    let common = common();
    let owner = Owner::new("Example").unwrap();
    for size in 0..common.len() { assert!(app().make(&common[..size], &owner).is_err(), "cut at {size}") }
}
/// `REGISTR_ANDROID=<the common program> REGISTR_ANDROID_TO=<file> cargo test --release apk -- --ignored`, then `apksigner verify`.
#[test]
#[ignore = "needs the program made by android/build.sh"]
fn a_real_program_is_made() {
    let common = std::fs::read(std::env::var("REGISTR_ANDROID").unwrap()).unwrap();
    let picture = read(&common).unwrap().into_iter().find(|part| part.name.ends_with("icon.png")).unwrap().bytes;
    std::fs::write(std::env::var("REGISTR_ANDROID_TO").unwrap(), App { picture, ..app() }.make(&common, &Owner::new("Example").unwrap()).unwrap()).unwrap();
}
