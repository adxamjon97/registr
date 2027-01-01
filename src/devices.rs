//! Devices of this computer: which ones there are, how they are connected, and what is found by itself. The settings are of the computer and not of a base, in `devices.json` beside the other settings. The window is `docs/qurilmalar.html`.
use crate::files::Code;
use crate::jwt::J;
use crate::port::Port;
use crate::printer::Spool;
use rust_decimal::prelude::ToPrimitive;
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::path::Path;
use std::time::Duration;

type R<T> = Result<T, String>;
/// A queue of the system is told from a port by these words: `printer:XP-80`.
const QUEUE: [&str; 2] = ["printer:", "принтер:"];
/// Where printers of receipts and labels listen in a network.
pub const PRINT_PORT: u16 = 9100;

/// Enums whose values are words of the file; the first value is the usual one.
macro_rules! words_of { ($($(#[$about:meta])* $name:ident { $first:ident = $word:literal $(, $value:ident = $other:literal)* })+) => { $(
    $(#[$about])*
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum $name { #[default] $first, $($value),* }
    impl $name {
        pub const ALL: &'static [$name] = &[$name::$first, $($name::$value),*];
        #[must_use]
        pub fn word(self) -> &'static str { match self { $name::$first => $word, $($name::$value => $other),* } }
        fn named(word: Option<&str>) -> $name { $name::ALL.iter().copied().find(|one| Some(one.word()) == word).unwrap_or_default() }
    }
)+ } }
words_of! {
    /// How a device is connected.
    Link { Usb = "usb", Net = "net", Com = "com" }
    /// Who draws the letters of a receipt.
    Letters { Drawn = "drawn", Dos = "cp866", Windows = "cp1251" }
    /// The key a scanner presses after a code.
    End { Enter = "enter", Tab = "tab", Pause = "none" }
    /// The commands a printer of labels understands.
    Language { Tspl = "tspl", Zpl = "zpl", Epl = "epl" }
    /// How scales talk.
    Talk { Line = "line", Cas = "cas" }
}

/// Where a device is. `address`: a queue or a device file, `192.168.1.40:9100`, `COM3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place { pub link: Link, pub address: String, pub speed: u32 }
impl Default for Place { fn default() -> Place { Place { link: Link::Usb, address: String::new(), speed: 9600 } } }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptPrinter { pub place: Place, /** Millimetres: 58 or 80. */ pub paper: u32, pub letters: Letters, pub is_cut: bool, pub is_drawer: bool }
impl Default for ReceiptPrinter { fn default() -> Self { ReceiptPrinter { place: Place::default(), paper: 80, letters: Letters::Drawn, is_cut: true, is_drawer: true } } }

/// `Link::Usb`: the scanner types as a keyboard, so it has no address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scanner { pub place: Place, pub end: End }

/// Sizes are in millimetres, `dots`: in an inch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelPrinter { pub place: Place, pub language: Language, pub width: u32, pub height: u32, pub gap: u32, pub dots: u32 }
impl Default for LabelPrinter { fn default() -> Self { LabelPrinter { place: Place { link: Link::Usb, ..Place::default() }, language: Language::Tspl, width: 58, height: 40, gap: 2, dots: 203 } } }

/// `ask`: what is sent before a line is read; most scales send by themselves. `prefix`: codes of labels with a weight begin so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scales { pub place: Place, pub talk: Talk, pub ask: String, pub is_marked: bool, pub prefix: u32 }
impl Default for Scales { fn default() -> Self { Scales { place: Place { link: Link::Com, ..Place::default() }, talk: Talk::Line, ask: String::new(), is_marked: true, prefix: 21 } } }

/// `None`: the shop has no such device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Devices { pub receipt: Option<ReceiptPrinter>, /** Printers of orders: what is cooked and what is poured. */ pub kitchen: Option<ReceiptPrinter>, pub bar: Option<ReceiptPrinter>, pub scanner: Option<Scanner>, pub label: Option<LabelPrinter>, pub scales: Option<Scales>, /** The second screen is turned to the customer. */ pub is_screen: bool }

fn number(from: &J, name: &str, usual: u32) -> u32 { if let Some(J::Num(value)) = from.get(name) { value.to_u32().unwrap_or(usual) } else { usual } }
fn truth(from: &J, name: &str, usual: bool) -> bool { if let Some(J::Bool(value)) = from.get(name) { *value } else { usual } }
fn words(from: &J, name: &str) -> String { from.str(name).unwrap_or_default().trim().to_string() }
fn map<const COUNT: usize>(pairs: [(&str, J); COUNT]) -> J { J::Map(pairs.into_iter().map(|(name, value)| (name.to_string(), value)).collect()) }
fn text(value: &str) -> J { J::Str(value.into()) }
fn count(value: u32) -> J { J::Num(value.into()) }

impl Place {
    fn read(from: &J) -> Place { Place { link: Link::named(from.str("link")), address: words(from, "address"), speed: number(from, "speed", 9600) } }
    fn into_map(self) -> J { map([("link", text(self.link.word())), ("address", text(&self.address)), ("speed", count(self.speed))]) }
    fn of(from: &J) -> Place { from.get("place").map(Place::read).unwrap_or_default() }
}

impl ReceiptPrinter {
    fn read(from: &J) -> ReceiptPrinter { ReceiptPrinter { place: Place::of(from), paper: if number(from, "paper", 80) == 58 { 58 } else { 80 }, letters: Letters::named(from.str("letters")), is_cut: truth(from, "cut", true), is_drawer: truth(from, "drawer", true) } }
    fn into_map(self) -> J { map([("place", self.place.into_map()), ("paper", count(self.paper)), ("letters", text(self.letters.word())), ("cut", J::Bool(self.is_cut)), ("drawer", J::Bool(self.is_drawer))]) }
}

impl Devices {
    /// The printer of orders a module names: `Кухня`, `Бар`. `None`: the text is an address.
    #[must_use]
    pub fn orders(&self, name: &str) -> Option<Option<&ReceiptPrinter>> {
        match name.trim().to_lowercase().as_str() { "кухня" | "kitchen" => Some(self.kitchen.as_ref()), "бар" | "bar" => Some(self.bar.as_ref()), _ => None }
    }
    /// The settings of a folder; none when nothing was set up yet.
    ///
    /// # Errors
    /// The file is there and cannot be read.
    pub fn load(folder: &Path) -> R<Devices> {
        let path = folder.join("devices.json");
        let told = match std::fs::read_to_string(&path) {
            Ok(told) => told,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Devices::default()),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        let all = J::read(&told).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Devices {
            receipt: all.get("receipt").map(ReceiptPrinter::read),
            kitchen: all.get("kitchen").map(ReceiptPrinter::read),
            bar: all.get("bar").map(ReceiptPrinter::read),
            scanner: all.get("scanner").map(|one| Scanner { place: Place::of(one), end: End::named(one.str("end")) }),
            label: all.get("label").map(|one| LabelPrinter { place: Place::of(one), language: Language::named(one.str("language")), width: number(one, "width", 58).clamp(10, 200), height: number(one, "height", 40).clamp(5, 400), gap: number(one, "gap", 2).min(30), dots: if number(one, "dots", 203) == 300 { 300 } else { 203 } }),
            scales: all.get("scales").map(|one| Scales { place: Place::of(one), talk: Talk::named(one.str("talk")), ask: words(one, "ask"), is_marked: truth(one, "marked", true), prefix: number(one, "prefix", 21).clamp(20, 29) }),
            is_screen: truth(&all, "screen", false),
        })
    }

    /// Those of this computer. A file that cannot be read gives none: the window tells of it.
    #[must_use]
    pub fn here() -> Devices { Devices::load(&crate::agent::home()).unwrap_or_default() }

    /// # Errors
    /// The file cannot be written.
    pub fn save(&self, folder: &Path) -> R<()> {
        let mut all = vec![];
        for (name, printer) in [("receipt", &self.receipt), ("kitchen", &self.kitchen), ("bar", &self.bar)] { if let Some(one) = printer.clone() { all.push((name, one.into_map())) } }
        if let Some(one) = self.scanner.clone() { all.push(("scanner", map([("place", one.place.into_map()), ("end", text(one.end.word()))]))) }
        if let Some(one) = self.label.clone() { all.push(("label", map([("place", one.place.into_map()), ("language", text(one.language.word())), ("width", count(one.width)), ("height", count(one.height)), ("gap", count(one.gap)), ("dots", count(one.dots))]))) }
        if let Some(one) = self.scales.clone() { all.push(("scales", map([("place", one.place.into_map()), ("talk", text(one.talk.word())), ("ask", text(&one.ask)), ("marked", J::Bool(one.is_marked)), ("prefix", count(one.prefix))]))) }
        if self.is_screen { all.push(("screen", J::Bool(true))) }
        let told = J::Map(all.into_iter().map(|(name, value)| (name.to_string(), value)).collect()).text();
        let path = folder.join("devices.json");
        let fail = |error: std::io::Error| format!("{}: {error}", path.display());
        std::fs::create_dir_all(folder).map_err(fail)?;
        // the old file stays whole until the new one is
        let fresh = folder.join("devices.json.new");
        std::fs::write(&fresh, told).and_then(|()| std::fs::rename(&fresh, &path)).map_err(fail)
    }
}

/// The queue of the system an address names.
#[must_use]
pub fn queue(address: &str) -> Option<&str> { QUEUE.iter().find_map(|mark| address.strip_prefix(mark)).map(str::trim) }

/// Sends commands to a printer: through a queue of the system, a port, the network or a file of a device.
///
/// # Errors
/// The printer does not take them.
pub(crate) fn deliver(address: &str, speed: u32, commands: &[u8]) -> R<()> {
    if address.trim().is_empty() { return Err(t!("Принтер не выбран").into()) }
    if let Some(name) = queue(address) { return Spool::default().raw(name, commands) }
    let mut port = Port::printer(address, speed)?;
    port.write(commands)?;
    port.finish();
    Ok(())
}

/// Something that is connected: `about` is what the system calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found { pub link: Link, pub address: String, pub about: String }

/// Printers of USB and ports of this computer.
#[must_use]
pub fn connected() -> Vec<Found> {
    let mut all: Vec<Found> = vec![];
    // a printer without a queue of the system is a file
    #[cfg(target_os = "linux")]
    {
        let mut files: Vec<String> = std::fs::read_dir("/dev/usb").into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with("lp")).collect();
        files.sort();
        all.extend(files.into_iter().map(|name| {
            let told = std::fs::read_to_string(format!("/sys/class/usbmisc/{name}/device/ieee1284_id")).unwrap_or_default();
            let about = told.split(';').find_map(|part| part.strip_prefix("MDL:").or_else(|| part.strip_prefix("MODEL:"))).unwrap_or_default().trim().to_string();
            Found { link: Link::Usb, address: format!("/dev/usb/{name}"), about }
        }));
    }
    all.extend(Spool::default().list().unwrap_or_default().into_iter().map(|one| Found { link: Link::Usb, address: format!("{}{}", QUEUE[0], one.name), about: one.title }));
    all.extend(crate::port::list().into_iter().map(|(address, about)| Found { link: Link::Com, address, about }));
    all
}

/// Printers of the local network: every address of it is asked for the port of printers at once.
#[must_use]
pub fn in_network() -> Vec<Found> {
    // no bytes are sent: the system only says which of its addresses it would use
    let own = UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("192.0.2.1:9").and_then(|()| socket.local_addr()));
    let Ok(SocketAddr::V4(own)) = own else { return vec![] };
    if !own.ip().is_private() { return vec![] }
    let [first, second, third, last] = own.ip().octets();
    let asked: Vec<_> = (1..=254_u8).filter(|end| *end != last).map(|end| std::thread::spawn(move || {
        let address = SocketAddr::new(IpAddr::from([first, second, third, end]), PRINT_PORT);
        TcpStream::connect_timeout(&address, Duration::from_millis(700)).ok().map(|_| Found { link: Link::Net, address: address.to_string(), about: String::new() })
    })).collect();
    asked.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
}

/// `192.168.1.40` is enough: the port of printers is known.
#[must_use]
pub fn with_port(address: &str) -> String {
    let address = address.trim();
    if address.is_empty() || address.contains([':', '/', '\\']) { address.into() } else { format!("{address}:{PRINT_PORT}") }
}

impl Place {
    /// The address as `deliver` and ports take it.
    #[must_use]
    pub fn target(&self) -> String { if self.link == Link::Net { with_port(&self.address) } else { self.address.clone() } }
}

impl ReceiptPrinter {
    /// A receipt that shows whether letters, the width and the knife are right.
    ///
    /// # Errors
    /// Why the printer did not take it.
    pub fn try_out(&self) -> R<()> { crate::receipt::sample(self)?.send() }
}

/// Reads a scanner on a port until it is dropped; a cable that was out is found again.
pub struct Listener { stop: std::sync::Arc<std::sync::atomic::AtomicBool>, state: std::sync::Arc<std::sync::Mutex<R<bool>>> }
impl Drop for Listener { fn drop(&mut self) { self.stop.store(true, std::sync::atomic::Ordering::Relaxed) } }
impl Listener {
    #[must_use]
    pub fn new(place: &Place, tell: impl Fn(String) + Send + 'static) -> Listener {
        use std::sync::atomic::Ordering;
        let listener = Listener { stop: Default::default(), state: std::sync::Arc::new(std::sync::Mutex::new(Ok(false))) };
        let (stop, state, name, speed) = (listener.stop.clone(), listener.state.clone(), place.target(), place.speed);
        std::thread::spawn(move || {
            let set = |now: R<bool>| if let Ok(mut state) = state.lock() { *state = now };
            while !stop.load(Ordering::Relaxed) {
                match Port::device(&name, speed, Code::Utf8Bare) {
                    Ok(mut port) => {
                        set(Ok(true));
                        while !stop.load(Ordering::Relaxed) {
                            match port.next_line(Duration::from_millis(100)) { Ok(None) => {} Ok(Some(code)) => tell(code), Err(error) => { set(Err(error)); break } }
                        }
                    }
                    Err(error) => set(Err(error)),
                }
                for _ in 0..20 { if stop.load(Ordering::Relaxed) { return } std::thread::sleep(Duration::from_millis(100)) }
            }
        });
        listener
    }
    /// `Ok(false)`: it is not known yet.
    pub fn state(&self) -> R<bool> { self.state.lock().map_or(Ok(false), |state| state.clone()) }
}

#[cfg(test)]
#[path = "devices_tests.rs"]
mod tests;
