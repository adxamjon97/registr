//! The first page of a window: forms in one or two columns, as `Ext/HomePageWorkArea.xml` of the configuration has them.
use crate::form::Found;
use crate::interp::{Interp, Res};
use crate::meta::{N, child, parse, read, txt};

/// A form of the page. `height`: in lines, zero when the configuration says nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub form: String, pub height: u32 }
/// `columns`: what the user sees, a column may be empty. `wide`: the left one of the two is twice as wide as the right one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Home { pub columns: Vec<Vec<Piece>>, pub wide: bool }
impl Home { pub fn is_empty(&self) -> bool { self.columns.iter().all(Vec::is_empty) } }

/// «Видимость по ролям»: a role that is not named has the common value; one role that shows it is enough.
fn seen(x: N, roles: &[String]) -> bool {
    let Some(v) = child(x, "Visibility") else { return true };
    let common = txt(v, "Common") != "false";
    let own: Vec<(String, bool)> = v.children().filter(|c| c.tag_name().name() == "Value").filter_map(|c| Some((c.attribute("name")?.trim_start_matches("Role.").to_lowercase(), c.text().map(str::trim) == Some("true")))).collect();
    if roles.is_empty() { return common }
    roles.iter().any(|r| { let r = r.to_lowercase(); own.iter().find(|o| o.0 == r).map_or(common, |o| o.1) })
}
impl Interp {
    /// The page for the user who works, `None`: the configuration has none. Forms he has no right to or that functional options switch off are not in it.
    pub fn home(&self) -> Res<Option<Home>> {
        let p = self.cfg.root.join("Ext/HomePageWorkArea.xml");
        if !p.exists() { return Ok(None) }
        let t = read(&p)?;
        let d = parse(&p, &t)?;
        let (r, roles) = (d.root_element(), self.user_roles());
        let columns: Vec<Vec<Piece>> = r.children().filter(|c| c.tag_name().name().ends_with("Column")).map(|c| c.children().filter(|x| x.tag_name().name() == "Item" && seen(*x, &roles)).filter_map(|x| {
            let form = txt(x, "Form");
            (!form.is_empty() && self.may_open(&form)).then(|| Piece { form, height: txt(x, "Height").parse().unwrap_or(0) })
        }).collect()).collect();
        Ok((!columns.is_empty()).then(|| Home { columns, wide: txt(r, "WorkingAreaTemplate") == "TwoColumnsVariableWidth" }))
    }
    /// Whether the user may see a form by its name: the right to a common form, else to the object it belongs to.
    pub fn may_open(&self, form: &str) -> bool {
        match self.find_form(form) {
            Ok(Found::Form(_, Some(m), _) | Found::Plain(m, _)) => self.can("view", m) && self.optional_object(m),
            Ok(Found::Form(..)) => { let n = format!("commonform.{}", form.split('.').nth(1).unwrap_or("").trim().to_lowercase()); self.can_named("view", &n) && self.optional(&n) }
            // a mistake of the configuration is seen, not hidden
            Err(_) => true,
        }
    }
}
