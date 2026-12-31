//! The order of texts in sorted lists, as in dictionaries: signs, digits, Latin, Cyrillic. `ё` stands with `е`, `Ö` with `o`,
//! and capital letters do not matter. The order of `_`, digits and letters with marks is measured in 1C:Enterprise 8.5.4.
use std::cmp::Ordering;
use std::sync::LazyLock;

const SIGNS: &str = "_-–—,;:!?.…'‘’\"“”„«»()[]{}§@*/\\&#%`^+<=>|~$€№°";
/// Letters with marks that are letters of their own in the alphabet stand here; the others are in `MARKED`.
const CYRILLIC: &str = "абвгґғдђеєжзѕиійјкқлљмнњҥөопрстћуүұфхҳһцчҷџшщъыьэәюя";
/// A plain letter and its forms with marks.
const MARKED: &[(char, &str)] = &[
    ('a', "áàâäãåāăąǎ"), ('c', "çćĉċč"), ('d', "ďđ"), ('e', "éèêëēĕėęě"), ('g', "ğĝġģǧ"), ('h', "ĥħ"), ('i', "íìîïĩīĭįıǐ"), ('j', "ĵ"), ('k', "ķ"), ('l', "ĺļľł"),
    ('n', "ñńņňŋ"), ('o', "óòôöõōŏőøǒ"), ('r', "ŕŗř"), ('s', "śŝşšș"), ('t', "ţťŧț"), ('u', "úùûüũūŭůűųǔ"), ('w', "ŵ"), ('y', "ýÿŷ"), ('z', "źżž"),
    ('г', "ѓ"), ('е', "ёѐ"), ('и', "ѝӣ"), ('і', "ї"), ('к', "ќ"), ('у', "ўӯ"),
];

/// The place of a letter in lower case; the second number tells apart forms of one letter. A place is a character itself, so
/// places written one after another are a text that computers compare byte by byte: signs, digits and Latin take one byte each.
fn weight(letter: char) -> (char, char) {
    let at = |place: usize| char::from_u32(place as u32).unwrap_or(char::MAX);
    let place = |all: &str| all.chars().position(|known| known == letter);
    match letter {
        'a'..='z' => (at(85 + letter as usize - 'a' as usize), FIRST),
        '0'..='9' => (at(70 + letter as usize - '0' as usize), FIRST),
        ' ' | '\u{a0}' | '\t' | '\n' | '\r' => (at(2), FIRST),
        // the end of a range of all that begins with a text
        char::MAX => (char::MAX, FIRST),
        _ => {
            if let Some(found) = place(CYRILLIC) { return (at(200 + found), FIRST) }
            if let Some(found) = place(SIGNS) { return (at(3 + found), FIRST) }
            MARKED.iter().find_map(|(plain, forms)| forms.chars().position(|form| form == letter).map(|found| (weight(*plain).0, at(2 + found))))
                .unwrap_or(if letter.is_alphabetic() { (letter.max(at(400)), FIRST) } else { (at(65), letter.max(FIRST)) })
        }
    }
}
/// The mark of a letter that has none.
const FIRST: char = '\u{1}';
/// Weights of the letters that are met every day, to be read by their number.
static DAILY: LazyLock<Vec<(char, char)>> = LazyLock::new(|| (0..0x530).map(|code| weight(char::from_u32(code).unwrap_or(' '))).collect());

fn weights(text: &str) -> impl Iterator<Item = (char, char)> + '_ {
    let daily = &*DAILY;
    text.chars().flat_map(char::to_lowercase).map(|letter| daily.get(letter as usize).copied().unwrap_or_else(|| weight(letter)))
}
/// A text whose bytes stand in the order of the dictionary: many texts are sorted by it faster than letter by letter.
pub fn key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    let mut has_marks = false;
    weights(text).for_each(|(place, mark)| { key.push(place); has_marks |= mark != FIRST; });
    if has_marks {
        key.push('\0');
        key.extend(weights(text).map(|(_, mark)| mark));
    }
    key
}

/// The order of texts in a base: `Ель` and `ель` are the same text, `елка` and `ёлка` are not, spaces at the end do not count.
/// It decides what is equal, too: conditions, groups, keys. Measured in 1C:Enterprise 8.5.4 with a base in a file.
pub fn in_base(left: &str, right: &str) -> Ordering { order(left.trim_end_matches(' '), right.trim_end_matches(' ')) }
/// The order of `<` and `>` in modules: of texts that differ only by the size of letters, the one with small letters is less.
pub fn in_code(left: &str, right: &str) -> Ordering {
    order(left, right).then_with(|| {
        let differs = left.chars().zip(right.chars()).find(|(one, other)| one != other);
        differs.map_or(Ordering::Equal, |(one, other)| one.is_uppercase().cmp(&other.is_uppercase()).then(one.cmp(&other)))
    })
}
/// Whether a letter in lower case stands between two others, as in `ПОДОБНО "[а-я]%"`, where `ё` and `ў` are inside.
pub fn is_between(letter: char, from: char, to: char) -> bool { (weight(from)..=(weight(to).0, char::MAX)).contains(&weight(letter)) }

/// Compares letters first, marks over them only when the letters are the same.
pub fn order(left: &str, right: &str) -> Ordering {
    let same = left.as_bytes().iter().zip(right.as_bytes()).take_while(|(one, other)| one == other).count();
    let start = (0..=same).rev().find(|at| left.is_char_boundary(*at) && right.is_char_boundary(*at)).unwrap_or(0);
    let mut marks = Ordering::Equal;
    let (mut one, mut other) = (weights(&left[start..]), weights(&right[start..]));
    loop {
        match (one.next(), other.next()) {
            (None, None) => return marks,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(first), Some(second)) if first.0 != second.0 => return first.0.cmp(&second.0),
            (Some(first), Some(second)) => marks = marks.then(first.1.cmp(&second.1)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_sorted_as_in_1c() {
        let mut words: Vec<&str> = "ящик|Яблоко|ёлка|Ель|ель|10|9|а-б|аб|А б|Zebra|apple|Öquv|_имя|".split('|').collect();
        words.sort_by(|left, right| order(left, right).then_with(|| left.cmp(right)));
        assert_eq!(words.join("|"), "|_имя|10|9|apple|Öquv|Zebra|А б|а-б|аб|ёлка|Ель|ель|Яблоко|ящик", "the answer of 1C:Enterprise 8.5.4.2072");
    }

    #[test]
    fn marks_matter_only_between_equal_letters() {
        for (left, right) in [("елка", "ёлка"), ("ёлка", "елки"), ("Şahar", "sahil"), ("йод", "как"), ("иск", "йод"), ("ўрик", "фен"), ("қалам", "лампа")] {
            assert_eq!(order(left, right), Ordering::Less, "{left} < {right}");
            assert_eq!(order(right, left), Ordering::Greater, "{right} > {left}");
        }
    }

    #[test]
    fn a_key_stands_where_its_text_stands() {
        let words: Vec<&str> = "|а|аб|а б|а-б|ё|ёж|е|еж|ежи|Ель|жук|ящик|ў|Ўзбек|узбек|узор|10|9|_имя|Zebra|apple|Öquv|oquv|öq|Şahar|sahar|sax|漢|№ 5|ß".split('|').collect();
        for left in &words {
            for right in &words { assert_eq!(key(left).cmp(&key(right)), order(left, right), "{left} and {right}") }
        }
    }

    #[test]
    fn a_base_does_not_see_the_size_of_letters() {
        for (left, right) in [("ЕЛЬ", "ель"), ("аб ", "АБ"), ("", "  "), ("ÖQUV", "öquv")] { assert_eq!(in_base(left, right), Ordering::Equal, "{left} = {right}") }
        for (left, right) in [("елка", "ёлка"), ("аб", "а б"), (" аб", "аб")] { assert_ne!(in_base(left, right), Ordering::Equal, "{left} <> {right}") }
    }

    #[test]
    fn a_range_of_a_prefix_has_an_end() {
        for text in ["Г0001", "г9", "Гя", "Г漢"] { assert_eq!(in_base(text, "Г\u{10ffff}"), Ordering::Less, "{text}") }
        assert_eq!(in_base("Д", "Г\u{10ffff}"), Ordering::Greater, "the next letter");
    }

    #[test]
    fn code_puts_a_small_letter_first() {
        assert_eq!(in_code("а", "А"), Ordering::Less, "а < А");
        assert_eq!(in_code("А", "а"), Ordering::Greater, "А > а");
        assert_eq!(in_code("А", "б"), Ordering::Less, "another letter decides");
        assert_eq!(in_code("Ель", "Ель"), Ordering::Equal, "the same");
    }

    #[test]
    fn a_range_holds_letters_with_marks() {
        assert!(['а', 'я', 'ё', 'ў'].into_iter().all(|letter| is_between(letter, 'а', 'я')), "letters of the alphabet");
        assert!(!is_between('z', 'а', 'я') && !is_between('5', 'а', 'я'), "Latin and digits are outside");
    }
}
