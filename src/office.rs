//! Documents of an office (Word, Excel, PowerPoint, OpenDocument) become PDF by LibreOffice, if the computer has it. It works without a window and with a profile of its own, so the one a person has open is not touched.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// A long book takes time; whoever takes more has hung.
const WAIT: Duration = Duration::from_secs(120);

/// The end of the name a document of an office should have; `None`: it is something else.
pub(crate) fn kind(bytes: &[u8]) -> Option<&'static str> {
    let has = |word: &[u8]| bytes.windows(word.len()).any(|part| part == word);
    let wide = |word: &str| has(&word.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
    if bytes.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
        return [("WordDocument", "doc"), ("Workbook", "xls"), ("Book", "xls"), ("PowerPoint Document", "ppt"), ("EncryptedPackage", "docx")].into_iter().find(|(word, _)| wide(word)).map(|(_, end)| end)
    }
    if !bytes.starts_with(b"PK\x03\x04") { return None }
    let names: [(&[u8], &str); 6] = [
        (b"opendocument.text", "odt"), (b"opendocument.spreadsheet", "ods"), (b"opendocument.presentation", "odp"),
        (b"word/document", "docx"), (b"xl/workbook", "xlsx"), (b"ppt/presentation", "pptx"),
    ];
    names.into_iter().find(|(word, _)| has(word)).map(|(_, end)| end)
}
/// LibreOffice: named by `REGISTR_LIBREOFFICE`, in PATH or where its installer puts it.
fn program() -> R<PathBuf> {
    if let Some(path) = std::env::var_os("REGISTR_LIBREOFFICE").filter(|path| !path.is_empty()) { return Ok(path.into()) }
    let names: &[&str] = if cfg!(windows) { &["soffice.com", "soffice.exe"] } else { &["soffice", "libreoffice"] };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
    dirs.extend(["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|dir| Path::new(&dir).join("LibreOffice").join("program")));
    dirs.push("/Applications/LibreOffice.app/Contents/MacOS".into());
    dirs.iter().flat_map(|dir| names.iter().map(move |name| dir.join(name))).find(|path| path.is_file())
        .ok_or_else(|| t!("Чтобы открыть документ Word, Excel или OpenDocument, установите LibreOffice или укажите его в REGISTR_LIBREOFFICE").into())
}
/// Whether documents of offices can be read here.
pub(crate) fn here() -> bool { program().is_ok() }
/// A folder that goes away with everything in it.
struct Room(PathBuf);
impl Room {
    fn new() -> R<Self> {
        let mut name = [0u8; 8];
        crate::db::random(&mut name).map_err(|why| why.to_string())?;
        let dir = std::env::temp_dir().join(format!("registr-office-{}", crate::value::hex(&name)));
        std::fs::create_dir(&dir).map_err(|why| format!("{}: {why}", dir.display()))?;
        Ok(Self(dir))
    }
}
impl Drop for Room { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// LibreOffice is several programs one inside the other; all of them end.
fn stop(child: &mut Child) {
    #[cfg(unix)]
    // SAFETY: the group was made for this child alone, and the child has not been waited for yet
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL); }
    let _ = child.kill();
    let _ = child.wait();
}
/// The document as PDF. `end`: what `kind` has said.
pub(crate) fn pdf(bytes: &[u8], end: &str) -> R<Vec<u8>> {
    let program = program()?;
    crate::allow::program(&[program.to_string_lossy().into_owned()])?;
    let room = Room::new()?;
    let from = room.0.join(format!("document.{end}"));
    std::fs::write(&from, bytes).map_err(|why| format!("{}: {why}", from.display()))?;

    let profile = room.0.join("profile").to_string_lossy().replace('\\', "/");
    let mut command = Command::new(&program);
    command.arg(format!("-env:UserInstallation=file:///{}", profile.trim_start_matches('/')))
        .args(["--headless", "--norestore", "--nolockcheck", "--convert-to", "pdf", "--outdir"]).arg(&room.0).arg(&from)
        .current_dir(&room.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut child = command.spawn().map_err(|why| t!("Не удалось запустить LibreOffice: {why}", why))?;
    let start = Instant::now();
    while child.try_wait().map_err(|why| why.to_string())?.is_none() {
        if start.elapsed() > WAIT { stop(&mut child); return Err(t!("LibreOffice не ответил за {seconds} с", seconds = WAIT.as_secs())) }
        std::thread::sleep(Duration::from_millis(20));
    }
    // it says that all is well even when it could not read the document
    std::fs::read(from.with_extension("pdf")).map_err(|_| t!("LibreOffice не смог открыть документ: он повреждён или защищён паролем").into())
}
