//! What a module is built of for the eye: levels of blanks, pairs of brackets, blocks that can be folded. It is read in one pass after an edit, a text with errors gives what can be seen in it.
use crate::text::{Pos, TAB, column};

/// A bracket of the code; one in a text or in a remark is not here.
#[derive(Clone, Debug, PartialEq)]
pub struct Bracket { pub line: usize, pub at: usize, pub depth: usize, /** The number of the other one of the pair. */ pub mate: Option<usize> }

/// Lines of a block: the head stays on the screen when it is folded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block { pub head: usize, pub end: usize }

/// A vertical line that goes through lines `from..=to` at the left side of a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide { pub level: usize, pub from: usize, pub to: usize }

#[derive(Debug, Default)]
pub struct Shape { levels: Vec<u16>, brackets: Vec<Bracket>, /** By heads, one for a head: the longest. */ blocks: Vec<Block> }

#[derive(Clone, Copy, PartialEq)]
enum Kind { Method, If, Loop, Try, Area, When }
#[derive(Clone, Copy, PartialEq)]
enum Word { Open(Kind), Close(Kind), /** The head of a loop, before its word «Цикл». */ Ahead, /** No bracket goes past it. */ Cut }

impl Word {
    /// Most words are passed by their length and the first letter.
    fn of(w: &str) -> Option<Self> {
        if !matches!(w.len(), 2..=14 | 18 | 20 | 24 | 28) || !w.starts_with(['Е', 'е', 'К', 'к', 'Ц', 'ц', 'П', 'п', 'Д', 'д', 'Ф', 'ф', 'Т', 'т', 'И', 'и', 'В', 'в', 'i', 'I', 'e', 'E', 'd', 'D', 't', 'T', 'f', 'F', 'w', 'W', 'p', 'P', 'r', 'R', 'a', 'A', 'u', 'U', 's', 'S', 'y', 'Y', 'q', 'Q']) { return None }
        Some(match w.to_lowercase().as_str() {
            "если" | "if" | "agar" => Self::Open(Kind::If),
            "конецесли" | "endif" | "agartamom" => Self::Close(Kind::If),
            "для" | "пока" | "for" | "while" | "uçun" | "toki" => Self::Ahead,
            "цикл" | "do" | "sikl" => Self::Open(Kind::Loop),
            "конеццикла" | "enddo" | "sikltamom" => Self::Close(Kind::Loop),
            "попытка" | "try" | "urin" => Self::Open(Kind::Try),
            "конецпопытки" | "endtry" | "urintamom" => Self::Close(Kind::Try),
            "процедура" | "функция" | "procedure" | "function" | "amal" | "funksiya" => Self::Open(Kind::Method),
            "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction" | "amaltamom" | "funksiyatamom" => Self::Close(Kind::Method),
            "тогда" | "иначе" | "иначеесли" | "возврат" | "then" | "else" | "elsif" | "return" | "unda" | "aksholda" | "yokiagar" | "qaytar" => Self::Cut,
            _ => return None,
        })
    }

    /// `#Область`, `#Если` and their ends.
    fn of_mark(line: &str) -> Option<Self> {
        let rest = line.trim_start_matches('#').trim_start();
        let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());

        Some(match rest[..end].to_lowercase().as_str() {
            "область" | "region" | "soha" => Self::Open(Kind::Area),
            "конецобласти" | "endregion" | "sohatamom" => Self::Close(Kind::Area),
            "если" | "if" | "agar" => Self::Open(Kind::When),
            "конецесли" | "endif" | "agartamom" => Self::Close(Kind::When),
            _ => return None,
        })
    }
}

/// Blocks that wait for their ends.
#[derive(Default)]
struct Waiting { heads: Vec<(Kind, usize)> }
impl Waiting {
    /// An end closes its block and forgets those inside that have no ends.
    fn close(&mut self, kind: Kind) -> Option<usize> {
        let at = self.heads.iter().rposition(|h| h.0 == kind)?;
        let head = self.heads[at].1;
        self.heads.truncate(at);
        Some(head)
    }
}

/// One pass over the text.
#[derive(Default)]
struct Reader { shape: Shape, open: Vec<usize>, code: Waiting, marks: Waiting, /** Where a loop has begun. */ ahead: Option<usize>, /** The first line of a text that goes on below. */ text: Option<usize> }
impl Reader {
    fn word(&mut self, line: usize, word: Word) {
        self.open.clear();
        match word {
            Word::Open(Kind::Method) => { self.code.heads.clear(); self.code.heads.push((Kind::Method, line)) }
            Word::Open(Kind::Loop) => { let head = self.ahead.take().unwrap_or(line); self.code.heads.push((Kind::Loop, head)) }
            Word::Open(kind) => self.code.heads.push((kind, line)),
            Word::Close(kind) => { let head = self.code.close(kind); self.block(head, line) }
            Word::Ahead => self.ahead = Some(line),
            Word::Cut => {}
        }
    }

    fn block(&mut self, head: Option<usize>, end: usize) {
        let Some(head) = head.filter(|h| *h < end) else { return };
        self.shape.blocks.push(Block { head, end });
    }

    fn bracket(&mut self, line: usize, at: usize, sign: u8, lines: &[impl AsRef<str>]) {
        let own = self.shape.brackets.len();
        let (mut depth, mut mate) = (self.open.len(), None);

        if matches!(sign, b'(' | b'[') { self.open.push(own) }
        else {
            let pair = if sign == b')' { b'(' } else { b'[' };
            mate = self.open.last().copied().filter(|n| { let b = &self.shape.brackets[*n]; lines[b.line].as_ref().as_bytes()[b.at] == pair });
            if let Some(n) = mate { self.open.pop(); self.shape.brackets[n].mate = Some(own); depth = self.shape.brackets[n].depth }
        }

        self.shape.brackets.push(Bracket { line, at, depth, mate });
    }

    fn line(&mut self, n: usize, lines: &[impl AsRef<str>]) {
        let line = lines[n].as_ref();
        let b = line.as_bytes();
        let mut i = b.iter().take_while(|c| matches!(c, b' ' | b'\t')).count();

        if let Some(head) = self.text {
            if line[i..].starts_with("//") { return }
            // a text goes on only after a bar: without one its quote was forgotten
            if b.get(i) == Some(&b'|') {
                let Some(end) = text_end(b, i) else { return };
                self.text = None;
                self.block(Some(head), n);
                i = end;
            } else { self.text = None }
        } else if b.get(i) == Some(&b'#') {
            match Word::of_mark(&line[i..]) {
                Some(Word::Open(kind)) => self.marks.heads.push((kind, n)),
                Some(Word::Close(kind)) => { let head = self.marks.close(kind); self.block(head, n) }
                _ => {}
            }
            return;
        } else if b.get(i) == Some(&b'&') { return }

        while i < b.len() {
            match b[i] {
                b'"' => match text_end(b, i + 1) { Some(end) => { i = end; continue } None => { self.text = Some(n); return } },
                b'\'' => i += b[i + 1..].iter().position(|c| *c == b'\'').map_or(b.len(), |x| x + 1),
                b'/' if b.get(i + 1) == Some(&b'/') => return,
                b';' => self.open.clear(),
                b'(' | b')' | b'[' | b']' => self.bracket(n, i, b[i], lines),
                c if c == b'_' || c.is_ascii_alphabetic() || c >= 0x80 => {
                    let end = i + b[i..].iter().position(|c| *c != b'_' && !c.is_ascii_alphanumeric() && *c < 0x80).unwrap_or(b.len() - i);
                    let after_dot = i > 0 && b[i - 1] == b'.';
                    if let Some(word) = Word::of(&line[i..end]).filter(|_| !after_dot) { self.word(n, word) }
                    i = end;
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
    }
}

/// The byte after the closing quote; two quotes are one of the text.
fn text_end(b: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i < b.len() {
        if b[i] == b'"' { if b.get(i + 1) != Some(&b'"') { return Some(i + 1) } i += 1 }
        i += 1;
    }
    None
}

/// Whole levels of blanks a line begins with; `None`: it is empty.
fn level(line: &str) -> Option<u16> {
    let text = line.trim_start_matches([' ', '\t']);
    (!text.trim_end().is_empty()).then(|| (column(line, line.len() - text.len()) / TAB) as u16)
}

impl Shape {
    pub fn of(lines: &[impl AsRef<str>]) -> Self {
        let mut reader = Reader::default();
        (0..lines.len()).for_each(|n| reader.line(n, lines));
        let mut shape = reader.shape;

        shape.blocks.sort_by_key(|b| (b.head, std::cmp::Reverse(b.end)));
        shape.blocks.dedup_by_key(|b| b.head);

        // an empty line is as deep as the shallower of its neighbours: lines of a block go through it
        let own: Vec<Option<u16>> = lines.iter().map(|l| level(l.as_ref())).collect();
        let mut near = 0;
        shape.levels = own.iter().map(|l| { near = l.unwrap_or(near); near }).collect();
        near = 0;
        for (level, own) in shape.levels.iter_mut().zip(&own).rev() { near = own.unwrap_or(near); *level = near.min(*level) }

        shape
    }

    pub fn level(&self, line: usize) -> usize { self.levels.get(line).map_or(0, |l| *l as usize) }
    pub fn brackets(&self, line: usize) -> &[Bracket] {
        let from = self.brackets.partition_point(|b| b.line < line);
        let long = self.brackets[from..].partition_point(|b| b.line == line);
        &self.brackets[from..from + long]
    }

    /// The bracket beside the caret and its mate; the one after the caret goes first.
    pub fn pair(&self, caret: Pos) -> Option<(&Bracket, Option<&Bracket>)> {
        let near = self.brackets(caret.0);
        let own = near.iter().find(|b| b.at == caret.1).or_else(|| near.iter().find(|b| b.at + 1 == caret.1))?;
        Some((own, own.mate.map(|n| &self.brackets[n])))
    }

    pub fn block(&self, head: usize) -> Option<Block> { self.blocks.binary_search_by_key(&head, |b| b.head).ok().map(|n| self.blocks[n]) }
    pub fn blocks(&self) -> &[Block] { &self.blocks }
    /// Blocks a line stands in, the inner one first.
    pub fn around(&self, line: usize) -> impl Iterator<Item = Block> + '_ {
        let upto = self.blocks.partition_point(|b| b.head <= line);
        self.blocks[..upto].iter().rev().filter(move |b| b.end >= line).copied()
    }

    /// The line of the level a caret works in: for the head and the end of a block it is that of the block.
    pub fn guide(&self, line: usize) -> Option<Guide> {
        let deep = self.level(line);
        let (above, below) = (line.checked_sub(1).map_or(0, |n| self.level(n)), self.level(line + 1));
        let (level, start) = if below > deep { (deep, line + 1) } else if above > deep { (deep, line - 1) } else { (deep.checked_sub(1)?, line) };

        let from = (0..start).rev().take_while(|n| self.level(*n) > level).last().unwrap_or(start);
        let to = (start + 1..self.levels.len()).take_while(|n| self.level(*n) > level).last().unwrap_or(start);

        Some(Guide { level, from, to })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shape(text: &str) -> Shape { Shape::of(&text.split('\n').collect::<Vec<_>>()) }
    fn blocks(text: &str) -> Vec<(usize, usize)> { shape(text).blocks.iter().map(|b| (b.head, b.end)).collect() }
    fn depths(text: &str) -> Vec<(usize, bool)> { shape(text).brackets.iter().map(|b| (b.depth, b.mate.is_some())).collect() }

    #[test]
    fn words_in_uzbek_open_and_close_blocks() {
        assert_eq!(blocks("Amal А()\n  Agar Б Unda\n    Toki В Sikl\n      Г();\n    SiklTamom;\n  AgarTamom;\nAmalTamom"), [(0, 6), (1, 5), (2, 4)]);
        assert_eq!(blocks("#Soha А\nFunksiya Б()\n  Qaytar 1;\nFunksiyaTamom\n#SohaTamom"), [(0, 4), (1, 3)]);
    }
    #[test]
    fn a_tab_or_two_spaces_is_a_level() {
        let s = shape("А\n\tБ\n    В\n  \t Г\n\t\t// д\n  Е");
        assert_eq!((0..6).map(|n| s.level(n)).collect::<Vec<_>>(), [0, 1, 2, 2, 2, 1]);
    }
    #[test]
    fn empty_lines_keep_the_level_of_their_block() {
        let s = shape("Если А Тогда\n\n\tБ;\n\t\t\t\n\tВ;\nКонецЕсли;\n");
        assert_eq!((0..7).map(|n| s.level(n)).collect::<Vec<_>>(), [0, 0, 1, 1, 1, 0, 0]);
    }
    #[test]
    fn the_level_of_the_caret_is_that_of_its_block() {
        let s = shape("А\n\tЕсли\n\t\tБ\n\n\t\tВ\n\tКонец\nГ");
        let inner = Some(Guide { level: 1, from: 2, to: 4 });
        for line in [1, 2, 3, 4, 5] { assert_eq!(s.guide(line), inner, "{line}") }
        assert_eq!(s.guide(0), Some(Guide { level: 0, from: 1, to: 5 }));
    }
    #[test]
    fn brackets_go_in_depth_across_lines() {
        assert_eq!(depths("А(Б[1],\n\tВ(2));"), [(0, true), (1, true), (1, true), (1, true), (1, true), (0, true)]);
    }
    #[test]
    fn brackets_of_texts_and_remarks_are_left_out() {
        assert_eq!(depths("А = \"(\"\"[\"; // )\nБ = \"раз (\n// (\n\t|два)\"; В()"), [(0, true), (0, true)]);
        assert_eq!(depths("&После(\"А\")\n#Область А)"), []);
    }
    #[test]
    fn a_lost_bracket_does_not_go_past_its_statement() {
        assert_eq!(depths("А(Б();\nВ();\nГ);\nЕсли (Д Тогда Е(); КонецЕсли"), [(0, false), (1, true), (1, true), (0, true), (0, true), (0, false), (0, false), (0, true), (0, true)]);
        assert_eq!(depths("А(1];"), [(0, false), (1, false)]);
    }
    #[test]
    fn the_pair_of_the_caret_is_found() {
        let s = shape("А(\n\tБ)");
        let line = |at: Pos| s.pair(at).map(|(a, b)| (a.line, b.map(|b| b.line)));
        assert_eq!((line((0, 2)), line((0, 3)), line((1, 3)), line((1, 0))), (Some((0, Some(1))), Some((0, Some(1))), Some((1, Some(0))), None));
    }
    #[test]
    fn blocks_have_heads_and_ends() {
        let text = "#Область А\n&НаСервере\nПроцедура Б(В,\n\tГ) Экспорт\n\tДля Каждого Д Из\n\t\tЕ Цикл\n\t\tЕсли Ж Тогда З(); КонецЕсли;\n\tКонецЦикла;\n\tПопытка\n\t\tИ();\n\tИсключение\n\tКонецПопытки;\nКонецПроцедуры\n#КонецОбласти";
        assert_eq!(blocks(text), [(0, 13), (2, 12), (4, 7), (8, 11)]);
        assert_eq!(shape(text).around(6).map(|b| b.head).collect::<Vec<_>>(), [4, 2, 0]);
    }
    #[test]
    fn a_text_of_many_lines_is_a_block() {
        assert_eq!(blocks("А = \"ВЫБРАТЬ\n\t|\tБ\n// remark\n\t|ИЗ В\";\nА.Если = 1;"), [(0, 3)]);
        // a forgotten quote does not take the rest of the module
        assert_eq!(blocks("А = \"раз;\nЕсли Б Тогда\n\tВ();\nКонецЕсли;"), [(1, 3)]);
    }
    #[test]
    fn a_block_without_an_end_is_not_one() {
        assert_eq!(blocks("Функция А()\n\tЕсли Б Тогда\nКонецФункции\nКонецЕсли\nПроцедура В()\nПроцедура Г()\nКонецПроцедуры"), [(0, 2), (5, 6)]);
    }
}
