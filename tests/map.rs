//! The map: codes and names, places inside areas, triangles, the window on the world, a field of a form and what it remembers, detailed maps of files.
use registr::form::form;
use registr::interp::Interp;
use registr::map::{degrees, place, step, steps, thin, triangles, world, Level, Show, View, COUNTRY, DISTRICT, REGION};
use registr::map_field::detail;
use registr::objects::Obj;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn code(kind: u8, lon: f64, lat: f64) -> String { let (x, y) = place(lon, lat); world().at(kind, x, y).map_or(String::new(), |k| world().area(k).code.to_string()) }
#[test]
fn codes_names_and_known_places() {
    let w = world();
    let count = |k: u8| w.areas.iter().filter(|a| a.kind == k).count();
    println!("countries {}, regions {}, districts {}, cities {}, {} KB", count(COUNTRY), count(REGION), count(DISTRICT), w.cities.len(), w.bytes() / 1024);
    assert_eq!(count(DISTRICT), 199);
    let uz = w.by_code("uz").unwrap();
    assert_eq!((w.kids(uz).len(), w.area(uz).kind), (14, COUNTRY));
    let s = w.by_code("UZ-SA").unwrap();
    assert_eq!((w.name(s, "uz"), w.area(s).parent), ("Samarqand viloyati", Some(uz)));
    assert!(w.within(w.by_code("UZ-SA-urgut").unwrap(), uz) && !w.within(uz, s));
    assert!(w.areas.iter().filter(|a| a.kind == DISTRICT).all(|a| a.parent.is_some()));
    // without an Uzbek name comes the Russian one
    let msk = w.by_code("RU-MOW").unwrap();
    assert_eq!(w.name(msk, "uz"), w.name(msk, "ru"));
    assert_eq!([code(REGION, 69.24, 41.30), code(REGION, 66.97, 39.65), code(REGION, 37.62, 55.75), code(COUNTRY, 37.62, 55.75), code(COUNTRY, 2.35, 48.85)], ["UZ-TK", "UZ-SA", "RU-MOW", "RU", "FR"]);
    // Lesotho is a hole in South Africa; the ocean is nobody's; Chukotka beyond the line of dates is Russia
    assert_eq!([code(COUNTRY, 28.2, -29.6), code(COUNTRY, -30.0, 30.0), code(COUNTRY, -175.0, 67.0), code(COUNTRY, 185.0, 67.0)], ["LS", "", "RU", "RU"]);
    // the codes of the city and of the region around it stand right in the file itself
    assert_eq!([w.name(msk, "ru"), w.name(w.by_code("RU-MOS").unwrap(), "ru")], ["Москва", "Московская область"]);
    let (lon, lat) = { let p = place(66.97, 39.65); degrees(p.0, p.1) };
    assert!((lon - 66.97).abs() < 1e-9 && (lat - 39.65).abs() < 1e-9);
    // Russia is one piece for the window, not the whole width of the world
    let b = w.area(w.by_code("RU").unwrap()).main;
    assert!(b[2] > 1.0 && b[2] - b[0] < 0.6, "{b:?}");
}
#[test]
fn cities_are_named_in_three_languages() {
    let w = world();
    let city = |en: &str| { let c = w.cities.iter().find(|c| c.name("en") == en).unwrap(); [c.name("uz"), c.name("ru")] };
    assert_eq!([city("Tashkent"), city("Shahrisabz"), city("Khujayli")], [["Toşkent", "Ташкент"], ["Şahrisabz", "Шахрисабз"], ["Xöjayli", "Ходжейли"]]);
    assert_eq!([city("Bishkek"), city("Paris"), city("Nur-Sultan")], [["Bişkek", "Бишкек"], ["Parij", "Париж"], ["Ostona", "Астана"]]);
    // no Uzbek name: the Russian one; no sure Russian one either: the English one
    assert_eq!([city("Colonia del Sacramento"), city("Buzmeyin")], [["Колония-дель-Сакраменто"; 2], ["Buzmeyin"; 2]]);
    assert_eq!(w.cities.iter().filter(|c| c.name("ru") == c.name("en")).count(), 13);
    // every city of Uzbekistan has its own name in the new alphabet
    let (uz, all) = (w.by_code("UZ").unwrap(), w.cities.iter());
    let own: Vec<_> = all.filter(|c| w.holds(uz, c.at[0] as f64, c.at[1] as f64)).collect();
    assert!(own.len() > 25 && own.iter().all(|c| { let n = c.name("uz"); n.is_ascii() || n.chars().all(|c| c.is_ascii() || "ŞşÇçÖöĞğ".contains(c)) }), "{:?}", own.iter().map(|c| c.name("uz")).collect::<Vec<_>>());
}
fn size(p: &[[f32; 2]]) -> f64 { ((0..p.len()).map(|k| { let (a, b) = (p[k], p[(k + 1) % p.len()]); a[0] as f64 * b[1] as f64 - b[0] as f64 * a[1] as f64 }).sum::<f64>() / 2.0).abs() }
#[test]
fn every_area_is_filled_and_has_a_place_for_its_name() {
    let w = world();
    let (mut wrong, mut outside) = (vec![], vec![]);
    for k in 0..w.areas.len() as u32 {
        let all = w.drawn(k, 20);
        let (whole, cut) = all.iter().map(|p| (size(&p.rings[0]), p.fill.iter().map(|t| size(&t.map(|n| p.rings[0][n as usize]))).sum::<f64>())).fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
        assert!(all.iter().any(|p| !p.fill.is_empty()), "{}", w.area(k).code);
        if (whole - cut).abs() > whole * 0.02 { wrong.push(format!("{} {whole:e} {cut:e}", w.area(k).code)) }
        let (p, wide) = w.label(k);
        if wide <= 0.0 || !w.holds(k, p[0] as f64, p[1] as f64) { outside.push(w.area(k).code.clone()) }
    }
    // lines of some atolls cross themselves in the source
    assert!(wrong.len() < 9, "{} {wrong:?}", wrong.len());
    assert!(outside.len() < 5, "{} {outside:?}", outside.len());
    // a letter П: the middle is empty
    let p = [[0.0, 0.0], [3.0, 0.0], [3.0, 3.0], [2.0, 3.0], [2.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]];
    assert_eq!(triangles(&p).iter().map(|t| size(&t.map(|n| p[n as usize]))).sum::<f64>(), 7.0);
    assert!(thin(&[[0.5, 0.5], [0.50001, 0.5], [0.6, 0.5], [0.6, 0.6]], 2).len() == 3);
}
#[test]
fn the_window_moves_and_parts_come_nearer() {
    let w = world();
    let v = View::whole(900.0, 440.0);
    let show = Show { level: Level::Auto, area: None, deepest: DISTRICT };
    let codes = |v: &View, s: &Show| w.seen(v, s).0.iter().filter(|x| !x.muted).map(|x| w.area(x.id).code.to_string()).collect::<Vec<_>>();
    assert!(codes(&v, &show).iter().all(|c| !c.contains('-')));
    let (uz, sa) = (w.by_code("UZ").unwrap(), w.by_code("UZ-SA").unwrap());
    let near = View::fit(w.area(uz).main, 900.0, 440.0);
    assert!(codes(&near, &show).contains(&"UZ-SA".to_string()));
    assert!(codes(&View::fit(w.area(sa).main, 900.0, 440.0), &show).contains(&"UZ-SA-urgut".to_string()));
    // one area alone: its parts and nothing else to press
    assert_eq!(codes(&near, &Show { area: Some(uz), deepest: REGION, ..show }).len(), 14);
    assert!(codes(&near, &Show { area: Some(uz), level: Level::Districts, ..show }).len() > 190);
    // the place under the pointer stays
    let (a, b) = (near.back(200.0, 100.0), near.zoomed(2.0, 200.0, 100.0).back(200.0, 100.0));
    assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    let p = place(66.97, 39.65);
    let q = near.point(p.0, p.1);
    assert_eq!(w.hit(&w.seen(&near, &show).0, &near, q.0, q.1), Some(sa));
    // both sides of the line of dates are seen at once
    let edge = View { x: 0.999, y: 0.3, scale: 4000.0, w: 900.0, h: 440.0 }.kept();
    assert_eq!(edge.shifts(), [0.0, 1.0]);
    assert!(near.pan(1e9, -1e9).y <= 1.0 && near.zoomed(0.0, 0.0, 0.0).scale > 0.0);
    let s = steps(&[9.0, 12.0, 18.0, 25.0, 31.0, 44.0, 52.0, 61.0, 74.0, 187.0]);
    assert!(s.len() == 4 && step(&s, 9.0) == 0 && step(&s, 187.0) == 4, "{s:?}");
    assert!(steps(&[5.0]).is_empty() && steps(&[]).is_empty());
}

struct Base(PathBuf);
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const FORM: &str = include_str!("map/Form.xml");
const MODULE: &str = include_str!("map/Module.bsl");
#[test]
fn a_field_shows_values_and_remembers_the_choice() {
    let dir = std::env::temp_dir().join(format!("registr-map-{}", std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), &dir);
    let f = dir.join("CommonForms/Карта/Ext");
    std::fs::create_dir_all(f.join("Form")).unwrap();
    std::fs::write(f.join("Form.xml"), FORM).unwrap();
    std::fs::write(f.join("Form/Module.bsl"), MODULE).unwrap();
    std::env::set_var("REGISTR_CACHE", dir.join("cache"));
    let b = Base(dir);
    let i = Interp::open(&b.0, ":memory:").unwrap();
    let open = || i.create_form("ОбщаяФорма.Карта", &Value::Undefined).unwrap().unwrap();
    let said = |f: &Rc<Obj>| i.text(&i.path_value(f, "сказано").unwrap()).unwrap();
    let codes = |f: &Rc<Obj>, k: usize| i.map_shown(f, k).chosen.iter().map(|k| world().area(*k).code.to_string()).collect::<Vec<_>>().join(" ");
    let f = open();
    let k = form(&f).items.borrow().iter().position(|x| x.name == "Карта").unwrap();
    assert!(i.is_map(&f, k));
    let s = i.map_shown(&f, k);
    let (sa, tk, uz) = (world().by_code("UZ-SA").unwrap(), world().by_code("UZ-TK").unwrap(), world().by_code("UZ").unwrap());
    // a code that is not on the map is left out
    assert_eq!((s.values.len(), s.value(sa), s.area, s.level, s.labels), (3, Some(74.0), Some(uz), Level::Auto, true));
    assert_eq!(s.value(uz), Some(74.0 + 187.0 + 9.0));
    assert!(i.map_seen(&f, k).is_none());
    i.press_area(&f, k, sa, false).unwrap();
    assert_eq!((codes(&f, k), said(&f)), ("UZ-SA".into(), "UZ-SA изменено".into()));
    i.press_area(&f, k, tk, true).unwrap();
    assert_eq!(codes(&f, k), "UZ-SA UZ-TK");
    // the module does not let this one be chosen
    i.press_area(&f, k, world().by_code("UZ-XO").unwrap(), false).unwrap();
    assert_eq!(codes(&f, k), "UZ-SA UZ-TK");
    i.keep_map(&f, k, Some((0.7, 0.38, 25.5))).unwrap();
    let g = open();
    assert_eq!((codes(&g, k), i.map_seen(&g, k)), ("UZ-SA UZ-TK".into(), Some((0.7, 0.38, 25.5))));
    // one more press on the only one takes it away
    i.press_area(&g, k, sa, false).unwrap();
    i.press_area(&g, k, sa, false).unwrap();
    assert_eq!(codes(&g, k), "");

    // ---- a detailed map from a file
    let text = r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"name":"Регистан"},"geometry":{"type":"Point","coordinates":[66.975,39.655]}},{"type":"Feature","properties":{"name":"Канал"},"geometry":{"type":"LineString","coordinates":[[66.9,39.6],[67.0,39.7,5]]}}]}"#;
    let file = b.0.join("карта.geojson");
    std::fs::write(&file, text).unwrap();
    assert!(detail(sa).is_none());
    let load = |code: &str, from: &str, sum: &str| i.call_method(&Value::Obj(g.clone()), "Загрузить", vec![Value::str(code), Value::str(from), Value::str(sum)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string());
    assert_eq!(load("UZ-SA", &file.to_string_lossy(), "").unwrap(), "3");
    assert_eq!(detail(sa).unwrap().names.len(), 2);
    assert!(b.0.join("cache/maps/UZ-SA.geojson").is_file());
    assert!(load("UZ-SA", &file.to_string_lossy(), &"0".repeat(64)).unwrap_err().contains("SHA-256"));
    assert!(load("UZ-SA", "https://example.ru/map.geojson", "").unwrap_err().contains("SHA-256"));
    assert!(load("../UZ", &file.to_string_lossy(), "").unwrap_err().contains("../UZ"));
    std::fs::write(&file, r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[4000,39]}}]}"#).unwrap();
    assert!(load("UZ-SA", &file.to_string_lossy(), "").is_err());
}
#[test]
#[ignore = "times, run by hand with --release"]
fn how_long_it_takes() {
    let t = std::time::Instant::now();
    let w = world();
    println!("read {:?}", t.elapsed());
    let uz = w.by_code("UZ").unwrap();
    for (name, v, s) in [("world", View::whole(900.0, 440.0), Show { level: Level::Auto, area: None, deepest: DISTRICT }), ("world by regions", View::whole(900.0, 440.0), Show { level: Level::Regions, area: None, deepest: DISTRICT }), ("Uzbekistan", View::fit(w.area(uz).main, 900.0, 440.0), Show { level: Level::Auto, area: Some(uz), deepest: REGION }), ("its districts", View::fit(w.area(uz).main, 900.0, 440.0), Show { level: Level::Districts, area: Some(uz), deepest: DISTRICT })] {
        for n in 0..3 {
            let t = std::time::Instant::now();
            let (a, _) = w.seen(&v, &s);
            let parts: Vec<_> = a.iter().map(|x| w.drawn(x.id, v.detail())).collect();
            for x in &a { w.label(x.id); }
            let hit = w.hit(&a, &v, 450.0, 220.0);
            println!("{name}, {n}: {:?}, {} areas, {} points, {:?}", t.elapsed(), a.len(), parts.iter().flat_map(|p| p.iter()).flat_map(|p| p.rings.iter()).map(Vec::len).sum::<usize>(), hit.map(|k| &*w.area(k).code));
        }
    }
}
