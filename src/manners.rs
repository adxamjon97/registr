//! Properties of objects that change what a write or a delete does: which dimensions must be filled, with which things a record goes away, where a code is unique, how deep folders go, what is not made or deleted by itself.
use crate::db::{self, Sql};
use crate::dcs_run::empty;
use crate::interp::{Interp, Res};
use crate::meta::{child, std_ru, txt, Kind, MetaObj, Role, N};
use crate::objects::{Data, Record};
use crate::value::Value;

/// `CodeSeries`: among which items a code is unique and numbers go one after another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Series { #[default] All, Owner, Parent }
/// What the file of an object says of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manners {
    pub series: Series,
    /// `LimitLevelCount` with `LevelCount`.
    pub levels: Option<usize>,
    /// Dimensions in lower case: `DenyIncompleteValues` and `Master`.
    pub filled: Vec<String>, pub leading: Vec<String>,
    /// `RegisterRecordsDeletion` is `AutoDeleteOff`: the module looks after the records itself.
    pub keeps_records: bool,
    /// It is `AutoDeleteOnUnpost`: what an earlier posting has written is still there for the module that posts again.
    pub sees_records: bool,
    /// `PredefinedDataUpdate` is `DontAutoUpdate`: predefined items come only when a module asks for them.
    pub waits: bool,
    /// Fields in lower case that do not take a value from what a new object is filled from: `FillFromFillingValue` is `false`.
    pub deaf: Vec<String>,
}
impl Manners {
    /// Whether the field with this name, Russian or English, takes a value from what a new object is filled from.
    pub fn hears(&self, low: &str) -> bool { !self.deaf.iter().any(|d| d == std_ru(low).unwrap_or(low)) }
    /// `o`: the object in its file, `p`: its properties.
    pub fn read(o: N, p: N) -> Self {
        let dims = |mark: &str| -> Vec<String> { child(o, "ChildObjects").iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Dimension").filter_map(|c| child(c, "Properties")).filter(|p| txt(*p, mark) == "true").map(|p| txt(p, "Name").to_lowercase()).collect() };
        let refuses = |p: N| txt(p, "FillFromFillingValue") == "false";
        let own = child(o, "ChildObjects").into_iter().flat_map(|c| c.children()).filter(|c| matches!(c.tag_name().name(), "Attribute" | "Dimension" | "Resource")).filter_map(|c| child(c, "Properties"));
        let standard = child(p, "StandardAttributes").into_iter().flat_map(|c| c.children()).filter(|x| refuses(*x)).filter_map(|x| { let low = x.attribute("name")?.to_lowercase(); Some(std_ru(&low).map_or(low, Into::into)) });
        let deaf = own.filter(|p| refuses(*p)).map(|p| txt(p, "Name").to_lowercase()).chain(standard).collect();
        let register = o.tag_name().name().ends_with("Register");
        Self {
            series: match txt(p, "CodeSeries").as_str() { "WithinOwnerSubordination" => Series::Owner, "WithinSubordination" => Series::Parent, _ => Series::All },
            levels: (txt(p, "LimitLevelCount") == "true").then(|| txt(p, "LevelCount").parse().ok()).flatten(),
            filled: if register { dims("DenyIncompleteValues") } else { vec![] },
            leading: if o.tag_name().name() == "InformationRegister" { dims("Master") } else { vec![] },
            keeps_records: txt(p, "RegisterRecordsDeletion") == "AutoDeleteOff",
            sees_records: txt(p, "RegisterRecordsDeletion") == "AutoDeleteOnUnpost",
            waits: txt(p, "PredefinedDataUpdate") == "DontAutoUpdate",
            deaf,
        }
    }
}

impl Interp {
    /// The condition that keeps to the series of codes this object is in.
    pub(crate) fn series(&self, d: &Data, m: &MetaObj) -> Res<Option<String>> {
        let name = match m.manners.series { Series::All => return Ok(None), Series::Owner => "владелец", Series::Parent => "родитель" };
        let Some(i) = m.field(name) else { return Ok(None) };
        let v = d.fields.borrow()[i].clone();
        let Sql::Blob(b) = db::store(&self.cfg, &m.fields[i].ty, &v)? else { return Ok(None) };
        Ok(Some(format!("\"{}\" = x'{}'", m.fields[i].name, b.iter().map(|b| format!("{b:02x}")).collect::<String>())))
    }
    /// An item does not go deeper than its catalog allows.
    pub(crate) fn check_level(&self, d: &Data, m: &MetaObj) -> Res<()> {
        let (Some(most), Some(i)) = (m.manners.levels, m.field("родитель")) else { return Ok(()) };
        let mut up = d.fields.borrow()[i].clone();
        let mut level = 1;
        while matches!(up, Value::Ref(_, id) if id != [0; 16]) {
            level += 1;
            if level > most { return Err(format!("«{}»: уровней не может быть больше {most}", m.name).into()) }
            let p = [db::store(&self.cfg, &m.fields[i].ty, &up)?];
            up = self.select(&format!("\"{}\" WHERE \"Ссылка\" = ?1", m.table()), &m.fields[i..=i], &p)?.pop().and_then(|mut r| r.pop()).unwrap_or(Value::Undefined);
        }
        Ok(())
    }
    /// `ЗапрещатьНезаполненныеЗначения`: a record of a register has something in these dimensions. `Ложь` is a value.
    pub(crate) fn check_dims(&self, m: &MetaObj, r: &Record) -> Res<()> {
        let f = r.fields.borrow();
        for i in (0..m.fields.len()).filter(|i| m.fields[*i].role == Role::Dim && m.fields[*i].flag.is_empty()) {
            let x = &m.fields[i];
            if !m.manners.filled.contains(&x.base().to_lowercase()) || matches!(f[i], Value::Bool(_)) || !empty(&f[i]) { continue }
            return Err(format!("Регистр «{}»: измерение «{}» не может быть пустым", m.name, x.name).into())
        }
        Ok(())
    }
    /// `Ведущее`: records of information registers live no longer than the thing in such a dimension.
    pub(crate) fn drop_led(&self, of: usize, id: &[u8; 16]) -> Res<()> {
        for m in self.cfg.objects.iter().filter(|m| m.kind == Kind::Info && !m.subordinate && !m.manners.leading.is_empty()) {
            for x in m.manners.leading.iter().filter_map(|n| m.field(n)).map(|i| &m.fields[i]).filter(|x| x.ty.refs.contains(&of)) {
                let p = [db::store(&self.cfg, &x.ty, &Value::Ref(of, *id))?];
                let w = format!("\"{}\" = ?1", x.name);
                if !crate::totals::take(&self.db, m, &w, &p)? { continue }
                self.db.run(&format!("DELETE FROM \"{}\" WHERE {w}", m.table()), &p)?;
                crate::totals::clean(&self.db, m)?;
            }
        }
        Ok(())
    }
}
