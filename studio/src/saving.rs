//! Where files of a person are put when nobody has said it yet.
use crate::remote::{self, files};
use std::path::{Path, PathBuf};

/// The dialog of a new file. Windows would begin in the folder of the program.
pub fn dialog() -> Dialog {
    let dialog = opening();
    match documents().filter(|_| cfg!(windows)) { Some(folder) => dialog.set_directory(folder), None => dialog }
}
/// The dialog of a file that is there.
pub fn opening() -> Dialog { Dialog { system: rfd::FileDialog::new(), name: String::new(), kinds: vec![] } }
/// How a person is told about a file: for one at a browser it lies among his downloads, not in a folder of the server.
pub fn shown(path: &Path) -> String { if remote::here() { path.file_name().unwrap_or_default().to_string_lossy().into_owned() } else { path.display().to_string() } }

/// A dialog of the system, or of the browser when the window is seen in one.
pub struct Dialog { system: rfd::FileDialog, name: String, kinds: Vec<String> }
impl Dialog {
    pub fn set_title(self, title: impl Into<String>) -> Dialog { Dialog { system: self.system.set_title(title), ..self } }
    pub fn set_directory(self, folder: impl AsRef<Path>) -> Dialog { Dialog { system: self.system.set_directory(folder), ..self } }
    pub fn set_file_name(self, name: impl Into<String>) -> Dialog { let name = name.into(); Dialog { system: self.system.set_file_name(&name), name, ..self } }
    pub fn add_filter(mut self, title: impl Into<String>, kinds: &[impl ToString]) -> Dialog {
        self.kinds.extend(kinds.iter().map(ToString::to_string));
        Dialog { system: self.system.add_filter(title, kinds), ..self }
    }
    pub fn save_file(self) -> Option<PathBuf> { if remote::here() { files::save_as(&self.name) } else { self.system.save_file() } }
    pub fn pick_file(self) -> Option<PathBuf> { if remote::here() { files::pick(false, &self.kinds)?.into_iter().next() } else { self.system.pick_file() } }
    pub fn pick_files(self) -> Option<Vec<PathBuf>> { if remote::here() { files::pick(true, &self.kinds) } else { self.system.pick_files() } }
    /// Folders of a person cannot be reached from a server.
    pub fn pick_folder(self) -> Option<PathBuf> { if remote::here() { None } else { self.system.pick_folder() } }
}

/// Whether this folder belongs to installed programs: data of a person do not live there.
fn of_programs(folder: &Path) -> bool {
    let own = std::env::current_exe().ok().and_then(|program| Some(program.parent()?.to_path_buf()));
    let system = if cfg!(windows) { vec![] } else { vec![PathBuf::from("/usr"), "/opt".into(), "/Applications".into()] };
    own.into_iter().chain(system).any(|programs| folder.starts_with(programs))
}

/// The folder for data of the configuration in `folder`: the same one, or the documents of the person when programs live there.
pub fn beside(folder: &Path) -> PathBuf { if of_programs(folder) { documents().unwrap_or_else(|| folder.into()) } else { folder.into() } }

/// The documents of the person; the system knows them also when they were moved, to OneDrive for example.
#[cfg(windows)]
fn documents() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    const PERSONAL: i32 = 5;
    const LONGEST: usize = 260;
    #[link(name = "shell32")]
    unsafe extern "system" { fn SHGetFolderPathW(window: *mut core::ffi::c_void, folder: i32, token: *mut core::ffi::c_void, flags: u32, path: *mut u16) -> i32; }
    let mut path = [0_u16; LONGEST];
    // SAFETY: the path has the length the function asks for, the rest may be empty
    let answer = unsafe { SHGetFolderPathW(std::ptr::null_mut(), PERSONAL, std::ptr::null_mut(), 0, path.as_mut_ptr()) };
    let end = path.iter().position(|unit| *unit == 0)?;
    Some(PathBuf::from(std::ffi::OsString::from_wide(&path[..end]))).filter(|folder| answer == 0 && folder.is_dir())
}
#[cfg(not(windows))]
fn documents() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let documents = home.join("Documents");
    Some(if documents.is_dir() { documents } else { home })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_stay_beside_a_configuration_of_the_person() {
        let folder = std::env::temp_dir();
        assert_eq!(beside(&folder), folder, "the folder is not one of programs");
    }
    #[test]
    fn data_do_not_go_to_the_folder_of_programs() {
        let programs = std::env::current_exe().unwrap().parent().unwrap().join("examples");
        assert_ne!(beside(&programs), programs, "the folder is beside the program");
    }
}
