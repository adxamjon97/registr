//! Whether a person holds Ctrl+Break or Esc right now. A module that works keeps the window busy, so its events do not come; the system knows the keys without them.
use eframe::egui::{Context, Key, Modifiers};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// The press that has ended a module comes to the window later: it must not close the form with the words of the error.
const LATE: Duration = Duration::from_secs(1);
thread_local! { static ENDED: Cell<Option<Instant>> = const { Cell::new(None) }; }

pub fn held() -> bool {
    let on = keys::held();
    if on { ENDED.set(Some(Instant::now())) }
    on
}

/// Takes that press away before anything of the window sees it.
pub fn swallow(ctx: &Context) {
    if ENDED.get().is_none_or(|t| t.elapsed() > LATE) { return }
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
}

#[cfg(target_os = "linux")]
mod keys {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    use x11rb::rust_connection::RustConnection;

    const ESCAPE: u32 = 0xff1b;
    const BREAK: [u32; 2] = [0xff13, 0xff6b];
    const CONTROL: [u32; 2] = [0xffe3, 0xffe4];

    /// A connection of our own, with the codes of the three keys.
    struct Keys { x: RustConnection, pid: u32, escape: Vec<u8>, stop: Vec<u8>, control: Vec<u8> }

    impl Keys {
        fn new() -> Option<Self> {
            use x11rb::connection::Connection;

            let (x, _) = x11rb::connect(None).ok()?;
            let (min, max) = (x.setup().min_keycode, x.setup().max_keycode);
            let map = x.get_keyboard_mapping(min, max - min + 1).ok()?.reply().ok()?;
            let of = |want: &[u32]| (min..=max).zip(map.keysyms.chunks(map.keysyms_per_keycode as usize)).filter(|(_, s)| s.iter().any(|k| want.contains(k))).map(|x| x.0).collect();
            let (escape, stop, control) = (of(&[ESCAPE]), of(&BREAK), of(&CONTROL));
            let pid = x.intern_atom(false, b"_NET_WM_PID").ok()?.reply().ok()?.atom;
            Some(Self { x, pid, escape, stop, control })
        }

        /// The keys belong to the window that has the keyboard; another program may use Esc for itself.
        fn ours(&self) -> Option<bool> {
            let w = self.x.get_input_focus().ok()?.reply().ok()?.focus;
            let p = self.x.get_property(false, w, self.pid, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
            Some(p.value32()?.next()? == std::process::id())
        }

        fn held(&self) -> Option<bool> {
            let map = self.x.query_keymap().ok()?.reply().ok()?.keys;
            let down = |codes: &[u8]| codes.iter().any(|c| map[*c as usize / 8] >> (c % 8) & 1 == 1);
            Some((down(&self.escape) || down(&self.stop) && down(&self.control)) && self.ours()?)
        }
    }

    thread_local! { static KEYS: Option<Keys> = Keys::new(); }

    /// Wayland tells nobody about the keys, there it is always `false`.
    pub fn held() -> bool {
        if std::env::var_os("DISPLAY").is_none() { return false }
        KEYS.with(|k| k.as_ref().and_then(Keys::held)).unwrap_or(false)
    }
}

#[cfg(windows)]
mod keys {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    }
    const ESCAPE: i32 = 0x1B;
    /// Ctrl+Break is one key for Windows.
    const CANCEL: i32 = 0x03;

    pub fn held() -> bool {
        let mut process = 0;
        // SAFETY: the calls only read the state of the system, `process` lives longer than its call
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
            process == std::process::id() && [ESCAPE, CANCEL].into_iter().any(|k| GetAsyncKeyState(k) < 0)
        }
    }
}

#[cfg(target_os = "macos")]
mod keys {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" { fn CGEventSourceKeyState(source: i32, key: u16) -> bool; }
    const ESCAPE: u16 = 53;

    // SAFETY: the call only reads the state of the keyboard
    pub fn held() -> bool { unsafe { CGEventSourceKeyState(0, ESCAPE) } }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
mod keys { pub fn held() -> bool { false } }
