//! Tests of the commands for printers of labels.
use super::*;

fn label(language: Language) -> Label { Label::new(LabelPrinter { language, width: 40, height: 30, ..LabelPrinter::default() }) }

#[test]
fn each_language_has_its_commands() {
    // 40 mm are 320 dots, 30 mm are 240
    let row = 40;
    let mut tspl = label(Language::Tspl);
    tspl.dots[0] = 0x80;
    let commands = tspl.commands(3).unwrap();
    let head = b"SIZE 40 mm,30 mm\r\nGAP 2 mm,0 mm\r\nDIRECTION 1\r\nCLS\r\nBITMAP 0,0,40,240,0,";
    assert!(commands.starts_with(head), "the size stands before the dots");
    assert_eq!(&commands[head.len()..head.len() + 2], [0x7F, 0xFF], "black is 0 in TSPL");
    assert!(commands.ends_with(b"\r\nPRINT 1,3\r\n") && commands.len() == head.len() + row * 240 + 13, "three labels");

    let mut zpl = label(Language::Zpl);
    zpl.dots[0] = 0x80;
    let commands = String::from_utf8(zpl.commands(1).unwrap()).unwrap();
    assert!(commands.starts_with("^XA^PW320^LL240^LH0,0^FO0,0^GFA,9600,9600,40,8000"), "black is 1 in ZPL");
    assert!(commands.ends_with("^FS^PQ1^XZ\r\n"), "the label is closed");

    let commands = label(Language::Epl).commands(2).unwrap();
    let head = b"\r\nN\r\nq320\r\nQ240,16\r\nGW0,0,40,240,";
    assert!(commands.starts_with(head) && commands[head.len()..head.len() + row * 240].iter().all(|byte| *byte == 0xFF), "an empty label is white");
    assert!(commands.ends_with(b"\r\nP2\r\n"), "two labels");
}

#[test]
fn sample_fits_on_each_size() {
    for (width, height) in [(58, 40), (40, 30), (30, 20)] {
        for dots in [203, 300] {
            let label = sample(&LabelPrinter { width, height, dots, ..LabelPrinter::default() }).unwrap();
            let ink: u32 = label.dots.iter().map(|byte| byte.count_ones()).sum();
            assert!(!label.is_too_long && ink > 1000, "{width}×{height} at {dots}: {} of {}, ink {ink}", label.below, label.high);
        }
    }
}

#[test]
fn too_much_is_told() {
    let mut label = label(Language::Zpl);
    (0..20).for_each(|_| label.text("строка", false, 1));
    assert!(label.commands(1).is_err(), "the end of the text would be lost");
    label.begin();
    assert!(label.commands(1).is_ok(), "a new label begins clean");
}
