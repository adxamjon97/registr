// Included by build.rs of the core and of the studio: the icon and the version that Windows shows for an .exe.
// The compiled resource (.res) is written here, so no crate and no rc.exe is needed. link.exe takes it as it is, for the GNU linker windres turns it into an object.

/// `icon`: the .ico file; `about`: what the program is, seen in its properties and in the task manager.
fn resource(icon: &str, about: &str) {
    println!("cargo:rerun-if-changed={icon}");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" { return }
    let ico = std::fs::read(icon).unwrap_or_else(|e| panic!("{icon}: {e}"));
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]) as usize;
    let mut res = vec![];
    add(&mut res, 0, 0, 0, &[]);
    // the group is the head of the .ico where the place of a picture is replaced by its number
    let mut group = ico[..6].to_vec();
    for i in 0..word(4) {
        let e = 6 + 16 * i as usize;
        add(&mut res, 3, i + 1, 0x1010, &ico[long(e + 12)..long(e + 12) + long(e + 8)]);
        group.extend(&ico[e..e + 12]);
        group.extend((i + 1).to_le_bytes());
    }
    add(&mut res, 14, 1, 0x1030, &group);

    let v = var("CARGO_PKG_VERSION");
    let n: Vec<u16> = v.split(['.', '-', '+']).map(|x| x.parse().unwrap_or(0)).chain([0; 4]).collect();
    let mut fixed = vec![];
    for x in [0xfeef_04bdu32, 0x10000, (n[0] as u32) << 16 | n[1] as u32, (n[2] as u32) << 16, (n[0] as u32) << 16 | n[1] as u32, (n[2] as u32) << 16, 0x3f, 0, 0x40004, 1, 0, 0, 0] { fixed.extend(x.to_le_bytes()) }
    let file = format!("{}.exe", var("CARGO_PKG_NAME"));
    let texts = [("CompanyName", "Registr contributors"), ("FileDescription", about), ("FileVersion", &v), ("InternalName", &file), ("LegalCopyright", "MIT OR Apache-2.0"), ("OriginalFilename", &file), ("ProductName", "Registr"), ("ProductVersion", &v)];
    let texts: Vec<Vec<u8>> = texts.iter().map(|(k, t)| { let t = wide(t); node(k, t.len() / 2, 1, &t, &[]) }).collect();
    // 0000 and 04b0: any language, Unicode
    let strings = node("StringFileInfo", 0, 1, &[], &[node("000004b0", 0, 1, &[], &texts)]);
    let vars = node("VarFileInfo", 0, 1, &[], &[node("Translation", 4, 0, &[0, 0, 0xb0, 4], &[])]);
    add(&mut res, 16, 1, 0x30, &node("VS_VERSION_INFO", fixed.len(), 0, &fixed, &[strings, vars]));

    let out = std::path::PathBuf::from(var("OUT_DIR")).join("registr.res");
    std::fs::write(&out, res).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    if var("CARGO_CFG_TARGET_ENV") == "msvc" { println!("cargo:rustc-link-arg-bins={}", out.display()); return }
    let o = out.with_extension("o");
    let made = [format!("{}-w64-mingw32-windres", var("CARGO_CFG_TARGET_ARCH")), "windres".into()].iter().any(|w| std::process::Command::new(w).args(["-J", "res", "-O", "coff", "-i"]).arg(&out).arg("-o").arg(&o).status().is_ok_and(|s| s.success()));
    if made { println!("cargo:rustc-link-arg-bins={}", o.display()) } else { println!("cargo:warning=no windres: the program stays without an icon and a version") }
}
/// One resource of the file: its kind and number, then the data up to a multiple of four.
fn add(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    for x in [data.len() as u32, 32, 0xffff | (kind as u32) << 16, 0xffff | (name as u32) << 16, 0, flags as u32, 0, 0] { res.extend(x.to_le_bytes()) }
    res.extend(data);
    pad(res);
}
fn pad(v: &mut Vec<u8>) { while v.len() % 4 != 0 { v.push(0) } }
fn wide(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
/// A node of the version: its length, the length of the value, is it text, the key, the value, the children.
fn node(key: &str, len: usize, text: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend((len as u16).to_le_bytes());
    v.extend(text.to_le_bytes());
    v.extend(wide(key));
    pad(&mut v);
    v.extend(value);
    for c in children { pad(&mut v); v.extend(c) }
    let n = v.len() as u16;
    v[..2].copy_from_slice(&n.to_le_bytes());
    v
}
