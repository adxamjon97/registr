//! PostgreSQL. Rewrites the SQL the runtime makes for SQLite; numbers are `numeric`, dates `bigint` seconds.
use crate::db::{e, Sql, R};
use postgres::types::{ToSql, Type};
use postgres::{Client, NoTls, Statement};
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write;

pub struct Pg { client: RefCell<Client>, cache: RefCell<HashMap<String, Statement>> }

/// The functions the runtime uses in SQL. 62135596800: seconds from 01.01.0001 to 01.01.1970.
const SETUP: &str = r#"
CREATE OR REPLACE FUNCTION dec_add(numeric, numeric) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT $1 + $2';
CREATE OR REPLACE FUNCTION dec_sub(numeric, numeric) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT $1 - $2';
CREATE OR REPLACE FUNCTION dec_mul(numeric, numeric) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT $1 * $2';
CREATE OR REPLACE FUNCTION dec_div(numeric, numeric) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT round($1, 27) / $2';
CREATE OR REPLACE FUNCTION dec_cmp(numeric, numeric) RETURNS integer LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT CASE WHEN $1 < $2 THEN -1 WHEN $1 = $2 THEN 0 WHEN $1 > $2 THEN 1 END';
CREATE OR REPLACE FUNCTION dec_round(numeric, integer) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS 'SELECT round($1, $2)';
CREATE OR REPLACE FUNCTION date_ts(bigint) RETURNS timestamp LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT timestamp '0001-01-01' + make_interval(days => ($1 / 86400)::int, secs => ($1 % 86400)::int) $$;
CREATE OR REPLACE FUNCTION ts_date(timestamp) RETURNS bigint LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT extract(epoch FROM $1)::bigint + 62135596800 $$;
CREATE OR REPLACE FUNCTION date_trunc(bigint, text) RETURNS bigint LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE $2
  WHEN 'секунда' THEN $1 WHEN 'минута' THEN $1 - $1 % 60 WHEN 'час' THEN $1 - $1 % 3600 WHEN 'день' THEN $1 - $1 % 86400
  WHEN 'неделя' THEN $1 - $1 % 604800 WHEN 'декада' THEN $1 - $1 % 86400 - 86400 * (extract(day FROM date_ts($1))::int - 1 - 10 * LEAST((extract(day FROM date_ts($1))::int - 1) / 10, 2)) WHEN 'месяц' THEN ts_date(date_trunc('month', date_ts($1)))
  WHEN 'квартал' THEN ts_date(date_trunc('quarter', date_ts($1)))
  WHEN 'полугодие' THEN ts_date(date_trunc('year', date_ts($1)) + CASE WHEN extract(month FROM date_ts($1)) > 6 THEN interval '6 months' ELSE interval '0' END)
  WHEN 'год' THEN ts_date(date_trunc('year', date_ts($1))) END $$;
CREATE OR REPLACE FUNCTION date_next(bigint, text) RETURNS bigint LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE $2
  WHEN 'секунда' THEN $1 + 1 WHEN 'минута' THEN date_trunc($1, $2) + 60 WHEN 'час' THEN date_trunc($1, $2) + 3600
  WHEN 'день' THEN date_trunc($1, $2) + 86400 WHEN 'неделя' THEN date_trunc($1, $2) + 604800
  WHEN 'декада' THEN CASE WHEN extract(day FROM date_ts($1)) > 20 THEN ts_date(date_trunc('month', date_ts($1)) + interval '1 month') ELSE date_trunc($1, $2) + 864000 END
  WHEN 'месяц' THEN ts_date(date_ts(date_trunc($1, $2)) + interval '1 month') WHEN 'квартал' THEN ts_date(date_ts(date_trunc($1, $2)) + interval '3 months')
  WHEN 'полугодие' THEN ts_date(date_ts(date_trunc($1, $2)) + interval '6 months') WHEN 'год' THEN ts_date(date_ts(date_trunc($1, $2)) + interval '1 year') END $$;
CREATE OR REPLACE FUNCTION date_part(bigint, text) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE $2
  WHEN 'год' THEN extract(year FROM date_ts($1)) WHEN 'месяц' THEN extract(month FROM date_ts($1)) WHEN 'день' THEN extract(day FROM date_ts($1))
  WHEN 'квартал' THEN extract(quarter FROM date_ts($1)) WHEN 'деньгода' THEN extract(doy FROM date_ts($1)) WHEN 'деньнедели' THEN extract(isodow FROM date_ts($1))
  WHEN 'неделя' THEN $1 / 604800 - date_trunc($1, 'год') / 604800 + 1
  WHEN 'час' THEN $1 % 86400 / 3600 WHEN 'минута' THEN $1 % 3600 / 60 ELSE $1 % 60 END $$;
CREATE OR REPLACE FUNCTION date_add(bigint, text, numeric) RETURNS bigint LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE $2
  WHEN 'секунда' THEN $1 + $3::bigint WHEN 'минута' THEN $1 + 60 * $3::bigint WHEN 'час' THEN $1 + 3600 * $3::bigint WHEN 'день' THEN $1 + 86400 * $3::bigint
  WHEN 'неделя' THEN $1 + 604800 * $3::bigint WHEN 'декада' THEN $1 + 864000 * $3::bigint
  ELSE ts_date(date_ts($1) + make_interval(months => ($3 * CASE $2 WHEN 'месяц' THEN 1 WHEN 'квартал' THEN 3 WHEN 'полугодие' THEN 6 ELSE 12 END)::int)) END $$;
CREATE OR REPLACE FUNCTION date_diff(bigint, bigint, text) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE $3
  WHEN 'секунда' THEN $2 - $1 WHEN 'минута' THEN $2 / 60 - $1 / 60 WHEN 'час' THEN $2 / 3600 - $1 / 3600 WHEN 'день' THEN $2 / 86400 - $1 / 86400 WHEN 'неделя' THEN $2 / 604800 - $1 / 604800
  WHEN 'месяц' THEN (date_part($2, 'год') - date_part($1, 'год')) * 12 + date_part($2, 'месяц') - date_part($1, 'месяц')
  WHEN 'квартал' THEN (date_part($2, 'год') - date_part($1, 'год')) * 4 + date_part($2, 'квартал') - date_part($1, 'квартал')
  WHEN 'год' THEN date_part($2, 'год') - date_part($1, 'год') END $$;
CREATE OR REPLACE FUNCTION like_set(m text, s text, e text) RETURNS boolean LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE AS $$
  DECLARE o text := '***:(?s)^(?:'; i int := 1; c text; n int; b text;
  BEGIN
    IF m IS NULL OR s IS NULL OR e IS NULL THEN RETURN NULL; END IF;
    WHILE i <= length(m) LOOP
      c := substr(m, i, 1);
      IF c = substr(e, 1, 1) THEN
        IF i = length(m) THEN RETURN FALSE; END IF;
        o := o || regexp_replace(substr(m, i + 1, 1), '([^[:alnum:][:space:]_])', '\\\1'); i := i + 2; CONTINUE;
      END IF;
      IF c = '[' THEN
        b := CASE WHEN substr(m, i + 1, 1) = '^' THEN '[^' ELSE '[' END;
        n := strpos(substr(m, i + length(b) + 1), ']');
        IF n > 0 THEN
          o := o || b || regexp_replace(substr(m, i + length(b), n), '([]\\[^])', '\\\1', 'g') || ']'; i := i + length(b) + n + 1; CONTINUE;
        END IF;
      END IF;
      o := o || CASE c WHEN '%' THEN '.*' WHEN '_' THEN '.' ELSE regexp_replace(c, '([^[:alnum:][:space:]_])', '\\\1') END;
      i := i + 1;
    END LOOP;
    RETURN s COLLATE "C" ~ (o || ')$');
  END $$;
CREATE OR REPLACE FUNCTION mark(text) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT convert_to($1, 'UTF8') || CASE WHEN octet_length(convert_to($1, 'UTF8')) = 32 THEN '\x00'::bytea ELSE ''::bytea END $$;
CREATE OR REPLACE FUNCTION unmark(bytea, text) RETURNS text LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT CASE WHEN octet_length($1) IN (0, 32) THEN NULL
  WHEN get_byte($1, 0) <> ascii($2) THEN NULL WHEN octet_length($1) = 33 AND get_byte($1, 32) = 0 THEN convert_from(substr($1, 2, 31), 'UTF8') ELSE convert_from(substr($1, 2), 'UTF8') END $$;
CREATE OR REPLACE FUNCTION type_code(bytea) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT mark('Y' || CASE octet_length($1) WHEN 0 THEN 'U' WHEN 32 THEN encode(substr($1, 1, 16), 'hex') ELSE chr(get_byte($1, 0)) END) $$;
CREATE OR REPLACE FUNCTION mix_n(numeric) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT mark('N' || trim_scale($1)::text) $$;
CREATE OR REPLACE FUNCTION mix_s(text) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT mark('S' || $1) $$;
CREATE OR REPLACE FUNCTION mix_d(bigint) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT mark('D' || $1::text) $$;
CREATE OR REPLACE FUNCTION mix_b(boolean) RETURNS bytea LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT mark('B' || $1::int::text) $$;
CREATE OR REPLACE FUNCTION unmix_n(bytea) RETURNS numeric LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT unmark($1, 'N')::numeric $$;
CREATE OR REPLACE FUNCTION unmix_s(bytea) RETURNS text LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT unmark($1, 'S') $$;
CREATE OR REPLACE FUNCTION unmix_d(bytea) RETURNS bigint LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT unmark($1, 'D')::bigint $$;
CREATE OR REPLACE FUNCTION unmix_b(bytea) RETURNS boolean LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$ SELECT unmark($1, 'B') = '1' $$;
"#;

/// PostgreSQL cuts a name at 63 bytes, 31 Cyrillic letters: a longer one gets a hash at the end.
pub fn short(n: &str) -> String {
    if n.len() <= 63 { return n.to_string(); }
    // FNV-1a: must not change between versions of the program
    let h = n.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let mut end = 46;
    while !n.is_char_boundary(end) { end -= 1; }
    format!("{}_{h:016x}", &n[..end])
}
/// The same statement in the dialect of PostgreSQL, and the parameters it uses in their order.
fn translate(sql: &str, p: &[Sql]) -> (String, Vec<usize>) {
    let (mut o, mut used) = (String::with_capacity(sql.len() + 32), vec![]);
    let mut s = sql;
    while let Some(c) = s.chars().next() {
        // a quote inside a literal or a name is doubled, so the next piece starts with a quote and is copied too
        let quoted = |s: &str, q: char| s[1..].find(q).map_or(s.len(), |i| i + 2);
        if c == '"' {
            let n = quoted(s, '"');
            let _ = write!(o, "\"{}\"", short(s[1..n].trim_end_matches('"')));
            s = &s[n..];
        } else if c == '\'' {
            let n = quoted(s, '\'');
            o += &s[..n];
            s = &s[n..];
        } else if s.starts_with("x'") && !o.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            let n = 1 + quoted(&s[1..], '\'');
            let _ = write!(o, "'\\x{}::bytea", &s[2..n]);
            s = &s[n..];
        } else if c == '?' {
            let n = s[1..].find(|c: char| !c.is_ascii_digit()).map_or(s.len(), |i| i + 1);
            let i = s[1..n].parse::<usize>().unwrap_or(0).wrapping_sub(1);
            let ty = match p.get(i) { Some(Sql::Bool(_)) => "boolean", Some(Sql::Int(_)) => "bigint", Some(Sql::Num(_)) => "numeric", Some(Sql::Text(_)) => "text", Some(Sql::Blob(_)) => "bytea", _ => "" };
            if ty.is_empty() { o += "NULL"; } else {
                let k = used.iter().position(|u| *u == i).unwrap_or_else(|| { used.push(i); used.len() - 1 });
                let _ = write!(o, "${}::{ty}", k + 1);
            }
            s = &s[n..];
        } else if let Some((a, b)) = [(" COLLATE DEC", ""), ("dec_sum(", "sum("), ("dec_avg(", "avg("), ("temp.vt", "pg_temp.vt")].iter().find(|x| s.starts_with(x.0)) {
            o += b;
            s = &s[a.len()..];
        } else {
            o.push(c);
            s = &s[c.len_utf8()..];
        }
    }
    (o, used)
}
fn err(x: postgres::Error) -> String {
    use postgres::error::SqlState as S;
    let Some(d) = x.as_db_error() else { return e(&x) };
    match d.code() {
        c if *c == S::LOCK_NOT_AVAILABLE => crate::db::BUSY.into(),
        c if *c == S::T_R_DEADLOCK_DETECTED => crate::db::CROSS.into(),
        c if *c == S::IN_FAILED_SQL_TRANSACTION => "В данной транзакции уже происходили ошибки".into(),
        _ => e(d.message()),
    }
}
impl Pg {
    pub fn open(url: &str) -> R<Pg> {
        let mut client = Client::connect(url, NoTls).map_err(err)?;
        // the lock: two programs that start together would replace the same functions
        client.batch_execute(&format!("SET client_min_messages = warning; BEGIN; SELECT pg_advisory_xact_lock(1163021131); {SETUP} COMMIT;")).map_err(err)?;
        Ok(Pg { client: RefCell::new(client), cache: Default::default() })
    }
    pub fn token(&self) -> postgres::CancelToken { self.client.borrow().cancel_token() }
    pub fn batch(&self, sql: &str) -> R<()> { self.client.borrow_mut().batch_execute(&translate(sql, &[]).0).map_err(err) }
    fn with<T>(&self, sql: &str, p: &[Sql], f: impl FnOnce(&mut Client, &Statement, &[&(dyn ToSql + Sync)]) -> Result<T, postgres::Error>) -> R<T> {
        let (sql, used) = translate(sql, p);
        let args: Vec<&(dyn ToSql + Sync)> = used.iter().map(|i| match &p[*i] {
            Sql::Bool(b) => b as &(dyn ToSql + Sync), Sql::Int(i) => i, Sql::Num(n) => n, Sql::Text(s) => s, Sql::Blob(b) => b,
            Sql::Null => unreachable!("NULL is written into the text"),
        }).collect();
        let mut c = self.client.borrow_mut();
        let known = self.cache.borrow().get(&sql).cloned();
        let st = match known {
            Some(s) => s,
            None => {
                let s = c.prepare(&sql).map_err(err)?;
                // a temporary table has other columns the next time
                if !sql.contains("pg_temp.") {
                    let mut k = self.cache.borrow_mut();
                    if k.len() >= 500 { k.clear(); }
                    k.insert(sql, s.clone());
                }
                s
            }
        };
        f(&mut c, &st, &args).map_err(err)
    }
    pub fn run(&self, sql: &str, p: &[Sql]) -> R<u64> { self.with(sql, p, |c, s, a| c.execute(s, a)) }
    pub fn rows(&self, sql: &str, p: &[Sql]) -> R<Vec<Vec<Sql>>> {
        let rows = self.with(sql, p, |c, s, a| c.query(s, a))?;
        rows.iter().map(|r| (0..r.len()).map(|i| {
            let t = r.columns()[i].type_();
            Ok(match *t {
                Type::BOOL => r.try_get::<_, Option<bool>>(i).map_err(err)?.map(Sql::Bool),
                Type::INT4 => r.try_get::<_, Option<i32>>(i).map_err(err)?.map(|n| Sql::Int(n.into())),
                Type::INT8 => r.try_get::<_, Option<i64>>(i).map_err(err)?.map(Sql::Int),
                Type::NUMERIC => r.try_get::<_, Option<Decimal>>(i).map_err(err)?.map(Sql::Num),
                Type::TEXT => r.try_get::<_, Option<String>>(i).map_err(err)?.map(Sql::Text),
                Type::BYTEA => r.try_get::<_, Option<Vec<u8>>>(i).map_err(err)?.map(Sql::Blob),
                _ => return Err(format!("СУБД: неизвестный тип {t}")),
            }.unwrap_or(Sql::Null))
        }).collect()).collect()
    }
}
#[test]
fn translation() {
    let (s, u) = translate("SELECT MAX(\"a\" COLLATE DEC), ' ?1 dec_sum(' FROM temp.vt0 WHERE x = x'0aff' AND b = ?2 AND c = ?1 AND d = ?3 AND e = ?2", &[Sql::Int(1), Sql::Num(2.into()), Sql::Null]);
    assert_eq!(s, "SELECT MAX(\"a\"), ' ?1 dec_sum(' FROM pg_temp.vt0 WHERE x = '\\x0aff'::bytea AND b = $1::numeric AND c = $2::bigint AND d = NULL AND e = $1::numeric");
    assert_eq!(u, [1, 0]);
    let long = "РегистрНакопления_ОченьДлинноеИмяРегистра";
    assert!(short(long).len() <= 63 && short(long) != short(&format!("{long}2")));
}
