//! Which rows of a table a condition may leave, by the index of `find.rs`. What is found here is only added to the condition, never put in its place.
use super::*;
use crate::find::{self, key, runs, sift, Def, Want, What};
use crate::meta::Field;

/// More references than this say little about a row.
const REFS: usize = 3000;

/// `ПОДОБНО` in an expression, and not under `НЕ` only: there an index is of no use anyway.
fn likes(q: &Q) -> bool {
    match q { Q::Like(..) => true, Q::Bin("AND" | "OR", a, b) => likes(a) || likes(b), Q::In(_, _, Some(u)) => u.parts.len() == 1 && u.parts[0].1.filter.as_ref().is_some_and(likes), _ => false }
}
impl Tr<'_> {
    /// More conditions for `ГДЕ q`: one for each source that has an index of use. They are true for every row that `q` leaves.
    pub(super) fn sifted(&mut self, from: &[Src], scopes: &[Scope], q: &Q) -> R<String> {
        let Some(c) = self.db.filter(|c| !c.dry.get() && c.find.get() != Some(false)) else { return Ok(String::new()) };
        let mut out = String::new();
        if !likes(q) { return Ok(out) }
        for (f, s) in from.iter().zip(scopes) {
            let Tbl::Named(p, a) = &f.t else { continue };
            let [k, n] = &p[..] else { continue };
            if !a.is_empty() { continue }
            let Some(m) = Kind::by_word(ru(&k.low)).filter(|k| k.stored()).and_then(|k| self.cfg.find(k, &n.low)) else { continue };
            let Some(d) = Def::of(&self.cfg.objects[m]) else { continue };
            let place = Place { m, low: &s.low, alone: from.len() == 1 };
            let Some(w) = self.want(q, &place, &s.cols)? else { continue };
            // without quotes: the restrictions of rights look at names in quotes, and this reads no field
            let Some((sql, p)) = sift(c, &d, &w, &format!("{}.Ссылка", s.alias))? else { continue };
            let mut sql = sql;
            // from the last, so that `?1` is not taken for `?10`
            for (i, v) in p.into_iter().enumerate().rev() { let at = self.binds.iter().position(|b| *b == v).unwrap_or_else(|| { self.binds.push(v); self.binds.len() - 1 }); sql = sql.replace(&format!("?{}", i + 1), &format!("?\u{1}{}", at + 1)); }
            out += &format!(" AND {}", sql.replace('\u{1}', ""));
        }
        Ok(out)
    }
    /// What a row has to have for the condition; `None`: nothing is known.
    fn want(&mut self, q: &Q, at: &Place, cols: &[Col]) -> R<Option<Want>> {
        let keys = |v: Option<Vec<String>>| v.map(Want::Is);
        Ok(match q {
            Q::Bin("AND", a, b) => match (self.want(a, at, cols)?, self.want(b, at, cols)?) { (Some(a), Some(b)) => Some(Want::All(vec![a, b])), (a, b) => a.or(b) },
            Q::Bin("OR", a, b) => { let Some(a) = self.want(a, at, cols)? else { return Ok(None) }; self.want(b, at, cols)?.map(|b| Want::Any(vec![a, b])) }
            Q::Bin("=", a, b) => match self.own(a, at, cols) { Some((f, None)) => { let w = What::of(f); keys(w.and_then(|w| Some(vec![key(w, &self.known(b)?)?]))) } _ => None },
            // the ends of one day, or a part of it
            Q::Between(a, x, y) => match self.own(a, at, cols) {
                Some((f, None)) if What::of(f) == Some(What::Day) => { let (x, y) = (self.known(x).and_then(|v| key(What::Day, &v)), self.known(y).and_then(|v| key(What::Day, &v))); keys(x.filter(|x| y.as_ref() == Some(x)).map(|x| vec![x])) }
                _ => None,
            },
            Q::Like(a, p) => {
                let (p, special) = match &**p { Q::Func(f, a, _) if f == "спецсимвол" => (&a[0], Some(&a[1])), p => (p, None) };
                let Some(Sql::Text(mask)) = self.known(p) else { return Ok(None) };
                let e = match special { None => None, Some(q) => match self.known(q) { Some(Sql::Text(e)) => e.chars().next(), _ => return Ok(None) } };
                match self.own(a, at, cols) {
                    Some((f, None)) if What::of(f) == Some(What::Text) => { let v = runs(&mask, e, mask.contains('[')); (!v.is_empty()).then(|| Want::All(v.into_iter().map(Want::Run).collect())) }
                    // the name of a thing: which things have such a name
                    Some((f, Some(name))) => {
                        let [m] = f.ty.refs[..] else { return Ok(None) };
                        let o = &self.cfg.objects[m];
                        if !o.kind.stored() || !Def::of(&self.cfg.objects[at.m]).is_some_and(|d| find::has_index(self.db, &d)) { return Ok(None) }
                        let path = |n: &str| Q::Path(vec![Sym::new("Т"), Sym::new(n)]);
                        let from = vec![Src { t: Tbl::Named(vec![Sym::new(o.kind.ru()), Sym::new(&o.name)], vec![]), alias: Sym::new("Т"), join: None, inner: 0 }];
                        let Q::Like(_, mask) = q else { return Ok(None) };
                        let s = Sel { allowed: false, distinct: false, top: None, skip: 0, fields: vec![(path("Ссылка"), None)], into: None, from, filter: Some(Q::Like(path(&name).into(), mask.clone())), group: vec![], having: None };
                        keys(self.few(&Union { parts: vec![(true, s)], ..Default::default() })?)
                    }
                    _ => None,
                }
            }
            Q::In(a, v, u) => {
                let [a] = &a[..] else { return Ok(None) };
                let Some((f, None)) = self.own(a, at, cols) else { return Ok(None) };
                if What::of(f) != Some(What::Ref) { return Ok(None) }
                match u {
                    Some(u) => if u.parts.len() == 1 && u.parts[0].1.filter.as_ref().is_some_and(likes) && Def::of(&self.cfg.objects[at.m]).is_some_and(|d| find::has_index(self.db, &d)) { keys(self.few(u)?) } else { None },
                    None => {
                        let mut all = vec![];
                        for q in v {
                            if let Q::Param(p) = q { if let Some(l) = self.lists.get(&*p.low) { for x in l { let Some(k) = to_sql(self.cfg, x).ok().and_then(|x| key(What::Ref, &x)) else { return Ok(None) }; all.push(k) } continue } }
                            let Some(k) = self.known(q).and_then(|x| key(What::Ref, &x)) else { return Ok(None) };
                            all.push(k);
                        }
                        keys(Some(all).filter(|a| !a.is_empty() && a.len() <= REFS))
                    }
                }
            }
            _ => None,
        })
    }
    /// A field of the table, or of the thing that its field refers to.
    fn own(&self, q: &Q, at: &Place, cols: &[Col]) -> Option<(&Field, Option<String>)> {
        let Q::Path(p) = q else { return None };
        let rest = if p.len() > 1 && *p[0].low == *at.low { &p[1..] } else if at.alone { &p[..] } else { return None };
        let f = |c: &Col| self.cfg.objects[at.m].fields.iter().find(|f| f.name == c.name);
        match rest {
            [n] => Some((f(column(cols, &n.low)?)?, None)),
            [n, x] => { let f = f(column(cols, &n.low)?)?; let [m] = f.ty.refs[..] else { return None }; let o = &self.cfg.objects[m]; let x = &o.fields[o.field(&x.low)?]; (f.ty.count() == 1 && !f.ty.mixed()).then(|| (f, Some(x.name.clone()))) }
            _ => None,
        }
    }
    /// A value that does not depend on a row.
    fn known(&mut self, q: &Q) -> Option<Sql> {
        match q {
            Q::Const(v) => to_sql(self.cfg, v).ok(),
            Q::Param(p) => to_sql(self.cfg, self.params.get(&*p.low)?).ok(),
            Q::Val(_) => { let n = self.binds.len(); let x = self.expr(q, &vec![]).ok()?.0; let v = x.strip_prefix('?').and_then(|x| self.binds.get(x.parse::<usize>().ok()?.checked_sub(1)?)).cloned(); self.binds.truncate(n); v }
            _ => None,
        }
    }
    /// The references a query gives when they are not many. It must not depend on the row.
    fn few(&mut self, u: &Union) -> R<Option<Vec<String>>> {
        let Some(c) = self.db else { return Ok(None) };
        let (binds, memo) = (std::mem::take(&mut self.binds), std::mem::take(&mut self.memo));
        let r = self.union(u, &vec![]);
        let own = std::mem::replace(&mut self.binds, binds);
        self.memo = memo;
        let Ok((sql, _)) = r else { return Ok(None) };
        let rows = c.rows(&format!("SELECT * FROM ({sql}) AS q LIMIT {}", REFS + 1), &own)?;
        // no such thing: no row at all
        Ok((rows.len() <= REFS).then(|| rows.iter().filter_map(|r| key(What::Ref, &r[0])).collect::<Vec<_>>()).map(|v| if v.is_empty() { vec!["none".into()] } else { v }))
    }
}
struct Place<'s> { m: usize, low: &'s str, alone: bool }
