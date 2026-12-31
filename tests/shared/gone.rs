//! What a test has put into the folder for temporary files goes away when its program ends: on many computers that folder lies in memory.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

static ALL: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
extern "C" { fn atexit(f: extern "C" fn()) -> i32; }
extern "C" fn clean() {
    let Ok(all) = ALL.lock() else { return };
    for p in all.iter() {
        let _ = std::fs::remove_dir_all(p);
        // a base has files beside it
        for e in ["", "-wal", "-shm", ".events", ".events-wal", ".events-shm"] { let _ = std::fs::remove_file(format!("{}{e}", p.display())); }
    }
}
/// Remembers a folder or a file, which may not be there yet, and gives it back.
pub fn later(p: impl AsRef<Path>) -> PathBuf {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| { unsafe { atexit(clean); } });
    ALL.lock().unwrap().push(p.as_ref().into());
    p.as_ref().into()
}
