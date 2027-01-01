//! The texts of a configuration follow the language of the window. One test in a program of its own: the language is that of the whole program.
use registr::{interp::Interp, tr};
use std::path::Path;

fn title(base: &Interp, name: &str) -> String { base.cfg.objects.iter().find(|object| object.name == name).expect(name).synonym.clone() }

#[test]
fn a_configuration_speaks_the_language_of_its_window() {
    let root = Path::new("examples/biznes");
    let without_window = Interp::open(root, ":memory:").unwrap();
    assert_eq!(title(&without_window, "ЗаказПокупателя"), "Заказ покупателя", "the main language without a window");

    tr::set("uz");
    let mut base = Interp::open(root, ":memory:").unwrap();
    assert_eq!((base.lang().as_str(), title(&base, "ЗаказПокупателя").as_str()), ("uz", "Mijoz buyurtmasi"), "the window speaks Uzbek");

    tr::set("ru");
    base.speak_again().unwrap();
    assert_eq!((base.lang().as_str(), title(&base, "ЗаказПокупателя").as_str()), ("ru", "Заказ покупателя"), "back to the main language");

    tr::set("en");
    base.speak_again().unwrap();
    assert_eq!(title(&base, "ЗаказПокупателя"), "Customer order", "and to English");
}
