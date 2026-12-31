//! `ПреобразованиеXSL`: XSLT 1.0.
use registr::{interp::Interp, value::Value};
use std::path::Path;

fn turn(sheet: &str, doc: &str, more: &str) -> Result<String, String> {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), ":memory:").unwrap();
    let q = |t: &str| t.replace('"', "\"\"");
    let text = format!("П = Новый ПреобразованиеXSL; П.ЗагрузитьТаблицуСтилейXSLИзСтроки(\"<xsl:stylesheet version=\"\"1.0\"\" xmlns:xsl=\"\"http://www.w3.org/1999/XSL/Transform\"\" xmlns:c=\"\"urn:c\"\">{}</xsl:stylesheet>\"); {more} Р = П.ПреобразоватьИзСтроки(\"{}\");", q(sheet), q(doc));
    i.call_export("Код.Пуск", vec![Value::str(&text)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string())
}
#[track_caller]
fn is(sheet: &str, doc: &str, want: &str) { assert_eq!(turn(&format!("<xsl:output omit-xml-declaration=\"yes\"/>{sheet}"), doc, "").unwrap(), want) }
const DOC: &str = "<r xmlns=\"urn:c\"><i n=\"2\">б</i><i n=\"10\">а</i><i n=\"1\">в</i><!--к--></r>";

#[test]
fn templates_are_chosen_and_called() {
    is("<xsl:template match=\"node()|@*\"><xsl:copy><xsl:apply-templates select=\"node()|@*\"/></xsl:copy></xsl:template>", DOC, DOC);
    is("<xsl:template match=\"node()|@*\"><xsl:copy><xsl:apply-templates select=\"@*|node()\"/></xsl:copy></xsl:template><xsl:template match=\"c:i[@n=10]\"/><xsl:template match=\"comment()\"/>", DOC, "<r xmlns=\"urn:c\"><i n=\"2\">б</i><i n=\"1\">в</i></r>");
    is("<xsl:template match=\"/\"><o><xsl:apply-templates select=\"//c:i\"><xsl:sort select=\"@n\" data-type=\"number\" order=\"descending\"/><xsl:with-param name=\"p\" select=\"'!'\"/></xsl:apply-templates></o></xsl:template><xsl:template match=\"c:r/c:i\"><xsl:param name=\"p\"/><xsl:value-of select=\"concat(position(), ., $p)\"/></xsl:template>", DOC, "<o xmlns:c=\"urn:c\">1а!2б!3в!</o>");
    is("<xsl:template match=\"/\"><xsl:call-template name=\"n\"><xsl:with-param name=\"k\" select=\"5\"/></xsl:call-template></xsl:template><xsl:template name=\"n\"><xsl:param name=\"k\"/><xsl:if test=\"$k &gt; 0\"><xsl:value-of select=\"$k\"/><xsl:call-template name=\"n\"><xsl:with-param name=\"k\" select=\"$k - 1\"/></xsl:call-template></xsl:if></xsl:template>", DOC, "54321");
    // without templates only the text is left
    is("", DOC, "бав");
}
#[test]
fn elements_attributes_and_variables() {
    is("<xsl:variable name=\"b\" select=\"$a * 2\"/><xsl:variable name=\"a\" select=\"count(//c:i)\"/><xsl:template match=\"/\"><xsl:element name=\"x{$b}\"><xsl:attribute name=\"c:k\">v<xsl:value-of select=\"$a\"/></xsl:attribute><d e=\"{//c:i[1]/@n}-{{}}\"/></xsl:element></xsl:template>", DOC, "<x6 xmlns:c=\"urn:c\" c:k=\"v3\"><d e=\"2-{}\"/></x6>");
    is("<xsl:template match=\"/\"><xsl:variable name=\"v\"><q>1</q><q>2</q></xsl:variable><xsl:for-each select=\"c:r/c:i\"><xsl:choose><xsl:when test=\"@n=2\">two</xsl:when><xsl:when test=\"position()=last()\">end</xsl:when><xsl:otherwise><xsl:number value=\"position()\" format=\"01.\"/></xsl:otherwise></xsl:choose>,</xsl:for-each><xsl:value-of select=\"$v\"/><xsl:value-of select=\"format-number(1234567.891, '#,##0.00')\"/> <xsl:value-of select=\"format-number(-5, '0.0')\"/></xsl:template>", DOC, "two,02.,end,121,234,567.89-5.0");
    is("<xsl:key name=\"k\" match=\"c:i\" use=\"@n\"/><xsl:template match=\"/\"><xsl:copy-of select=\"key('k', 10)\"/></xsl:template>", DOC, "<i xmlns=\"urn:c\" n=\"10\">а</i>");
    assert_eq!(turn("<xsl:param name=\"p\" select=\"1\"/><xsl:output method=\"text\"/><xsl:template match=\"/\"><xsl:value-of select=\"$p\"/></xsl:template>", DOC, "П.ДобавитьПараметр(\"p\", \"a<b\");").unwrap(), "a<b");
}
#[test]
fn what_cannot_be_ends_with_an_error() {
    // the limits of depth are reached here: frames of a build without optimization do not fit in the 2 MB of a test
    std::thread::Builder::new().stack_size(32 << 20).spawn(refused).unwrap().join().unwrap();
}
fn refused() {
    let bad = |s: &str, with: &str| { let x = turn(s, DOC, "").unwrap_err(); assert!(x.contains(with), "{x}") };
    bad("<xsl:include href=\"file:///etc/passwd\"/>", "не поддерживаются");
    bad("<xsl:template match=\"/\"><xsl:value-of select=\"document('/etc/passwd')\"/></xsl:template>", "document()");
    bad("<xsl:template match=\"/\" name=\"a\"><xsl:call-template name=\"a\"/></xsl:template>", "глубокая");
    bad("<xsl:template match=\"/\"><xsl:value-of select=\"$нет\"/></xsl:template>", "нет переменной");
}
/// `str:tokenize` and `str:split` of EXSLT.
#[test]
fn a_text_is_cut_into_parts() {
    let each = |f: &str| format!("<xsl:template match=\"/\"><xsl:for-each select=\"{f}\"><xsl:value-of select=\"concat('[', ., ']')\"/></xsl:for-each></xsl:template>");
    is(&each("str:tokenize('а, б;в', ',;')").replace("match", "xmlns:str=\"http://exslt.org/strings\" match"), DOC, "[а][ б][в]");
    is(&each("str:tokenize('а  б')").replace("match", "xmlns:str=\"http://exslt.org/strings\" match"), DOC, "[а][б]");
    is(&each("str:split('а--б-в', '--')").replace("match", "xmlns:str=\"http://exslt.org/strings\" match"), DOC, "[а][б-в]");
}
