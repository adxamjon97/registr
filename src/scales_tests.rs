//! Tests of weights.
use super::*;
use crate::devices::{Link, Place};
use std::io::{Read, Write};
use std::net::TcpListener;

fn kilograms(line: &str) -> Option<(String, bool)> { weight(line).map(|found| (found.kilograms.to_string(), found.is_still)) }

#[test]
fn lines_of_scales_are_read() {
    let cases = [
        ("ST,GS,+  1.245kg", "1.245", true), ("US,NT,+ 0.300 kg", "0.3", false), ("  1245 g", "1.245", true), ("1.250 kg", "1.25", true),
        ("S  0,520 kg", "0.52", true), ("ST,GS,-  0.015kg", "-0.015", true), ("0.75", "0.75", true),
    ];
    for (line, want, is_still) in cases { assert_eq!(kilograms(line), Some((want.into(), is_still)), "{line}") }
    assert_eq!(kilograms("OL"), None, "no number, no weight");
}

fn answer(state: u8, body: &[u8]) -> Vec<u8> {
    let mut all = vec![0x01, STX, state];
    all.extend(body);
    all.push(all[2..].iter().fold(0, |sum, byte| sum ^ byte));
    all.extend([ETX, 0x04]);
    all
}

#[test]
fn answer_of_cas_is_checked() {
    assert_eq!(cas(&answer(b'S', b"  1.245kg")), Some(Weight { kilograms: Decimal::new(1245, 3), is_still: true }), "the usual answer");
    assert_eq!(cas(&answer(b'U', b"- 0.500kg")), Some(Weight { kilograms: Decimal::new(-5, 1), is_still: false }), "the plate moves");
    let mut broken = answer(b'S', b"  1.245kg");
    broken[6] = b'9';
    assert_eq!(cas(&broken), None, "the sum does not agree");
}

#[test]
fn codes_of_labels_hold_a_weight() {
    assert_eq!(marked("2100123012459", 21), Some(("00123".into(), Decimal::new(1245, 3))), "1,245 kg of the goods 123");
    assert_eq!(marked("2100123012455", 21), None, "the check digit is wrong");
    assert_eq!(marked("2100123012459", 22), None, "another prefix");
    assert_eq!(marked("4780012345677", 21), None, "a usual code");
}

#[test]
fn scales_are_asked_until_the_plate_stands() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap().to_string();
    let device = std::thread::spawn(move || {
        let (mut link, _) = server.accept().unwrap();
        for state in [b'U', b'S'] {
            let mut byte = [0];
            link.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [ENQ], "a question");
            link.write_all(&[ACK]).unwrap();
            link.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [DC1], "the weight is wanted");
            link.write_all(&answer(state, b"  0.750kg")).unwrap();
        }
    });
    let set = Scales { place: Place { link: Link::Net, address, speed: 9600 }, talk: Talk::Cas, ..Scales::default() };
    assert_eq!(set.weigh().map(|found| found.kilograms), Ok(Decimal::new(75, 2)), "the second answer stands still");
    device.join().unwrap();
}
