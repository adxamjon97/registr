//! The studio tells the program that modules are new. Alone in its file: it sets a variable of the whole process.
use registr::debug::{Event, Stops, Studio, VAR};
use std::time::Duration;

#[test]
fn new_texts_are_told_to_the_program_and_it_says_what_was_open() {
    let studio = Studio::listen(Stops::default(), || {}).unwrap();
    let address = studio.address();
    let program = std::thread::spawn(move || {
        std::env::set_var(VAR, address);
        let interp = registr::interp::Interp::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cfg")), ":memory:").unwrap();
        std::env::remove_var(VAR);
        // a window that rests is woken, it does not ask again and again
        let (sender, told) = std::sync::mpsc::channel();
        interp.on_new_texts(move || { let _ = sender.send(()); });
        told.recv_timeout(Duration::from_secs(10)).expect("nothing is told");
        assert!(interp.has_new_texts());
        interp.begins_anew(&["Али".into(), "*e1cib/list/Справочник.Товары".into()]);
    });
    let mut told = None;
    while told.is_none() {
        studio.renew();
        match studio.events.recv_timeout(Duration::from_millis(50)) { Ok(Event::Renewed(open)) => told = Some(open), Ok(Event::Closed) => break, _ => {} }
    }
    assert_eq!(told.unwrap(), ["Али", "*e1cib/list/Справочник.Товары"]);
    program.join().unwrap();
}
