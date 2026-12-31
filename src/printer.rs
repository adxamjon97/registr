//! Printers of the system. Linux and macOS: the commands of CUPS get a PDF. Windows: pages go to the spooler as pixels, no program for PDF is needed.
use crate::pages::Paged;
use crate::sheet::Sheet;
use crate::value::Value;

/// What the system has to print with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printers { pub names: Vec<String>, pub usual: Option<String> }
/// A printer as the list of a window shows it. `title`: what people call it, `name`: what the system does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printer { pub name: String, pub title: String, /** Where it stands. */ pub place: String, pub usual: bool, pub network: bool, /** It takes no pages now; the reason may be empty. */ pub stopped: Option<String> }
/// How to reach the printers: the commands may be others.
#[derive(Clone, Debug)]
pub struct Spool { pub lp: std::path::PathBuf, pub lpstat: std::path::PathBuf }
impl Default for Spool { fn default() -> Spool { Spool { lp: "lp".into(), lpstat: "lpstat".into() } } }
/// Pages and how to print them. It may go to another thread.
pub struct Job { pub title: String, /** Empty: the usual one of the system. */ pub printer: String, pub copies: usize, /** Copies go one after another, not page by page. */ pub collate: bool, /** `ЧерноБелаяПечать`. */ pub gray: bool, name: &'static str, mm: (f32, f32), wide: bool, #[cfg(not(windows))] pdf: Vec<u8>, #[cfg(windows)] leaves: Leaves }
/// Pages that become pixels: ours or those of a file.
#[cfg(windows)]
enum Leaves { Own(crate::pdf::Plates), File(std::sync::Arc<crate::pdf_doc::Paper>) }
#[cfg(windows)]
impl Leaves {
    fn count(&self) -> usize { match self { Self::Own(plates) => plates.len(), Self::File(paper) => paper.count() } }
    fn draw(&self, page: usize, dots: f32) -> Result<crate::pdf_doc::Dots, String> {
        match self {
            Self::Own(plates) => { let canvas = plates.draw(page, dots); Ok(crate::pdf_doc::Dots { width: canvas.width, height: canvas.height, colours: canvas.pixels }) }
            Self::File(paper) => paper.dots(page, dots.into()),
        }
    }
    /// Sides of a page in millimetres; `None`: they are those of the job.
    fn size(&self, page: usize) -> Option<(f32, f32)> {
        let Self::File(paper) = self else { return None };
        let (width, height) = paper.size(page);
        Some((millimetres(width), millimetres(height)))
    }
}
/// Points of PDF as millimetres.
fn millimetres(points: f64) -> f32 { (points * 25.4 / 72.0) as f32 }

const NONE: &str = words!("В системе нет принтера. Добавьте его в настройках системы или сохраните документ в PDF");
fn text(s: &Sheet, p: &str) -> String { match s.props.borrow().get(p) { Some(Value::Str(t)) => t.trim().to_string(), _ => String::new() } }
/// What the choice of a printer is remembered by: the key the document gives, its template, or its title without numbers and dates.
pub fn key(s: &Sheet, title: &str) -> String {
    let own = [text(s, "ключпараметровпечати"), text(s, "имяпараметровпечати"), s.data.borrow().from.to_string()].into_iter().find(|t| !t.is_empty());
    own.unwrap_or_else(|| title.split_whitespace().filter(|w| !w.contains(|c: char| c.is_ascii_digit())).collect::<Vec<_>>().join(" ")).to_lowercase().replace(['\t', '\n', '\r'], " ")
}
/// What is said of a printer that is switched off in the system.
pub fn stopped(to: &str, why: &str) -> String { if why.is_empty() { t!("Принтер «{to}» остановлен", to) } else { t!("Принтер «{to}» остановлен: {why}", to, why) } }
impl Job {
    pub fn of(s: &Sheet, p: &Paged, title: &str) -> Job {
        let title = if title.is_empty() { let from = s.data.borrow().from.to_string(); if from.is_empty() { t!("Документ").into() } else { from } } else { title.to_string() };
        Job {
            printer: text(s, "имяпринтера"), copies: s.number("количествоэкземпляров").clamp(1, 999), collate: s.flag("разборпокопиям"), gray: s.flag("чернобелаяпечать"), name: p.paper.name, mm: p.paper.mm, wide: p.wide,
            #[cfg(not(windows))] pdf: crate::pdf::write(p, &title), #[cfg(windows)] leaves: Leaves::Own(crate::pdf::Plates::of(p)), title,
        }
    }
    /// A file of PDF; the paper is that of its first page.
    pub fn of_file(paper: &std::sync::Arc<crate::pdf_doc::Paper>, title: &str) -> Result<Job, String> {
        if paper.count() == 0 { return Err(t!("В документе нет страниц").into()) }
        let (width, height) = paper.size(0);
        let (width, height) = (millimetres(width), millimetres(height));
        let wide = width > height;
        let near = |known: f32, side: f32| (known - side).abs() < 2.0;
        let name = crate::pages::SIZES.iter().find(|size| near(size.1, width.min(height)) && near(size.2, width.max(height))).map_or("Custom", |size| size.0);
        Ok(Job {
            title: if title.is_empty() { t!("Документ").into() } else { title.into() }, printer: String::new(), copies: 1, collate: true, gray: false, name, mm: (width, height), wide,
            #[cfg(not(windows))] pdf: paper.plain()?, #[cfg(windows)] leaves: Leaves::File(paper.clone()),
        })
    }
    /// Gives the pages to the system; the answer is the name of the printer.
    pub fn send(&self, spool: &Spool) -> Result<String, String> {
        let all = spool.printers()?;
        let to = if !self.printer.is_empty() {
            all.names.iter().find(|n| **n == self.printer).or_else(|| all.names.iter().find(|n| n.to_lowercase() == self.printer.to_lowercase())).cloned()
                .ok_or_else(|| if all.names.is_empty() { crate::tr::tr(NONE).into() } else { t!("Принтер «{to}» не найден. Есть: {names}", to = self.printer, names = all.names.join(", ")) })?
        } else {
            match (&all.usual, &all.names[..]) { (Some(n), _) => n.clone(), (_, [one]) => one.clone(), (_, []) => return Err(crate::tr::tr(NONE).into()), _ => return Err(t!("Принтер по умолчанию не назначен. Назначьте его в настройках системы. Есть: {names}", names = all.names.join(", "))) }
        };
        if let Some(why) = spool.stopped(&to) { return Err(stopped(&to, &why)) }
        self.give(spool, &to)?;
        Ok(to)
    }
    /// The same in a thread of its own: nobody waits for a slow service. `done` runs when the answer is there.
    pub fn start(self, spool: &Spool, done: impl FnOnce() + Send + 'static) -> std::sync::mpsc::Receiver<Result<String, String>> {
        let ((tx, rx), spool) = (std::sync::mpsc::channel(), spool.clone());
        std::thread::spawn(move || { let _ = tx.send(self.send(&spool)); done() });
        rx
    }
}

#[cfg(not(windows))]
mod cups {
    use super::*;
    use std::io::{Read, Write};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// Runs a command of CUPS with `give` as its input. One that hangs, because its server is far, is stopped.
    fn run(c: &Path, args: &[String], give: &[u8], wait: Duration) -> Result<(bool, String, String), String> {
        let mut p = Command::new(c).args(args).env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { t!("Печать недоступна: в системе нет CUPS (команды lp и lpstat). Установите его или сохраните документ в PDF").to_string() } else { format!("{}: {e}", c.display()) })?;
        let (input, give) = (p.stdin.take(), give.to_vec());
        // a pipe holds little: all three are served at once
        let feed = std::thread::spawn(move || if let Some(mut i) = input { let _ = i.write_all(&give); });
        let read = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || { let mut t = vec![]; if let Some(mut r) = r { let _ = r.read_to_end(&mut t); } String::from_utf8_lossy(&t).into_owned() });
        let (out, bad) = (read(p.stdout.take().map(|x| Box::new(x) as _)), read(p.stderr.take().map(|x| Box::new(x) as _)));
        let start = Instant::now();
        let ok = loop {
            match p.try_wait().map_err(|e| e.to_string())? {
                Some(s) => break s.success(),
                None if start.elapsed() > wait => { let _ = p.kill(); let _ = p.wait(); return Err(t!("Служба печати не отвечает. Попробуйте ещё раз или сохраните документ в PDF").into()) }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let _ = feed.join();
        Ok((ok, out.join().unwrap_or_default(), bad.join().unwrap_or_default()))
    }
    impl Spool {
        pub fn printers(&self) -> Result<Printers, String> {
            let ask = |a: &str| run(&self.lpstat, &[a.to_string()], &[], Duration::from_secs(10));
            let (ok, list, _) = ask("-e")?;
            let mut names: Vec<String> = if ok { list.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect() } else { vec![] };
            // an old CUPS does not know -e: «printer Name is idle…»
            if names.is_empty() { names = ask("-p")?.1.lines().filter_map(|l| l.strip_prefix("printer ")?.split_whitespace().next().map(String::from)).collect() }
            let usual = ask("-d")?.1.lines().find_map(|l| l.strip_prefix("system default destination:").map(|n| n.trim().to_string())).filter(|n| !n.is_empty());
            if let Some(u) = &usual { if !names.contains(u) { names.push(u.clone()) } }
            Ok(Printers { names, usual })
        }
        /// The printers with what is known of them.
        pub fn list(&self) -> Result<Vec<Printer>, String> {
            let p = self.printers()?;
            // only an addition: the names are enough to print
            let about = self.about(None);
            Ok(p.names.into_iter().map(|n| {
                let x = about.iter().find(|x| x.name == n).cloned().unwrap_or_default();
                Printer { usual: p.usual.as_ref() == Some(&n), title: if x.title.is_empty() { n.clone() } else { x.title }, name: n, ..x }
            }).collect())
        }
        /// `lpstat -l -p`: «printer Name is idle…» or «printer Name disabled since…», then lines about it with a tab before them.
        fn about(&self, name: Option<&str>) -> Vec<Printer> {
            let args: Vec<String> = ["-l", "-p"].into_iter().chain(name).map(String::from).collect();
            let Ok((_, text, _)) = run(&self.lpstat, &args, &[], Duration::from_secs(10)) else { return vec![] };
            let (mut out, mut fresh) = (Vec::<Printer>::new(), false);
            for l in text.lines() {
                if let Some(r) = l.strip_prefix("printer ") {
                    let mut w = r.split_whitespace();
                    out.push(Printer { name: w.next().unwrap_or("").into(), stopped: (w.next() == Some("disabled")).then(String::new), ..Default::default() });
                    fresh = true;
                    continue
                }
                let (Some(p), l) = (out.last_mut(), l.trim()) else { continue };
                if let Some(t) = l.strip_prefix("Description:") { p.title = t.trim().into() } else if let Some(t) = l.strip_prefix("Location:") { p.place = t.trim().into() }
                // the reason stands just under the name
                else if let (true, Some(why), false) = (fresh, &mut p.stopped, l == "reason unknown" || l.starts_with("Form mounted")) { *why = l.trim_end_matches('.').into() }
                fresh = false;
            }
            out
        }
        pub(super) fn stopped(&self, name: &str) -> Option<String> { self.about(Some(name)).into_iter().find(|p| p.name == name)?.stopped }
    }
    impl Spool {
        /// Commands of the printer itself: no filter touches them.
        pub fn raw(&self, to: &str, commands: &[u8]) -> Result<(), String> {
            let args = ["-d", to, "-o", "raw", "-t", "Registr"].map(String::from);
            let (ok, _, bad) = run(&self.lp, &args, commands, Duration::from_secs(30))?;
            if ok { Ok(()) } else { Err(t!("Принтер «{to}» не принял документ: {lp}", to, lp = bad.trim().trim_start_matches("lp:").trim())) }
        }
    }
    impl Job {
        pub(super) fn give(&self, spool: &Spool, to: &str) -> Result<(), String> {
            let media = match self.name { "Custom" => { let (w, h) = if self.wide { (self.mm.1, self.mm.0) } else { self.mm }; format!("Custom.{w}x{h}mm") } n => n.to_string() };
            let title: String = self.title.chars().map(|c| if c.is_control() { ' ' } else { c }).take(120).collect();
            let mut args = ["-d", to, "-n", &self.copies.to_string(), "-o", if self.collate { "collate=true" } else { "collate=false" }, "-o", &format!("media={media}"), "-o", "print-scaling=none", "-t", &title].map(String::from).to_vec();
            if self.gray { args.extend(["-o".into(), "print-color-mode=monochrome".into()]) }
            let (ok, _, bad) = run(&spool.lp, &args, &self.pdf, Duration::from_secs(120))?;
            if ok { Ok(()) } else { Err(t!("Принтер «{to}» не принял документ: {lp}", to, lp = bad.trim().trim_start_matches("lp:").trim())) }
        }
    }
}

/// The names and shapes are those of the documentation of Windows.
#[cfg(windows)]
#[allow(non_snake_case)]
mod gdi {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    type H = *mut c_void;
    #[repr(C)]
    struct Info4 { name: *const u16, server: *const u16, attributes: u32 }
    #[repr(C)]
    struct DocInfo { size: i32, name: *const u16, output: *const u16, kind: *const u16, flags: u32 }
    #[repr(C)]
    struct Bitmap { size: u32, width: i32, height: i32, planes: u16, bits: u16, compression: u32, image: u32, xdots: i32, ydots: i32, used: u32, important: u32, colors: u32 }
    #[link(name = "winspool")]
    unsafe extern "system" {
        fn EnumPrintersW(flags: u32, name: *const u16, level: u32, to: *mut u8, size: u32, needed: *mut u32, count: *mut u32) -> i32;
        fn GetDefaultPrinterW(to: *mut u16, size: *mut u32) -> i32;
        fn OpenPrinterW(name: *const u16, to: *mut H, how: *const c_void) -> i32;
        fn ClosePrinter(h: H) -> i32;
        fn GetPrinterW(h: H, level: u32, to: *mut u8, size: u32, needed: *mut u32) -> i32;
        fn DocumentPropertiesW(window: H, printer: H, name: *const u16, to: *mut u8, from: *const u8, mode: u32) -> i32;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateDCW(driver: *const u16, device: *const u16, port: *const u16, mode: *const u8) -> H;
        fn DeleteDC(h: H) -> i32;
        fn GetDeviceCaps(h: H, what: i32) -> i32;
        fn StartDocW(h: H, i: *const DocInfo) -> i32;
        fn EndDoc(h: H) -> i32;
        fn AbortDoc(h: H) -> i32;
        fn StartPage(h: H) -> i32;
        fn EndPage(h: H) -> i32;
        fn StretchDIBits(h: H, x: i32, y: i32, w: i32, high: i32, sx: i32, sy: i32, sw: i32, sh: i32, bits: *const u8, about: *const Bitmap, usage: u32, how: u32) -> i32;
    }
    fn wide(t: &str) -> Vec<u16> { t.encode_utf16().filter(|c| *c != 0).chain([0]).collect() }
    unsafe fn read(p: *const u16) -> String { if p.is_null() { return String::new() } let mut n = 0; unsafe { while *p.add(n) != 0 { n += 1 } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) } }
    fn failed(what: &str) -> String { format!("{what}: {}", std::io::Error::last_os_error()) }
    impl Spool {
        pub fn printers(&self) -> Result<Printers, String> { let p = self.list()?; Ok(Printers { usual: p.iter().find(|p| p.usual).map(|p| p.name.clone()), names: p.into_iter().map(|p| p.name).collect() }) }
        /// The printers with what is known of them without asking each one: far ones answer slowly.
        pub fn list(&self) -> Result<Vec<Printer>, String> {
            // local ones and the ones the person has connected
            const WHICH: u32 = 2 | 4;
            let (mut size, mut n) = (0, 0);
            unsafe { EnumPrintersW(WHICH, null(), 4, null_mut(), 0, &mut size, &mut n) };
            // names of eight bytes keep the records where they must stand
            let mut b = vec![0u64; size as usize / 8 + 1];
            let room = (b.len() * 8) as u32;
            if size > 0 && unsafe { EnumPrintersW(WHICH, null(), 4, b.as_mut_ptr().cast(), room, &mut size, &mut n) } == 0 { return Err(failed(t!("Список принтеров не получен"))) }
            let mut usual = [0u16; 512];
            let mut size = usual.len() as u32;
            let usual = (unsafe { GetDefaultPrinterW(usual.as_mut_ptr(), &mut size) } != 0).then(|| unsafe { read(usual.as_ptr()) });
            const NETWORK: u32 = 0x10;
            Ok((0..n as usize).map(|k| {
                let (name, at) = unsafe { let x = &*b.as_ptr().cast::<Info4>().add(k); (read(x.name), x.attributes) };
                Printer { usual: usual.as_ref() == Some(&name), title: name.clone(), name, network: at & NETWORK != 0, ..Default::default() }
            }).collect())
        }
        /// The state of a printer: `PRINTER_INFO_6` is one number.
        pub(super) fn stopped(&self, name: &str) -> Option<String> {
            let mut h: H = null_mut();
            if unsafe { OpenPrinterW(wide(name).as_ptr(), &mut h, null()) } == 0 { return None }
            let (mut state, mut need) = ([0u32; 2], 0);
            let ok = unsafe { GetPrinterW(h, 6, state.as_mut_ptr().cast(), 8, &mut need) } != 0;
            unsafe { ClosePrinter(h) };
            // paused, no paper, switched off
            if !ok { None } else if state[0] & 0x10 != 0 { Some(t!("нет бумаги").into()) } else if state[0] & 0x80 != 0 { Some(t!("не на связи").into()) } else { (state[0] & 1 != 0).then(String::new) }
        }
    }
    #[repr(C)]
    struct RawDoc { name: *const u16, output: *const u16, kind: *const u16 }
    #[link(name = "winspool")]
    unsafe extern "system" {
        fn StartDocPrinterW(h: H, level: u32, about: *const RawDoc) -> u32;
        fn WritePrinter(h: H, from: *const u8, size: u32, written: *mut u32) -> i32;
        fn EndDocPrinter(h: H) -> i32;
    }
    impl Spool {
        /// Commands of the printer itself: the driver does not touch them.
        pub fn raw(&self, to: &str, commands: &[u8]) -> Result<(), String> {
            let (name, title, kind) = (wide(to), wide("Registr"), wide("RAW"));
            let mut h: H = null_mut();
            if unsafe { OpenPrinterW(name.as_ptr(), &mut h, null()) } == 0 { return Err(failed(&t!("Принтер «{to}» не отвечает", to))) }
            let about = RawDoc { name: title.as_ptr(), output: null(), kind: kind.as_ptr() };
            // SAFETY: the handle is open until `ClosePrinter`, texts and bytes live through the calls
            let result = unsafe {
                if StartDocPrinterW(h, 1, &about) == 0 { Err(failed(&t!("Принтер «{to}» не принял документ", to))) } else {
                    let mut rest = commands;
                    let mut result = Ok(());
                    while !rest.is_empty() {
                        let mut n = 0;
                        if WritePrinter(h, rest.as_ptr(), rest.len().min(1 << 20) as u32, &mut n) == 0 || n == 0 { result = Err(failed(&t!("Принтер «{to}» остановил печать", to))); break }
                        rest = &rest[(n as usize).min(rest.len())..];
                    }
                    if EndDocPrinter(h) == 0 && result.is_ok() { result = Err(failed(&t!("Принтер «{to}» не закончил печать", to))) }
                    result
                }
            };
            unsafe { ClosePrinter(h) };
            result
        }
    }
    struct Dc(H);
    impl Drop for Dc { fn drop(&mut self) { unsafe { DeleteDC(self.0); } } }
    impl Job {
        /// How the printer is set up, with our paper and its side. Empty: as it is.
        fn mode(&self, name: &[u16]) -> Vec<u64> {
            const OUT: u32 = 2;
            const IN: u32 = 8;
            let mut h: H = null_mut();
            if unsafe { OpenPrinterW(name.as_ptr(), &mut h, null()) } == 0 { return vec![] }
            let size = unsafe { DocumentPropertiesW(null_mut(), h, name.as_ptr(), null_mut(), null(), 0) };
            // no less than the part whose places are known
            let mut b = vec![0u64; size.max(0) as usize / 8 + 32];
            let at = b.as_mut_ptr().cast::<u8>();
            let mut ok = size > 0 && unsafe { DocumentPropertiesW(null_mut(), h, name.as_ptr(), at, null(), OUT) } >= 0;
            if ok {
                let own = self.name == "Custom";
                let (w, l) = if self.wide { (self.mm.1, self.mm.0) } else { self.mm };
                let set = |place: usize, v: i16| unsafe { at.add(place).cast::<i16>().write_unaligned(v) };
                set(76, if self.wide { 2 } else { 1 });
                set(78, if own { 256 } else { crate::pages::paper_number(self.name) });
                if own { set(80, (l * 10.0) as i16); set(82, (w * 10.0) as i16) }
                if self.gray { set(92, 1) }
                unsafe { let f = at.add(72).cast::<u32>(); f.write_unaligned(f.read_unaligned() | 1 | 2 | if own { 4 | 8 } else { 0 } | if self.gray { 0x800 } else { 0 }) }
                // the driver puts the rest in order
                ok = unsafe { DocumentPropertiesW(null_mut(), h, name.as_ptr(), at, at, IN | OUT) } >= 0;
            }
            unsafe { ClosePrinter(h) };
            if ok { b } else { vec![] }
        }
        pub(super) fn give(&self, _: &Spool, to: &str) -> Result<(), String> {
            let (name, title) = (wide(to), wide(&self.title));
            let mode = self.mode(&name);
            let dc = Dc(unsafe { CreateDCW(null(), name.as_ptr(), null(), if mode.is_empty() { null() } else { mode.as_ptr().cast() }) });
            if dc.0.is_null() { return Err(failed(&t!("Принтер «{to}» не отвечает", to))) }
            let info = DocInfo { size: size_of::<DocInfo>() as i32, name: title.as_ptr(), output: null(), kind: null(), flags: 0 };
            if unsafe { StartDocW(dc.0, &info) } <= 0 { return Err(failed(&t!("Принтер «{to}» не принял документ", to))) }
            let cap = |n| unsafe { GetDeviceCaps(dc.0, n) };
            // dots in an inch, and where the printer can begin to print
            let ((dx, dy), (left, top)) = ((cap(88).max(1) as f32, cap(90).max(1) as f32), (cap(112), cap(113)));
            let dots = dx.min(300.0);
            let n = self.leaves.count();
            let order: Vec<usize> = if self.collate { (0..self.copies).flat_map(|_| 0..n).collect() } else { (0..n).flat_map(|p| std::iter::repeat_n(p, self.copies)).collect() };
            let mut last: Option<(usize, usize, usize, Vec<u8>)> = None;
            for p in order {
                if last.as_ref().is_none_or(|l| l.0 != p) {
                    let c = match self.leaves.draw(p, dots) { Ok(c) => c, Err(x) => { unsafe { AbortDoc(dc.0) }; return Err(x) } };
                    // rows of a bitmap: blue goes first, the length is a multiple of four
                    let line = (c.width * 3).div_ceil(4) * 4;
                    let mut b = vec![0; line * c.height];
                    for (to, from) in b.chunks_mut(line).zip(c.colours.chunks(c.width * 3)) { for (t, f) in to.chunks_mut(3).zip(from.chunks(3)) { t.copy_from_slice(&[f[2], f[1], f[0]]) } }
                    last = Some((p, c.width, c.height, b));
                }
                let Some((_, w, h, bits)) = &last else { continue };
                let about = Bitmap { size: size_of::<Bitmap>() as u32, width: *w as i32, height: -(*h as i32), planes: 1, bits: 24, compression: 0, image: 0, xdots: 0, ydots: 0, used: 0, important: 0, colors: 0 };
                let mm = self.leaves.size(p).unwrap_or(self.mm);
                let size = |mm: f32, dots: f32| (mm / 25.4 * dots).round() as i32;
                const COPY: u32 = 0x00CC_0020;
                let ok = unsafe { StartPage(dc.0) > 0 && StretchDIBits(dc.0, -left, -top, size(mm.0, dx), size(mm.1, dy), 0, 0, *w as i32, *h as i32, bits.as_ptr(), &about, 0, COPY) != 0 && EndPage(dc.0) > 0 };
                if !ok { let x = failed(&t!("Принтер «{to}» остановил печать", to)); unsafe { AbortDoc(dc.0) }; return Err(x) }
            }
            if unsafe { EndDoc(dc.0) } <= 0 { return Err(failed(&t!("Принтер «{to}» не закончил печать", to))) }
            Ok(())
        }
    }
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use crate::sheet::{Cell, Data, Row};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    /// Commands that only write down what they were given: nothing is printed.
    pub(crate) fn fake(name: &str, names: &str, usual: &str) -> (Spool, PathBuf) {
        let d = std::env::temp_dir().join(format!("registr-lp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |n: &str, t: String| { let p = d.join(n); std::fs::write(&p, t).unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); p };
        let lp = put("lp", format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}/args'\ncat > '{0}/file'\n[ \"$2\" = Сломан ] && echo 'lp: The printer is off' >&2 && exit 1\nexit 0\n", d.display()));
        let lpstat = put("lpstat", format!("#!/bin/sh\ncase $1 in -e) printf '{names}';; -d) echo '{usual}';; esac\n"));
        (Spool { lp, lpstat }, d)
    }
    fn args(d: &Path) -> Vec<String> { std::fs::read_to_string(d.join("args")).unwrap().lines().map(String::from).collect() }
    fn doc() -> Sheet { Sheet::new(Data { rows: vec![Row { cells: [(0, Cell { text: "Счёт".into(), ..Default::default() })].into(), ..Default::default() }], ..Default::default() }) }
    fn send(s: &Sheet, spool: &Spool) -> Result<String, String> { Job::of(s, &Paged::of(s, false), "Счёт № 5").send(spool) }
    #[test]
    fn a_document_goes_to_the_printer_as_pdf() {
        let (spool, d) = fake("good", "Касса\\nСклад\\nСломан\\n", "system default destination: Склад");
        let s = doc();
        assert_eq!(spool.printers().unwrap(), Printers { names: vec!["Касса".into(), "Склад".into(), "Сломан".into()], usual: Some("Склад".into()) });
        assert_eq!(send(&s, &spool).unwrap(), "Склад");
        assert_eq!(args(&d), ["-d", "Склад", "-n", "1", "-o", "collate=true", "-o", "media=A4", "-o", "print-scaling=none", "-t", "Счёт № 5"]);
        assert!(std::fs::read(d.join("file")).unwrap().starts_with(b"%PDF"));
        { let mut p = s.props.borrow_mut(); for (k, v) in [("имяпринтера", Value::str("касса")), ("количествоэкземпляров", Value::int(3)), ("разборпокопиям", Value::Bool(false)), ("размерстраницы", Value::str("Custom")), ("ширинастраницы", Value::int(58)), ("высотастраницы", Value::int(100))] { p.insert(k, v); } }
        assert_eq!(send(&s, &spool).unwrap(), "Касса");
        assert_eq!(args(&d)[1..8], ["Касса", "-n", "3", "-o", "collate=false", "-o", "media=Custom.58x100mm"]);
        s.props.borrow_mut().insert("имяпринтера", Value::str("Сломан"));
        assert_eq!(send(&s, &spool).unwrap_err(), "Принтер «Сломан» не принял документ: The printer is off");
        s.props.borrow_mut().insert("имяпринтера", Value::str("Нет такого"));
        assert_eq!(send(&s, &spool).unwrap_err(), "Принтер «Нет такого» не найден. Есть: Касса, Склад, Сломан");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn what_is_known_of_the_printers_and_which_one_is_off() {
        let (spool, d) = fake("about", "Kyocera\\nКасса\\nHP\\nНовый\\n", "system default destination: Kyocera");
        let about = "printer Kyocera is idle.  enabled since Mon 21 Dec 2026\n\tForm mounted:\n\tContent types: any\n\tDescription: Kyocera в бухгалтерии\n\tLocation: 2 этаж\nprinter Касса disabled since Mon 21 Dec 2026 -\n\tPaused\n\tForm mounted:\n\tDescription: Касса, чеки 80 мм\nprinter HP disabled since Mon 21 Dec 2026 -\n\treason unknown\n";
        std::fs::write(d.join("about"), about).unwrap();
        std::fs::write(d.join("lpstat"), format!("{}[ \"$1\" = -l ] && cat '{}/about'\nexit 0\n", std::fs::read_to_string(d.join("lpstat")).unwrap(), d.display())).unwrap();
        let p = spool.list().unwrap();
        assert_eq!(p.iter().map(|p| (p.title.as_str(), p.place.as_str(), p.usual, p.stopped.as_deref())).collect::<Vec<_>>(), [("Kyocera в бухгалтерии", "2 этаж", true, None), ("Касса, чеки 80 мм", "", false, Some("Paused")), ("HP", "", false, Some("")), ("Новый", "", false, None)]);
        let s = doc();
        s.props.borrow_mut().insert("чернобелаяпечать", Value::Bool(true));
        assert_eq!(send(&s, &spool).unwrap(), "Kyocera");
        assert!(args(&d).ends_with(&["-o".into(), "print-color-mode=monochrome".into()]));
        // a queue that is off would keep the pages for days
        s.props.borrow_mut().insert("имяпринтера", Value::str("Касса"));
        assert_eq!(send(&s, &spool).unwrap_err(), "Принтер «Касса» остановлен: Paused");
        s.props.borrow_mut().insert("имяпринтера", Value::str("HP"));
        assert_eq!(send(&s, &spool).unwrap_err(), "Принтер «HP» остановлен");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn without_a_printer_it_says_so() {
        let (spool, d) = fake("none", "", "no system default destination");
        assert_eq!(send(&doc(), &spool).unwrap_err(), NONE);
        std::fs::remove_dir_all(d).unwrap();
        let (spool, d) = fake("many", "А\\nБ\\n", "no system default destination");
        assert!(send(&doc(), &spool).unwrap_err().starts_with("Принтер по умолчанию не назначен."));
        std::fs::remove_dir_all(d).unwrap();
        let no = Spool { lp: "/no such/lp".into(), lpstat: "/no such/lpstat".into() };
        assert!(send(&doc(), &no).unwrap_err().contains("нет CUPS"));
    }
    #[test]
    fn the_key_of_a_document_does_not_depend_on_its_number() {
        let s = doc();
        assert_eq!((key(&s, "Счёт № 5 от 01.02.2026"), key(&s, "Счёт № 6 от 03.02.2026")), ("счёт № от".into(), "счёт № от".into()));
        s.data.borrow_mut().from = "документ.счёт.макет".into();
        assert_eq!(key(&s, "Счёт"), "документ.счёт.макет");
        s.props.borrow_mut().insert("ключпараметровпечати", Value::str("Счёт_А4"));
        assert_eq!(key(&s, "Счёт"), "счёт_а4");
    }
}
#[cfg(all(test, windows))]
mod tests {
    /// Only asks: nothing is printed.
    #[test]
    fn the_list_of_printers_is_read() { let p = super::Spool::default().printers().unwrap(); assert!(p.usual.is_none_or(|u| !u.is_empty()) && p.names.iter().all(|n| !n.is_empty())) }
}
