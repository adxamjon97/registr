//! A template of a printed document is changed as in the configurator, and what is not touched stays to the byte.
use registr::meta::{self, Config};
use registr::sheet::{self, Align, Area, Data, Fill, Font};
use registr::sheet_draft::{Axis, Change, Draft, create, typed};
use std::path::{Path, PathBuf};

struct Copy { folder: PathBuf, config: std::sync::Arc<Config> }
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.folder); } }
impl Copy {
    /// The delivery note of the example, in a folder that goes away.
    fn of(name: &str) -> (Copy, Draft, String) {
        let example = Path::new("examples/savdo");
        let folder = std::env::temp_dir().join(format!("registr-sheet-draft-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = std::fs::read_to_string(example.join("Documents/Реализация/Templates/Накладная/Ext/Template.xml")).unwrap();
        std::fs::write(folder.join("Template.xml"), &text).unwrap();
        let draft = Draft::open(&folder.join("Template.xml"), "ru").unwrap();
        (Copy { folder, config: std::sync::Arc::new(meta::load(example).unwrap()) }, draft, text)
    }
    fn seen(&self, draft: &Draft) -> Data { sheet::read_text(&self.config, draft.path(), draft.text()).unwrap() }
}
fn said(data: &Data, row: usize, column: usize) -> (String, String, Fill) { data.rows[row].cells.get(&column).map(|cell| (cell.text.clone(), cell.param.clone(), cell.fill)).unwrap_or_default() }
fn area(data: &Data, name: &str) -> Area { data.names.iter().find(|named| named.0 == name).unwrap_or_else(|| panic!("no area {name}")).1 }

#[test]
fn a_cell_gets_a_text_or_a_parameter() {
    let (copy, mut draft, was) = Copy::of("say");
    draft.say(1, 3, "Договор <1> & [Номер]").unwrap();
    draft.ask(1, 1, "Договор").unwrap();
    draft.say(7, 2, "просто").unwrap();
    let data = copy.seen(&draft);
    assert_eq!(said(&data, 1, 3), ("Договор <1> & [Номер]".into(), String::new(), Fill::Template), "a text with a name in it");
    assert_eq!(said(&data, 1, 1), (String::new(), "Договор".into(), Fill::Param), "a parameter in an empty row");
    assert_eq!(said(&data, 7, 2), ("просто".into(), String::new(), Fill::Text), "a parameter becomes a text");
    assert_eq!(said(&data, 7, 3).1, "Единица", "its neighbour stays");
    assert!(data.rows[7].cells.get(&2).unwrap().style.border.iter().all(|line| *line == Some(1)), "the frame stays");
    assert!(draft.ask(1, 1, "два слова").is_err(), "a name has no spaces");
    while draft.back(false) {}
    assert_eq!(draft.text(), was, "all is undone to the byte");
    assert!(draft.back(true) && draft.changed(), "and goes forward again");
    assert_eq!((typed("<Товар>"), typed("a < b")), ((Fill::Param, "Товар"), (Fill::Text, "a < b")));
}

#[test]
fn only_the_look_of_the_chosen_cells_changes() {
    let (copy, mut draft, _) = Copy::of("paint");
    let plain = copy.seen(&draft).rows[8].cells.get(&6).unwrap().style.clone();
    draft.paint([7, 5, 7, 6], |_, _| Change::Font(Font { size: 11.0, italic: true, ..Font::default() })).unwrap();
    draft.paint([7, 5, 7, 6], |_, _| Change::Across(Align::Center)).unwrap();
    draft.paint([7, 6, 7, 6], |_, _| Change::Lines([None, Some(false), None, None])).unwrap();
    draft.paint([1, 1, 1, 1], |_, _| Change::Back(Some([255, 240, 0]))).unwrap();
    let count = draft.text().matches("<format>").count();
    draft.paint([1, 2, 1, 2], |_, _| Change::Back(Some([255, 240, 0]))).unwrap();
    assert_eq!(draft.text().matches("<format>").count(), count, "an equal look is written once");
    let data = copy.seen(&draft);
    let style = |row: usize, column: usize| data.rows[row].cells.get(&column).unwrap().style.clone();
    assert_eq!((style(7, 5).font.as_ref().unwrap().size, style(7, 5).across), (11.0, Some(Align::Center)));
    assert_eq!(style(7, 6).border, [Some(1), None, Some(1), Some(1)], "one line goes, three stay");
    assert_eq!((style(7, 5).format.as_str(), style(7, 5).border), ("ЧДЦ=2", [Some(1); 4]), "what is not asked stays");
    assert_eq!(style(1, 1).back, Some([255, 240, 0]));
    assert_eq!(*style(8, 6), *plain, "a cell that had the same look stays");
    draft.paint([7, 6, 7, 6], |_, _| Change::Lines([Some(true); 4])).unwrap();
    assert_eq!(copy.seen(&draft).rows[7].cells.get(&6).unwrap().style.border, [Some(1); 4]);
}

#[test]
fn rows_and_columns_come_and_go_with_names_and_joined_cells() {
    let (copy, mut draft, was) = Copy::of("rows");
    draft.insert(Axis::Rows, 7, 2).unwrap();
    let data = copy.seen(&draft);
    assert_eq!((data.rows.len(), area(&data, "Шапка").rows, area(&data, "Строка").rows, area(&data, "Подвал").rows), (14, Some((0, 6)), Some((9, 9)), Some((10, 13))));
    assert_eq!((said(&data, 9, 2).1.as_str(), data.rows[11].cells.get(&1).unwrap().span), ("Товар", (5, 0)));
    draft.remove(Axis::Rows, 7, 8).unwrap();
    assert_eq!(draft.text(), was, "there and back is the same file");
    draft.insert(Axis::Columns, 3, 1).unwrap();
    let data = copy.seen(&draft);
    assert_eq!((said(&data, 7, 4).1.as_str(), said(&data, 7, 3).1.as_str(), data.rows[0].cells.get(&1).unwrap().span), ("Единица", "", (6, 0)), "a joined cell grows");
    draft.remove(Axis::Columns, 3, 4).unwrap();
    let data = copy.seen(&draft);
    assert_eq!((said(&data, 7, 3).1.as_str(), data.rows[0].cells.get(&1).unwrap().span, data.rows[7].cols.len()), ("Количество", (4, 0), 6));
    draft.remove(Axis::Rows, 7, 7).unwrap();
    let data = copy.seen(&draft);
    assert!(!data.names.iter().any(|named| named.0 == "Строка"), "a name goes with its only row");
    assert!(draft.remove(Axis::Rows, 0, 10).is_err(), "something stays");
    draft.set_width(2, 2, Some(300)).unwrap();
    draft.set_height(0, 0, Some(40)).unwrap();
    let data = copy.seen(&draft);
    assert_eq!((data.rows[0].cols[2], data.rows[0].cols[1], data.rows[0].height, data.rows[1].height), (300.0, 40.0, Some(40.0), None));
}

#[test]
fn cells_are_joined_and_areas_have_names() {
    let (copy, mut draft, _) = Copy::of("join");
    draft.merge([10, 1, 11, 3]).unwrap();
    assert_eq!(copy.seen(&draft).rows[10].cells.get(&1).unwrap().span, (2, 1));
    draft.split([11, 2, 11, 2]).unwrap();
    assert_eq!(copy.seen(&draft).rows[10].cells.get(&1).unwrap().span, (0, 0));
    assert!(draft.merge([1, 1, 1, 1]).is_err(), "one cell is one already");
    draft.name_area("Итоги", Area { rows: Some((8, 8)), cols: None }).unwrap();
    draft.name_area("Подпись", Area { rows: Some((11, 11)), cols: Some((1, 3)) }).unwrap();
    draft.name_area("подвал", Area { rows: Some((9, 11)), cols: None }).unwrap();
    draft.rename_area("Строка", "СтрокаТовара").unwrap();
    assert!(draft.rename_area("Итоги", "Шапка").is_err(), "the name is taken");
    draft.forget_area("Шапка").unwrap();
    let data = copy.seen(&draft);
    let names: Vec<&str> = data.names.iter().map(|named| named.0.as_str()).collect();
    assert_eq!(names, ["СтрокаТовара", "Подвал", "Итоги", "Подпись"]);
    assert_eq!((area(&data, "Подвал").rows, area(&data, "Подпись").cols), (Some((9, 11)), Some((1, 3))));
}

#[test]
fn a_picture_stands_over_cells() {
    let (copy, mut draft, was) = Copy::of("picture");
    let image = registr::picture::to_png(2, 2, &[200; 12]);
    let name = draft.put_picture([0, 5, 1, 6], &image).unwrap();
    let data = copy.seen(&draft);
    assert_eq!((data.pictures.len(), data.pictures[0].name.as_str(), data.pictures[0].rows, data.pictures[0].cols, data.pictures[0].seen()), (1, name.as_str(), (0, 2), (5, 7), true));
    draft.remove_picture(&name).unwrap();
    assert!(copy.seen(&draft).pictures.is_empty() && !draft.text().contains("<picture>"));
    assert!(draft.put_picture([0, 0, 0, 0], b"text").is_err());
    while draft.back(false) {}
    assert_eq!(draft.text(), was);
}

#[test]
fn a_new_template_is_a_part_of_its_document() {
    let folder = std::env::temp_dir().join(format!("registr-sheet-draft-new-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("Documents")).unwrap();
    for file in ["Configuration.xml", "Documents/Реализация.xml"] { std::fs::copy(Path::new("examples/savdo").join(file), folder.join(file)).unwrap(); }
    let copy = Copy { folder: folder.clone(), config: std::sync::Arc::new(meta::load(Path::new("examples/savdo")).unwrap()) };
    let owner = folder.join("Documents/Реализация.xml");
    let path = create(&folder, Some(&owner), "Акт", "Акт сверки", "ru").unwrap();
    assert!(create(&folder, Some(&owner), "Акт", "", "ru").is_err(), "it is there already");
    assert!(std::fs::read_to_string(&owner).unwrap().contains("<Template>Акт</Template>"));
    let mut draft = Draft::open(&path, "ru").unwrap();
    assert_eq!(draft.size().unwrap(), (10, 8));
    draft.say(0, 0, "Акт").unwrap();
    draft.ask(12, 9, "Сумма").unwrap();
    draft.save().unwrap();
    let data = sheet::read(&copy.config, &path).unwrap();
    assert_eq!((said(&data, 0, 0).0.as_str(), said(&data, 12, 9).1.as_str(), data.rows.len(), data.rows[0].cols.len()), ("Акт", "Сумма", 13, 10));
}

/// Templates of a real configuration, where there is one: `REGISTR_TEMPLATES` names its folder.
#[test]
fn templates_of_a_real_configuration_stay_whole() {
    let Some(root) = std::env::var_os("REGISTR_TEMPLATES") else { return };
    fn walk(folder: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() { walk(&path, out) } else if path.file_name().is_some_and(|name| name == "Template.xml") { out.push(path) }
        }
    }
    let mut all = vec![];
    walk(Path::new(&root), &mut all);
    let (copy, _, _) = Copy::of("real");
    let mut count = 0;
    for path in all {
        let Ok(mut draft) = Draft::open(&path, "ru") else { continue };
        count += 1;
        let (rows, columns) = draft.size().unwrap();
        if rows < 2 || columns < 2 { continue }
        let was = copy.seen(&draft);
        let row = rows / 2;
        draft.insert(Axis::Rows, row, 1).unwrap();
        let one = copy.seen(&draft);
        assert_eq!(one.rows.len(), was.rows.len() + 1, "{}", path.display());
        draft.remove(Axis::Rows, row, row).unwrap();
        draft.insert(Axis::Columns, columns / 2, 1).unwrap();
        draft.remove(Axis::Columns, columns / 2, columns / 2).unwrap();
        let now = copy.seen(&draft);
        for (new, old) in now.names.iter().zip(&was.names) { assert_eq!(new, old, "{} of {rows} {columns}", path.display()); }
        for (at, (new, old)) in now.rows.iter().zip(&was.rows).enumerate() {
            let short = |row: &sheet::Row| row.cells.iter().map(|(column, cell)| (*column, cell.text.clone(), cell.param.clone(), cell.span, cell.style.clone())).collect::<Vec<_>>();
            assert!(short(new) == short(old), "{} row {at}", path.display());
            assert_eq!(new.cols, old.cols, "{} widths of row {at}", path.display());
        }
        draft.say(rows - 1, 0, "Проба").unwrap();
        assert_eq!(said(&copy.seen(&draft), rows - 1, 0).0, "Проба", "{}", path.display());
    }
    eprintln!("{count} templates");
}
