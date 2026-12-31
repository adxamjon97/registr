//! Where files of a person are put when nobody has said it yet.
use std::path::{Path, PathBuf};

/// The dialog of a new file. Windows would begin in the folder of the program.
pub fn dialog() -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    match documents().filter(|_| cfg!(windows)) { Some(folder) => dialog.set_directory(folder), None => dialog }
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
