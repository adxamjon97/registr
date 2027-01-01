//! What a module is built of, in the tree of the configuration: regions one in another, methods inside of them. A press goes to the line.
use crate::icons;
use crate::project::{Node, What};
use registr::regions::Spot;
use registr::t;
use std::collections::HashSet;

/// Puts the structure under each open module. `spots`: `None` for a module without methods. A region is open until its name is in `folded`.
pub fn grow(nodes: Vec<Node>, folded: &HashSet<String>, spots: impl Fn(usize, bool) -> Option<Vec<Spot>>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    for mut node in nodes {
        let (What::Module(file) | What::Form(file)) = node.what else { out.push(node); continue };
        let is_open = folded.contains(&node.id);
        let Some(spots) = spots(file, is_open) else { out.push(node); continue };
        node.fold = Some(is_open);
        let (module, depth) = (node.id.clone(), node.depth + 1);
        out.push(node);
        if is_open { out.extend(lines(&module, depth, file, spots, folded)) }
    }
    out
}

fn lines(module: &str, depth: usize, file: usize, spots: Vec<Spot>, folded: &HashSet<String>) -> Vec<Node> {
    let mut out = vec![];
    let mut above: Vec<String> = vec![];
    // what stands deeper than a closed region is not shown
    let mut closed = usize::MAX;
    for spot in spots {
        above.truncate(spot.depth);
        if spot.depth > closed { continue }
        closed = usize::MAX;

        let id = format!("{module}#{}", above.iter().map(String::as_str).chain([spot.name.as_str()]).collect::<Vec<_>>().join("#"));
        let is_open = spot.is_region.then(|| !folded.contains(&id));
        if is_open == Some(false) { closed = spot.depth }
        if spot.is_region { above.push(spot.name.clone()) }
        out.push(Node {
            id, depth: depth + spot.depth, label: spot.name, note: if spot.is_export { t!("экспорт").into() } else { String::new() }, icon: if spot.is_region { icons::HASH } else { icons::SQUARE_FUNCTION },
            fold: is_open, what: What::Spot { file, line: spot.line, end: if spot.is_region { 0 } else { spot.end } },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grown(folded: &[&str]) -> Vec<(String, usize, Option<bool>)> {
        let code = "#Область События\n#Область Запись\nПроцедура ПередЗаписью()\nКонецПроцедуры\n#КонецОбласти\n#КонецОбласти\nФункция Цена() Экспорт\nКонецФункции\n";
        let module = Node { id: "Код".into(), depth: 1, label: "Код".into(), note: String::new(), icon: icons::BRACES, fold: None, what: What::Module(0) };
        let folded = folded.iter().map(ToString::to_string).collect();
        grow(vec![module], &folded, |_, _| Some(registr::regions::structure(code))).into_iter().map(|node| (node.label, node.depth, node.fold)).collect()
    }
    #[test]
    fn a_module_opens_into_regions_and_methods() {
        assert_eq!(grown(&[]), [("Код".into(), 1, Some(false))], "closed at first");
        let expected = [("Код".into(), 1, Some(true)), ("События".into(), 2, Some(true)), ("Запись".into(), 3, Some(true)), ("ПередЗаписью".into(), 4, None), ("Цена".into(), 2, None)];
        assert_eq!(grown(&["Код"]), expected, "regions stand one in another");
    }
    #[test]
    fn a_closed_region_hides_what_is_inside() {
        let names: Vec<String> = grown(&["Код", "Код#События"]).into_iter().map(|row| row.0).collect();
        assert_eq!(names, ["Код", "События", "Цена"], "only its own line stays");
    }
}
