//! Tests of the settings of devices.
use super::*;

struct Folder(std::path::PathBuf);
impl Folder {
    fn new(name: &str) -> Folder { let path = std::env::temp_dir().join(format!("registr-devices-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&path); Folder(path) }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

#[test]
fn settings_come_back_as_they_were() {
    let folder = Folder::new("back");
    assert_eq!(Devices::load(&folder.0), Ok(Devices::default()), "no file means no devices");
    let all = Devices {
        receipt: Some(ReceiptPrinter { place: Place { link: Link::Net, address: "192.0.2.10".into(), speed: 9600 }, paper: 58, letters: Letters::Windows, is_cut: false, is_drawer: false }),
        kitchen: Some(ReceiptPrinter { place: Place { link: Link::Net, address: "192.0.2.11".into(), speed: 9600 }, paper: 80, letters: Letters::Windows, is_cut: true, is_drawer: false }),
        bar: None,
        scanner: Some(Scanner { place: Place { link: Link::Com, address: "COM4".into(), speed: 115_200 }, end: End::Pause }),
        label: Some(LabelPrinter { language: Language::Epl, width: 30, height: 20, gap: 3, dots: 300, ..LabelPrinter::default() }),
        scales: Some(Scales { talk: Talk::Cas, ask: "W".into(), is_marked: false, prefix: 27, ..Scales::default() }),
        is_screen: true,
    };
    all.save(&folder.0).unwrap();
    assert_eq!(Devices::load(&folder.0), Ok(all), "every setting is in the file");
    Devices::default().save(&folder.0).unwrap();
    assert_eq!(Devices::load(&folder.0), Ok(Devices::default()), "a removed device does not return");
}

#[test]
fn broken_file_is_told() {
    let folder = Folder::new("broken");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("devices.json"), "{\"receipt\":").unwrap();
    assert!(Devices::load(&folder.0).is_err_and(|error| error.contains("devices.json")), "the message names the file");
}

#[test]
fn addresses_are_completed() {
    assert_eq!(with_port(" 192.0.2.10 "), "192.0.2.10:9100", "the port of printers is known");
    assert_eq!(with_port("192.0.2.10:4001"), "192.0.2.10:4001", "a said port stays");
    assert_eq!(queue("printer:XP-80 C"), Some("XP-80 C"), "a queue of the system");
    assert_eq!(queue("/dev/usb/lp0"), None, "a file is no queue");
}

#[test]
fn listener_hears_and_ends() {
    use std::io::Write;
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (send, heard) = std::sync::mpsc::channel();
    let place = Place { link: Link::Net, address: server.local_addr().unwrap().to_string(), speed: 9600 };
    let listener = Listener::new(&place, move |code| { let _ = send.send(code); });
    let (mut scanner, _) = server.accept().unwrap();
    scanner.write_all(b"4780012345677\r\n").unwrap();
    assert_eq!(heard.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("4780012345677"), "a line is a code");
    assert_eq!(listener.state(), Ok(true), "the scanner is on");
    // the cable is out and in again
    drop(scanner);
    let (mut scanner, _) = server.accept().unwrap();
    scanner.write_all(b"12345670\r").unwrap();
    assert_eq!(heard.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("12345670"), "it was found again");
    drop(listener);
    assert!(heard.recv_timeout(Duration::from_secs(5)).is_err(), "nobody listens any more");
}
