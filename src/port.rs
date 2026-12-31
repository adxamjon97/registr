//! Devices: `ПоследовательныйПорт` is a COM port or a device of the network (scales, scanners, receipt printers).
//! 1C has nothing of the kind and needs a component for Windows; here one module works on every system.
use crate::files::{Code, decode, encode};
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use crate::scan::{EVENT, Ears, Heard, SOURCE};
use std::cell::RefCell;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// How long a device may keep us waiting when it is called or takes no bytes.
const PATIENCE: Duration = Duration::from_secs(5);
/// What came and nobody has read is not kept for ever.
const MOST: usize = 1 << 20;

enum Link { Wire(File), Net(TcpStream) }
/// `rest`: came, but is not a whole line yet; `half`: the last line ended with CR, so an LF may follow.
pub struct Port { name: String, link: Option<Link>, code: Code, rest: Vec<u8>, half: bool, ear: Option<Ear> }
/// A thread that reads the port and tells the session what came. It ends with the port.
struct Ear { stop: Arc<AtomicBool>, who: Option<std::thread::JoinHandle<()>> }
impl Drop for Ear { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); if let Some(w) = self.who.take() { let _ = w.join(); } } }

/// Bits of a byte, parity (`N`, `E`, `O`), stop bits: «8N1».
fn frame(t: &str) -> R<(u8, u8, u8)> {
    let b = t.trim().to_ascii_uppercase().into_bytes();
    match b[..] { [d @ b'5'..=b'8', p @ (b'N' | b'E' | b'O'), s @ (b'1' | b'2')] => Ok((d - b'0', p, s - b'0')), _ => Err(format!("Режим порта «{t}»: нужны биты данных, четность и стоповые биты, например 8N1")) }
}
/// `192.168.1.50:9100` is of the network, `COM3` and `/dev/ttyUSB0` are not.
fn network(name: &str) -> bool { !name.starts_with(['/', '\\']) && name.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok()) }

impl Port {
    fn open(name: &str, speed: u32, mode: &str, code: Code) -> R<Port> {
        let name = name.trim();
        if name.is_empty() { return Err("Не указано имя порта".into()) }
        let (bits, fail) = (frame(mode)?, |e: std::io::Error| format!("{name}: {}", reason(&e)));
        let link = if network(name) {
            if let Some((h, p)) = name.rsplit_once(':') { crate::allow::net(h, p.parse().unwrap_or(0))? }
            let mut last = std::io::Error::from(ErrorKind::NotFound);
            let found = name.to_socket_addrs().map_err(fail)?.find_map(|a| TcpStream::connect_timeout(&a, PATIENCE).map_err(|e| last = e).ok());
            let s = found.ok_or_else(|| fail(last))?;
            s.set_nodelay(true).and_then(|_| s.set_write_timeout(Some(PATIENCE))).map_err(fail)?;
            Link::Net(s)
        } else { crate::allow::run(name)?; Link::Wire(system::open(name, speed, bits).map_err(fail)?) };
        Ok(Port { name: name.into(), link: Some(link), code, rest: vec![], half: false, ear: None })
    }
    /// A device whose settings are known; one byte is eight bits without parity.
    pub(crate) fn device(name: &str, speed: u32, code: Code) -> R<Port> { Port::open(name, speed, "8N1", code) }
    pub(crate) fn next_line(&mut self, time: Duration) -> R<Option<String>> { self.line(time, None) }
    /// A printer: of the network, on a port, or a file of a device that is no port (`/dev/usb/lp0`, a shared printer of Windows).
    pub(crate) fn printer(name: &str, speed: u32) -> R<Port> {
        let share = name.starts_with(r"\\") && !name.starts_with(r"\\.\");
        match if share { Err(String::new()) } else { Port::open(name, speed, "8N1", Code::Oem) } {
            Err(x) if share || x.contains("не последовательный порт") => Ok(Port { name: name.into(), link: Some(Link::Wire(system::plain(name).map_err(|e| format!("{name}: {}", reason(&e)))?)), code: Code::Oem, rest: vec![], half: false, ear: None }),
            r => r,
        }
    }
    /// Lets the last bytes reach the device before it is closed. What it has said is read: a connection closed with it unread may lose what was sent.
    pub(crate) fn finish(&mut self) {
        match &mut self.link {
            Some(Link::Net(s)) => {
                let _ = s.shutdown(std::net::Shutdown::Write);
                let (end, mut b) = (Instant::now() + Duration::from_millis(300), [0; 256]);
                while let Some(left) = end.checked_duration_since(Instant::now()).filter(|l| l.as_millis() > 0) { if s.set_read_timeout(Some(left)).is_err() || !matches!(s.read(&mut b), Ok(1..)) { break } }
            }
            Some(Link::Wire(f)) => system::drain(f),
            None => {}
        }
        self.link = None;
    }
    /// From now on each line that comes is an event.
    fn listen(&mut self, ears: Ears, source: String, event: String, mark: Option<Vec<u8>>) -> R<()> {
        self.ear = None;
        let name = self.name.clone();
        let link = match self.link()? { Link::Wire(f) => f.try_clone().map(Link::Wire), Link::Net(s) => s.try_clone().map(Link::Net) }.map_err(|e| format!("{name}: {}", reason(&e)))?;
        let mut p = Port { name, link: Some(link), code: self.code, rest: std::mem::take(&mut self.rest), half: self.half, ear: None };
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let who = std::thread::spawn(move || while !seen.load(Ordering::Relaxed) {
            match p.line(Duration::from_millis(100), mark.as_deref()) {
                Ok(None) => {}
                Ok(Some(data)) => ears.tell(Heard { source: source.clone(), event: event.clone(), data }),
                // the cable is out: the form is told and may open the port again
                Err(x) => { ears.tell(Heard { source: source.clone(), event: "Ошибка".into(), data: x }); break }
            }
        });
        self.ear = Some(Ear { stop, who: Some(who) });
        Ok(())
    }
    fn link(&mut self) -> R<&mut Link> { let n = &self.name; self.link.as_mut().ok_or_else(|| format!("Порт {n} закрыт")) }
    pub(crate) fn write(&mut self, b: &[u8]) -> R<()> {
        let r = match self.link()? { Link::Wire(f) => system::write(f, b), Link::Net(s) => s.write_all(b) };
        r.map_err(|e| format!("{}: {}", self.name, reason(&e)))
    }
    /// The LF of a CR LF is no part of what comes next.
    fn whole(&mut self) { if self.half && !self.rest.is_empty() { if self.rest[0] == b'\n' { self.rest.remove(0); } self.half = false } }
    /// What comes until `end`, at least something of it, goes to `rest`. `false`: nothing came.
    fn wait(&mut self, end: Instant) -> R<bool> {
        let mut b = [0; 4096];
        let left = end.saturating_duration_since(Instant::now());
        let r = match self.link()? {
            Link::Wire(f) => system::read(f, &mut b, left),
            Link::Net(s) => match s.set_read_timeout(Some(left.max(Duration::from_millis(1)))).and_then(|_| s.read(&mut b)) { Ok(0) => Err(ErrorKind::UnexpectedEof.into()), r => r },
        };
        match r {
            Ok(n) => {
                self.rest.extend(&b[..n]);
                self.whole();
                if self.rest.len() > MOST { let n = self.rest.len() - MOST; self.rest.drain(..n); }
                Ok(n > 0)
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(false),
            Err(e) => Err(format!("{}: {}", self.name, reason(&e))),
        }
    }
    /// Bytes: as soon as some are here, or all `count` of them.
    pub(crate) fn read(&mut self, time: Duration, count: Option<usize>) -> R<Vec<u8>> {
        let end = Instant::now() + time;
        let want = count.unwrap_or(1).min(MOST);
        while self.rest.len() < want { if !self.wait(end)? && Instant::now() >= end { break } }
        // the tail of a message is on its way: a pause ends it
        if count.is_none() && !self.rest.is_empty() { while self.wait(Instant::now() + Duration::from_millis(20))? {} }
        let n = count.map_or(self.rest.len(), |c| c.min(self.rest.len()));
        Ok(self.rest.drain(..n).collect())
    }
    /// A line without its end; what is not whole when the time is over waits for the next call. Without `mark` any of CR, LF ends it and empty lines are passed over.
    fn line(&mut self, time: Duration, mark: Option<&[u8]>) -> R<Option<String>> {
        let end = Instant::now() + time;
        loop {
            let found = match mark { Some(m) => self.rest.windows(m.len()).position(|w| w == m).map(|n| (n, m.len())), None => self.rest.iter().position(|b| matches!(b, b'\r' | b'\n')).map(|n| (n, 1)) };
            if let Some((n, skip)) = found {
                let b: Vec<u8> = self.rest.drain(..n + skip).collect();
                self.half = mark.is_none() && b[n] == b'\r';
                self.whole();
                if n == 0 && mark.is_none() { continue }
                return Ok(Some(decode(&b[..n], self.code)))
            }
            if !self.wait(end)? && Instant::now() >= end { return Ok(None) }
        }
    }
}
/// Ports of this computer: the name and what stands on it, when the system knows.
pub(crate) fn list() -> Vec<(String, String)> { system::list() }
/// Why a device does not answer, for a person.
fn reason(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => t!("устройство не найдено. Проверьте имя порта и кабель").into(),
        ErrorKind::PermissionDenied if cfg!(windows) => t!("порт занят другой программой").into(),
        ErrorKind::PermissionDenied => t!("нет прав на порт. Добавьте пользователя в группу dialout (в некоторых системах uucp) и войдите в систему заново").into(),
        ErrorKind::ResourceBusy => t!("порт занят другой программой").into(),
        ErrorKind::ConnectionRefused => t!("устройство не принимает соединение").into(),
        ErrorKind::TimedOut | ErrorKind::WouldBlock => t!("устройство не отвечает").into(),
        ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::BrokenPipe => t!("связь прервана").into(),
        _ => e.to_string(),
    }
}

#[cfg(unix)]
mod system {
    use super::{Duration, ErrorKind, File, Instant, PATIENCE, Read, Write};
    use std::io::{Error, Result};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;

    fn speed(n: u32) -> Option<libc::speed_t> {
        Some(match n {
            300 => libc::B300, 600 => libc::B600, 1200 => libc::B1200, 2400 => libc::B2400, 4800 => libc::B4800, 9600 => libc::B9600, 19200 => libc::B19200, 38400 => libc::B38400,
            57600 => libc::B57600, 115200 => libc::B115200, 230400 => libc::B230400,
            #[cfg(target_os = "linux")]
            460800 => libc::B460800,
            #[cfg(target_os = "linux")]
            921600 => libc::B921600,
            _ => return None,
        })
    }
    fn good(r: libc::c_int) -> Result<()> { if r < 0 { Err(Error::last_os_error()) } else { Ok(()) } }
    pub fn open(name: &str, rate: u32, (bits, parity, stop): (u8, u8, u8)) -> Result<File> {
        let rate = speed(rate).ok_or_else(|| Error::other(format!("скорость {rate} не поддерживается")))?;
        let path = if name.starts_with('/') { name.to_string() } else { format!("/dev/{name}") };
        let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(path)?;
        let fd = f.as_raw_fd();
        // SAFETY: `fd` is open while `f` lives; a termios of zeros is a value of its type, and `tcgetattr` fills it
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut t) < 0 { return Err(Error::other("это не последовательный порт")) }
            // nobody else opens it while we work
            good(libc::ioctl(fd, libc::TIOCEXCL as _))?;
            libc::cfmakeraw(&mut t);
            t.c_cflag &= !(libc::CSIZE | libc::PARENB | libc::PARODD | libc::CSTOPB | libc::CRTSCTS);
            t.c_cflag |= libc::CLOCAL | libc::CREAD | match bits { 5 => libc::CS5, 6 => libc::CS6, 7 => libc::CS7, _ => libc::CS8 };
            t.c_iflag &= !(libc::IXON | libc::IXOFF | libc::IXANY);
            if parity != b'N' { t.c_cflag |= libc::PARENB }
            if parity == b'O' { t.c_cflag |= libc::PARODD }
            if stop == 2 { t.c_cflag |= libc::CSTOPB }
            good(libc::cfsetispeed(&mut t, rate))?;
            good(libc::cfsetospeed(&mut t, rate))?;
            good(libc::tcsetattr(fd, libc::TCSANOW, &t))?;
        }
        Ok(f)
    }
    /// A device that only takes bytes.
    pub fn plain(name: &str) -> Result<File> { std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open(name) }
    pub fn drain(f: &File) {
        // SAFETY: `f` is open
        unsafe { libc::tcdrain(f.as_raw_fd()); }
    }
    /// Whether the port is ready before `end`.
    fn ready(f: &File, what: libc::c_short, end: Instant) -> Result<bool> {
        loop {
            // up, so that a rest of less than a millisecond is not a loop without waiting
            let left = end.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
            let mut p = libc::pollfd { fd: f.as_raw_fd(), events: what, revents: 0 };
            // SAFETY: one `pollfd` that lives through the call
            match unsafe { libc::poll(&mut p, 1, left) } {
                0 => return Ok(false),
                n if n > 0 => return if p.revents & what != 0 { Ok(true) } else { Err(ErrorKind::BrokenPipe.into()) },
                _ => { let e = Error::last_os_error(); if e.kind() != ErrorKind::Interrupted { return Err(e) } }
            }
        }
    }
    pub fn read(f: &mut File, b: &mut [u8], time: Duration) -> Result<usize> {
        if !ready(f, libc::POLLIN, Instant::now() + time)? { return Ok(0) }
        // ready and empty: the cable is out
        match f.read(b)? { 0 => Err(ErrorKind::BrokenPipe.into()), n => Ok(n) }
    }
    pub fn write(f: &mut File, mut b: &[u8]) -> Result<()> {
        while !b.is_empty() {
            if !ready(f, libc::POLLOUT, Instant::now() + PATIENCE)? { return Err(ErrorKind::TimedOut.into()) }
            match f.write(b) { Ok(n) => b = &b[n..], Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {} Err(e) => return Err(e) }
        }
        Ok(())
    }
    /// Names and what is behind them.
    pub fn list() -> Vec<(String, String)> {
        let names = |d: &str| { let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v };
        if cfg!(target_os = "macos") { return names("/dev").into_iter().filter(|n| n.starts_with("cu.")).map(|n| (format!("/dev/{n}"), String::new())).collect() }
        names("/sys/class/tty").into_iter().filter_map(|n| {
            let at = std::path::Path::new("/sys/class/tty").join(&n);
            let word = |p: &str| std::fs::read_to_string(at.join(p)).map(|t| t.trim().to_string()).unwrap_or_default();
            // the kernel names ports that the board does not have: their type is 0
            if !at.join("device").exists() || word("type") == "0" { return None }
            // the name of a USB device stands one or two folders above its port
            let what = ["device/../product", "device/../../product"].map(word).into_iter().find(|w| !w.is_empty()).unwrap_or_default();
            Some((format!("/dev/{n}"), what))
        }).collect()
    }
}
#[cfg(windows)]
mod system {
    use super::{Duration, File, Read, Write};
    use std::io::{Error, ErrorKind, Result};
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    #[derive(Default)]
    struct Dcb { size: u32, rate: u32, flags: u32, reserved: u16, on: u16, off: u16, bits: u8, parity: u8, stop: u8, signs: [u8; 5], last: u16 }
    #[repr(C)]
    struct Times { gap: u32, each: u32, read: u32, write_each: u32, write: u32 }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCommState(h: *mut std::ffi::c_void, d: *mut Dcb) -> i32;
        fn SetCommState(h: *mut std::ffi::c_void, d: *const Dcb) -> i32;
        fn BuildCommDCBW(text: *const u16, d: *mut Dcb) -> i32;
        fn SetCommTimeouts(h: *mut std::ffi::c_void, t: *const Times) -> i32;
        fn QueryDosDeviceW(name: *const u16, to: *mut u16, room: u32) -> u32;
    }
    fn good(r: i32) -> Result<()> { if r == 0 { Err(Error::last_os_error()) } else { Ok(()) } }
    /// A read is over with the first bytes or after `ms`.
    fn times(f: &File, ms: u32) -> Result<()> {
        let t = Times { gap: u32::MAX, each: if ms == 0 { 0 } else { u32::MAX }, read: ms, write_each: 0, write: super::PATIENCE.as_millis() as u32 };
        // SAFETY: the handle is open while `f` lives, the numbers live through the call
        good(unsafe { SetCommTimeouts(f.as_raw_handle(), &t) })
    }
    pub fn open(name: &str, rate: u32, (bits, parity, stop): (u8, u8, u8)) -> Result<File> {
        let path = if name.starts_with('\\') { name.to_string() } else { format!(r"\\.\{name}") };
        let f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
        let how: Vec<u16> = format!("baud={rate} parity={} data={bits} stop={stop} dtr=on rts=on\0", parity as char).encode_utf16().collect();
        let mut d = Dcb { size: std::mem::size_of::<Dcb>() as u32, ..Default::default() };
        // SAFETY: the handle is open while `f` lives; `Dcb` is laid out as Windows has it and `how` ends with a zero
        unsafe {
            if GetCommState(f.as_raw_handle(), &mut d) == 0 { return Err(Error::other("это не последовательный порт")) }
            good(BuildCommDCBW(how.as_ptr(), &mut d))?;
            good(SetCommState(f.as_raw_handle(), &d))?;
        }
        times(&f, 0)?;
        Ok(f)
    }
    pub fn plain(name: &str) -> Result<File> { std::fs::OpenOptions::new().write(true).open(if name.starts_with('\\') { name.to_string() } else { format!(r"\\.\{name}") }) }
    pub fn drain(f: &File) { let _ = f.sync_all(); }
    pub fn read(f: &mut File, b: &mut [u8], time: Duration) -> Result<usize> {
        times(f, time.as_micros().div_ceil(1000).min(u32::MAX as u128 - 1) as u32)?;
        f.read(b)
    }
    pub fn write(f: &mut File, mut b: &[u8]) -> Result<()> { while !b.is_empty() { match f.write(b)? { 0 => return Err(ErrorKind::TimedOut.into()), n => b = &b[n..] } } Ok(()) }
    pub fn list() -> Vec<(String, String)> {
        let mut b = vec![0u16; 1 << 16];
        // SAFETY: `b` has as much room as it is said
        let n = unsafe { QueryDosDeviceW(std::ptr::null(), b.as_mut_ptr(), b.len() as u32) } as usize;
        let mut v: Vec<(u32, String)> = b[..n].split(|c| *c == 0).map(String::from_utf16_lossy).filter_map(|n| Some((n.strip_prefix("COM")?.parse().ok()?, n))).collect();
        v.sort();
        v.into_iter().map(|x| (x.1, String::new())).collect()
    }
}

impl Interp {
    /// Name or address, speed, mode «8N1», encoding of texts.
    pub(crate) fn port_new(&self, a: &[Value]) -> Res<Obj> {
        let some = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined));
        let speed = some(1).map_or(Ok(9600), crate::interp::idx)?;
        let mode = some(2).map_or(Ok("8N1".to_string()), |v| self.text(v))?;
        Ok(Obj::Port(Box::new(RefCell::new(Port::open(&self.text(need(a, 0)?)?, speed as u32, &mode, self.code(some(3))?)?))))
    }
    pub(crate) fn port_call(&self, p: &RefCell<Port>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let mut p = p.borrow_mut();
        let some = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined));
        let bytes = |v: &Value, code: Code| -> Res<Vec<u8>> { if let Value::Obj(o) = v { if let Obj::Bytes(b) = &**o { return Ok(b.to_vec()) } } Ok(encode(&self.text(v)?, code)) };
        // milliseconds to wait: a second, if nothing is said, and no more than a day
        let time = || -> Res<Duration> { Ok(Duration::from_millis(some(0).map_or(Ok(1000), crate::interp::idx)?.min(86_400_000) as u64)) };
        if p.ear.is_some() && matches!(low, "прочитать" | "read" | "прочитатьстроку" | "readline") { return Err("Порт отдаёт события: прочитать его можно после «ОтключитьСобытия»".into()) }
        Ok(Some(match low {
            // lines go to `ВнешнееСобытие` of the active form: the source, the event, the end of a line
            "подключитьсобытия" | "attachevents" => {
                let name = |i: usize, usual: &str| some(i).map_or(Ok(usual.to_string()), |v| self.text(v));
                let mark = some(2).map(|v| bytes(v, p.code)).transpose()?.filter(|m| !m.is_empty());
                let (source, event) = (name(0, SOURCE)?, name(1, EVENT)?);
                p.listen(self.ears.clone(), source, event, mark)?;
                Value::Undefined
            }
            "отключитьсобытия" | "detachevents" => { p.ear = None; Value::Undefined }
            "записать" | "write" => { let b = bytes(need(a, 0)?, p.code)?; p.write(&b)?; Value::Undefined }
            "записатьстроку" | "writeline" => { let mut b = some(0).map_or(Ok(vec![]), |v| bytes(v, p.code))?; b.extend(some(1).map_or(Ok(b"\r\n".to_vec()), |v| bytes(v, p.code))?); p.write(&b)?; Value::Undefined }
            "прочитать" | "read" => { let n = some(1).map(crate::interp::idx).transpose()?; Value::obj(Obj::Bytes(Rc::new(p.read(time()?, n)?))) }
            "прочитатьстроку" | "readline" => { let m = some(1).map(|v| bytes(v, p.code)).transpose()?.filter(|m| !m.is_empty()); p.line(time()?, m.as_deref())?.map_or(Value::Undefined, |t| Value::str(&t)) }
            "открыт" | "isopen" => Value::Bool(p.link.is_some()),
            "закрыть" | "close" => { p.ear = None; p.link = None; p.rest.clear(); Value::Undefined }
            _ => return Ok(None),
        }))
    }
    /// `ПолучитьПоследовательныеПорты()`: an array of structures `Имя`, `Описание`.
    pub(crate) fn port_function(&self, low: &str) -> Option<Res<Value>> {
        if !matches!(low, "получитьпоследовательныепорты" | "getserialports") { return None }
        let one = |(n, what): (String, String)| -> Res<Value> {
            let s = RefCell::new(vec![]);
            crate::interp::struct_put(&s, "Имя", Value::str(&n))?;
            crate::interp::struct_put(&s, "Описание", Value::str(&what))?;
            Ok(Value::obj(Obj::Struct(s)))
        };
        Some(system::list().into_iter().map(one).collect::<Res<Vec<_>>>().map(|v| Value::obj(Obj::Array(RefCell::new(v)))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn ms(n: u64) -> Duration { Duration::from_millis(n) }
    #[test]
    fn names_and_modes() {
        assert_eq!(["192.168.1.50:9100", "printer:9100", "COM3", "/dev/ttyUSB0", "/dev/serial/by-path/usb-0:1.2:1", r"\\.\COM12"].map(network), [true, true, false, false, false, false]);
        assert_eq!((frame("8N1"), frame(" 7e2 ")), (Ok((8, b'N', 1)), Ok((7, b'E', 2))));
        assert!(frame("9N1").is_err() && frame("8N").is_err() && frame("").is_err());
        let no = if cfg!(windows) { "COM250" } else { "ttyNONE7" };
        assert!(Port::open(no, 9600, "8N1", Code::Utf8).err().unwrap().contains("не найдено"));
    }
    #[test]
    fn a_device_of_the_network() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut p = Port::open(&l.local_addr().unwrap().to_string(), 9600, "8N1", Code::Oem).unwrap();
        let mut far = l.accept().unwrap().0;
        p.write(&encode("Чек", Code::Oem)).unwrap();
        let mut b = [0; 3];
        far.read_exact(&mut b).unwrap();
        assert_eq!(b, [0x97, 0xA5, 0xAA]);
        // a line comes in parts; what is not whole waits
        far.write_all(b"4780\r\n12").unwrap();
        assert_eq!(p.line(ms(2000), None).unwrap().as_deref(), Some("4780"));
        let t = Instant::now();
        assert_eq!(p.line(ms(60), None).unwrap(), None);
        assert!(t.elapsed() >= ms(55), "{:?}", t.elapsed());
        far.write_all(b"34\r\n\x02W+1.250\x03").unwrap();
        assert_eq!((p.line(ms(2000), None).unwrap().as_deref(), p.line(ms(2000), Some(b"\x03")).unwrap().as_deref()), (Some("1234"), Some("\x02W+1.250")));
        far.write_all(&[1, 2, 3, 4, 5]).unwrap();
        assert_eq!((p.read(ms(2000), Some(2)).unwrap(), p.read(ms(2000), None).unwrap(), p.read(ms(0), None).unwrap()), (vec![1, 2], vec![3, 4, 5], vec![]));
        drop(far);
        assert!(p.read(ms(2000), None).unwrap_err().contains("связь прервана"));
    }
    #[test]
    fn a_scanner_on_a_port_makes_events() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut p = Port::open(&l.local_addr().unwrap().to_string(), 9600, "8N1", Code::Utf8).unwrap();
        let mut far = l.accept().unwrap().0;
        let (i, tx) = (crate::interp::Interp::open(std::path::Path::new("tests/cfg"), ":memory:").unwrap(), std::sync::mpsc::channel());
        i.on_heard(move || { let _ = tx.0.send(()); });
        p.listen(i.ears.clone(), "Весы".into(), "Вес".into(), None).unwrap();
        far.write_all(b"46012\r\n0104\x1D21A\r").unwrap();
        for _ in 0..2 { tx.1.recv_timeout(ms(5000)).unwrap() }
        let h = |event: &str, data: &str| Heard { source: "Весы".into(), event: event.into(), data: data.into() };
        assert_eq!((i.heard(), i.heard()), (vec![h("Вес", "46012"), h("Вес", "0104\x1D21A")], vec![]));
        // it still takes bytes, and it says that the cable is out
        p.write(b"ok").unwrap();
        let mut b = [0; 2];
        far.read_exact(&mut b).unwrap();
        drop(far);
        tx.1.recv_timeout(ms(5000)).unwrap();
        assert_eq!(i.heard(), [h("Ошибка", &format!("{}: связь прервана", p.name))]);
        p.ear = None;
    }
    /// A terminal pair of the system is a port with a device on its other end.
    #[cfg(unix)]
    #[test]
    fn a_wire() {
        use std::os::fd::FromRawFd;
        // SAFETY: the calls get a descriptor that was just opened; the name is copied before the next call
        let (mut far, name) = unsafe {
            let fd = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            assert!(fd >= 0 && libc::grantpt(fd) == 0 && libc::unlockpt(fd) == 0);
            (File::from_raw_fd(fd), std::ffi::CStr::from_ptr(libc::ptsname(fd)).to_str().unwrap().to_string())
        };
        let mut p = Port::open(&name, 9600, "8N1", Code::Ansi).unwrap();
        // bytes go as they are: no end of line is changed, nothing is echoed
        p.write(b"\x1B@A\n\r").unwrap();
        let mut b = [0; 5];
        far.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"\x1B@A\n\r");
        far.write_all(b"\x03\x11\r\n+0012.5\r\n").unwrap();
        assert_eq!((p.line(ms(2000), None).unwrap().as_deref(), p.line(ms(2000), None).unwrap().as_deref()), (Some("\x03\x11"), Some("+0012.5")));
        assert!(p.read(ms(30), None).unwrap().is_empty());
        assert!(Port::open(&name, 12345, "8N1", Code::Ansi).err().unwrap().contains("скорость 12345"));
        drop(far);
        assert!(p.read(ms(500), None).is_err());
        assert!(Port::open("/dev/null", 9600, "8N1", Code::Ansi).err().unwrap().contains("не последовательный"));
    }
    /// `REGISTR_PORT=COM3 cargo test --lib -- --ignored loop`: a real port whose pins TX and RX are joined gives back what it gets.
    #[test]
    #[ignore = "a port with a loop is needed"]
    fn a_port_with_a_loop() {
        let name = std::env::var("REGISTR_PORT").unwrap();
        let mut p = Port::open(&name, 9600, "8N1", Code::Ansi).unwrap();
        p.write(&encode("Вес 1.250\r\n", Code::Ansi)).unwrap();
        assert_eq!(p.line(ms(3000), None).unwrap().as_deref(), Some("Вес 1.250"));
        let t = Instant::now();
        assert!(p.read(ms(300), None).unwrap().is_empty());
        assert!((290..600).contains(&t.elapsed().as_millis()), "{:?}", t.elapsed());
        println!("{:?}", system::list());
    }
}
