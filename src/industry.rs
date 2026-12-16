//! External industry knowledge libraries — **plug-ins for S-wind computation**.
//!
//! S-wind is the engine (EPR arithmetic, exhaustive search, gates). Files under
//! `knowledge_base/**/*.json` are **external** packs: load them, [`Library::bind`] every
//! constant that enters the model, then compute. Changing a library value changes the
//! numeric result; a missing key or failed identity stops the run.
//!
//! See `knowledge_base/README.md` for the plug-in contract.
//!
//! [`Library::announce`] proves the plug-in is wired:
//! - every `id.key` value slot bound at least once
//! - optional `identities` checked in exact EPR (optional `rel_tol`)
//! - `source` containing "Not computed" → `data-check-scope: … PENDING`
//! - duplicate `id.key` rejected at load

use crate::compliance::source_not_computed;
use crate::EPR;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct File {
    formulas: Vec<Entry>,
    #[serde(default)]
    identities: Vec<IdentityDecl>,
}

#[derive(serde::Deserialize)]
struct Entry {
    id: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    values: HashMap<String, String>,
}

#[derive(serde::Deserialize, Clone)]
struct IdentityDecl {
    name: String,
    lhs: String,
    rhs: String,
    /// Exact rational relative tolerance, e.g. `"1/1000"`. Absent ⇒ exact EPR equality.
    #[serde(default)]
    rel_tol: Option<String>,
}

pub struct Library {
    pub path: String,
    pub formulas: usize,
    /// Formula ids whose library `source` contains "Not computed".
    pub not_computed: Vec<String>,
    /// Total distinct `id.key` value slots in the file.
    pub value_keys: usize,
    values: HashMap<(String, String), EPR>,
    identities: Vec<IdentityDecl>,
    bound_keys: RefCell<HashSet<(String, String)>>,
    bind_calls: Cell<usize>,
}

impl Library {
    pub fn load(rel: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("industry library {}: {}", rel, e));
        let file: File = serde_json::from_str(&text).unwrap_or_else(|e| panic!("industry library {} schema: {}", rel, e));
        let mut values = HashMap::new();
        let mut not_computed = Vec::new();
        for entry in &file.formulas {
            if source_not_computed(&entry.source) {
                not_computed.push(entry.id.clone());
            }
            for (key, raw) in &entry.values {
                let slot = (entry.id.clone(), key.clone());
                if values.contains_key(&slot) {
                    panic!("industry library {} duplicate value {}.{}", rel, entry.id, key);
                }
                values.insert(slot, parse_ratio(raw, &format!("{}.{}", entry.id, key)));
            }
        }
        let value_keys = values.len();
        Library {
            path: rel.to_string(),
            formulas: file.formulas.len(),
            not_computed,
            value_keys,
            values,
            identities: file.identities,
            bound_keys: RefCell::new(HashSet::new()),
            bind_calls: Cell::new(0),
        }
    }

    /// Exact rational stored under `id.values[key]` — the value used in computation.
    pub fn bind(&self, id: &str, key: &str) -> EPR {
        let slot = (id.to_string(), key.to_string());
        let v = self.values.get(&slot)
            .unwrap_or_else(|| panic!("industry library {} has no value {}.{}", self.path, id, key))
            .clone();
        self.bound_keys.borrow_mut().insert(slot);
        self.bind_calls.set(self.bind_calls.get() + 1);
        v
    }

    /// [`bind`] for a value that is a whole number.
    pub fn bind_i(&self, id: &str, key: &str) -> i128 {
        let v = self.bind(id, key);
        assert!(v.is_integer(), "{}.{} is {}, expected an integer", id, key, v);
        v.to_string().parse().unwrap_or_else(|_| panic!("{}.{} does not fit i128", id, key))
    }

    /// Number of distinct value keys bound so far.
    pub fn unique_bound(&self) -> usize {
        self.bound_keys.borrow().len()
    }

    /// All `id.key` slots present in the library file.
    pub fn keys(&self) -> Vec<(String, String)> {
        let mut v: Vec<_> = self.values.keys().cloned().collect();
        v.sort();
        v
    }

    pub fn announce(&self) {
        self.verify_identities();
        self.require_complete_bind();
        let scope = if self.not_computed.is_empty() {
            String::new()
        } else {
            format!(" ({} not computed / scope-only)", self.not_computed.len())
        };
        println!(
            "library-check: {} — {} formulas{}, {}/{} unique constants bound ({} bind calls)",
            self.path,
            self.formulas,
            scope,
            self.unique_bound(),
            self.value_keys,
            self.bind_calls.get()
        );
        for id in &self.not_computed {
            println!(
                "data-check-scope: {}: library marks Not computed — code/registration/listing/staffing not evaluated by this model: PENDING",
                id
            );
        }
    }

    /// Bind every value slot and verify identities — proves the plug-in is computable without a full optimiser.
    pub fn self_test(&self) -> Result<PlugInReport, String> {
        for (id, key) in self.keys() {
            let _ = self.bind(&id, &key);
        }
        self.verify_identities_result()?;
        Ok(self.report(true))
    }

    fn report(&self, bound_complete: bool) -> PlugInReport {
        PlugInReport {
            path: self.path.clone(),
            formulas: self.formulas,
            value_keys: self.value_keys,
            identities: self.identities.len(),
            not_computed: self.not_computed.clone(),
            compute_plug_in: self.value_keys > 0 || !self.not_computed.is_empty(),
            bound_complete,
        }
    }

    fn verify_identities_result(&self) -> Result<(), String> {
        for idn in &self.identities {
            let lhs = eval_expr(&idn.lhs, &self.values)
                .map_err(|e| format!("{} identity '{}': lhs: {}", self.path, idn.name, e))?;
            let rhs = eval_expr(&idn.rhs, &self.values)
                .map_err(|e| format!("{} identity '{}': rhs: {}", self.path, idn.name, e))?;
            match &idn.rel_tol {
                None => {
                    if lhs != rhs {
                        return Err(format!(
                            "{} identity '{}' failed exactly: lhs={} rhs={}",
                            self.path, idn.name, lhs, rhs
                        ));
                    }
                }
                Some(tol_s) => {
                    let tol = parse_ratio(tol_s, &format!("identity {}.rel_tol", idn.name));
                    if tol.is_negative() {
                        return Err(format!("identity '{}' rel_tol must be >= 0", idn.name));
                    }
                    let diff = (lhs.clone() - rhs.clone()).abs();
                    let scale = if lhs.abs() > rhs.abs() { lhs.abs() } else { rhs.abs() };
                    let scale = if scale.is_zero() { EPR::one() } else { scale };
                    if diff > tol * scale {
                        return Err(format!(
                            "{} identity '{}' exceeds rel_tol {}",
                            self.path, idn.name, tol_s
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Result of checking an external industry library as a computation plug-in.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PlugInReport {
    pub path: String,
    pub formulas: usize,
    pub value_keys: usize,
    pub identities: usize,
    pub not_computed: Vec<String>,
    /// True when the file carries bindable values and/or explicit Not-computed scope.
    pub compute_plug_in: bool,
    pub bound_complete: bool,
}

/// Load and self-test one plug-in (parse → bind all keys → identities).
pub fn check_plug_in(rel: &str) -> Result<PlugInReport, String> {
    let lib = Library::load(rel);
    lib.self_test()
}

/// Paths under `knowledge_base/` that are **computation** plug-ins (have ≥1 `values` entry).
pub fn compute_library_paths() -> Result<Vec<String>, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("knowledge_base");
    let mut out = Vec::new();
    collect_compute_json(&root, &root, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_compute_json(dir: &PathBuf, root: &PathBuf, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    for e in entries {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        if p.is_dir() {
            collect_compute_json(&p, root, out)?;
            continue;
        }
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {}", p.display(), e))?;
        let mut nvals = 0usize;
        if let Some(forms) = v.get("formulas").and_then(|x| x.as_array()) {
            for f in forms {
                if let Some(vals) = f.get("values").and_then(|x| x.as_object()) {
                    nvals += vals.len();
                }
            }
        }
        if nvals == 0 {
            continue;
        }
        let rel = p.strip_prefix(root.parent().unwrap_or(root)).unwrap_or(&p);
        out.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(())
}

/// Self-test every computation plug-in under `knowledge_base/`.
pub fn check_all_compute_libraries() -> Result<Vec<PlugInReport>, String> {
    let mut reports = Vec::new();
    for path in compute_library_paths()? {
        reports.push(check_plug_in(&path)?);
    }
    Ok(reports)
}

impl Library {
    fn require_complete_bind(&self) {
        let bound = self.bound_keys.borrow();
        let mut missing: Vec<String> = self.values.keys()
            .filter(|k| !bound.contains(*k))
            .map(|(id, key)| format!("{}.{}", id, key))
            .collect();
        missing.sort();
        if !missing.is_empty() {
            panic!(
                "industry library {}: {} value key(s) never bound into the model (edit drifts silently otherwise): {}",
                self.path,
                missing.len(),
                missing.join(", ")
            );
        }
    }

    fn verify_identities(&self) {
        for idn in &self.identities {
            let lhs = eval_expr(&idn.lhs, &self.values)
                .unwrap_or_else(|e| panic!("industry library {} identity '{}': lhs: {}", self.path, idn.name, e));
            let rhs = eval_expr(&idn.rhs, &self.values)
                .unwrap_or_else(|e| panic!("industry library {} identity '{}': rhs: {}", self.path, idn.name, e));
            match &idn.rel_tol {
                None => {
                    assert!(
                        lhs == rhs,
                        "industry library {} identity '{}' failed exactly: lhs={} rhs={}",
                        self.path, idn.name, lhs, rhs
                    );
                }
                Some(tol_s) => {
                    let tol = parse_ratio(tol_s, &format!("identity {}.rel_tol", idn.name));
                    assert!(!tol.is_negative(), "identity '{}' rel_tol must be >= 0", idn.name);
                    let diff = (lhs.clone() - rhs.clone()).abs();
                    let scale = if lhs.abs() > rhs.abs() { lhs.abs() } else { rhs.abs() };
                    let scale = if scale.is_zero() { EPR::one() } else { scale };
                    assert!(
                        diff <= tol.clone() * scale.clone(),
                        "industry library {} identity '{}' exceeds rel_tol {}: |lhs-rhs|={} scale={} (lhs={} rhs={})",
                        self.path, idn.name, tol_s, diff, scale, lhs, rhs
                    );
                }
            }
            println!("data-check library-identity {}: OK", idn.name);
        }
    }
}

fn parse_ratio(raw: &str, ctx: &str) -> EPR {
    let (n, d) = match raw.split_once('/') {
        Some((n, d)) => (n.trim(), d.trim()),
        None => (raw.trim(), "1"),
    };
    let n: i128 = n.parse().unwrap_or_else(|_| panic!("bad numerator {} = {}", ctx, raw));
    let d: i128 = d.parse().unwrap_or_else(|_| panic!("bad denominator {} = {}", ctx, raw));
    assert!(d != 0, "zero denominator {}", ctx);
    EPR::from_ratio(n, d)
}

/// Minimal exact expression language for library identities:
/// `FormulaId.key`, integer or `n/d` literals, `+ - * /`, parentheses.
fn eval_expr(src: &str, values: &HashMap<(String, String), EPR>) -> Result<EPR, String> {
    let mut p = Parser { src: src.trim(), i: 0, values };
    let v = p.parse_expr()?;
    p.skip();
    if p.i != p.src.len() {
        return Err(format!("trailing input at '{}'", &p.src[p.i..]));
    }
    Ok(v)
}

struct Parser<'a> {
    src: &'a str,
    i: usize,
    values: &'a HashMap<(String, String), EPR>,
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while self.src[self.i..].starts_with(|c: char| c.is_whitespace()) {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.skip();
        self.src[self.i..].chars().next()
    }
    fn bump(&mut self) -> Option<char> {
        self.skip();
        let mut cs = self.src[self.i..].chars();
        let c = cs.next()?;
        self.i += c.len_utf8();
        Some(c)
    }
    fn parse_expr(&mut self) -> Result<EPR, String> {
        let mut v = self.parse_term()?;
        loop {
            match self.peek() {
                Some('+') => { self.bump(); v = v + self.parse_term()?; }
                Some('-') => { self.bump(); v = v - self.parse_term()?; }
                _ => break,
            }
        }
        Ok(v)
    }
    fn parse_term(&mut self) -> Result<EPR, String> {
        let mut v = self.parse_factor()?;
        loop {
            match self.peek() {
                Some('*') => { self.bump(); v = v * self.parse_factor()?; }
                Some('/') => { self.bump(); v = v / self.parse_factor()?; }
                _ => break,
            }
        }
        Ok(v)
    }
    fn parse_factor(&mut self) -> Result<EPR, String> {
        match self.peek() {
            Some('(') => {
                self.bump();
                let v = self.parse_expr()?;
                if self.bump() != Some(')') {
                    return Err("expected ')'".into());
                }
                Ok(v)
            }
            Some('-') => {
                self.bump();
                Ok(-self.parse_factor()?)
            }
            Some(c) if c.is_ascii_digit() => self.parse_number(),
            Some(c) if c.is_ascii_alphabetic() || c == '_' => self.parse_ref(),
            Some(c) => Err(format!("unexpected '{}'", c)),
            None => Err("unexpected end of expression".into()),
        }
    }
    fn parse_number(&mut self) -> Result<EPR, String> {
        let start = self.i;
        while matches!(self.src[self.i..].chars().next(), Some(c) if c.is_ascii_digit()) {
            self.i += 1;
        }
        let num = &self.src[start..self.i];
        self.skip();
        if self.src[self.i..].starts_with('/') {
            let after = self.i + 1;
            let rest = &self.src[after..];
            let den_end = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            if den_end > 0 {
                let after_den = after + den_end;
                let next = self.src[after_den..].chars().find(|c| !c.is_whitespace());
                if !matches!(next, Some(c) if c.is_ascii_alphabetic() || c == '_') {
                    self.i = after_den;
                    let den = &self.src[after..after_den];
                    return Ok(parse_ratio(&format!("{}/{}", num, den), "literal"));
                }
            }
        }
        Ok(parse_ratio(num, "literal"))
    }
    fn parse_ref(&mut self) -> Result<EPR, String> {
        let start = self.i;
        while matches!(self.src[self.i..].chars().next(), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
            self.i += 1;
        }
        let id = &self.src[start..self.i];
        self.skip();
        if self.bump() != Some('.') {
            return Err(format!("expected FormulaId.key after '{}'", id));
        }
        self.skip();
        let k0 = self.i;
        while matches!(self.src[self.i..].chars().next(), Some(c) if c.is_ascii_alphanumeric() || c == '_') {
            self.i += 1;
        }
        if self.i == k0 {
            return Err(format!("missing key after '{}. '", id));
        }
        let key = &self.src[k0..self.i];
        self.values.get(&(id.to_string(), key.to_string()))
            .cloned()
            .ok_or_else(|| format!("unknown value {}.{}", id, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str, &str)]) -> HashMap<(String, String), EPR> {
        pairs.iter().map(|(id, k, v)| ((id.to_string(), k.to_string()), parse_ratio(v, k))).collect()
    }

    #[test]
    fn eval_exact_identity() {
        let v = map(&[("P", "od", "100"), ("P", "t", "10"), ("P", "id", "80")]);
        let lhs = eval_expr("P.id", &v).unwrap();
        let rhs = eval_expr("P.od - 2 * P.t", &v).unwrap();
        assert_eq!(lhs, rhs);
    }

    #[test]
    fn eval_ratio_literal_vs_division() {
        let v = map(&[("G", "a", "181/1000"), ("G", "b", "5306/100"), ("G", "c", "29307107/100000")]);
        let approx = eval_expr("G.b / G.c", &v).unwrap();
        let named = eval_expr("G.a", &v).unwrap();
        let diff = (approx - named.clone()).abs() / named.abs();
        assert!(diff < EPR::from_ratio(1, 1000));
        assert_eq!(eval_expr("2/5", &v).unwrap(), EPR::from_ratio(2, 5));
    }

    #[test]
    fn steam_library_identities_and_complete_bind() {
        let lib = Library::load("knowledge_base/engineering/steam_electrification.json");
        assert_eq!(lib.value_keys, 22);
        for (id, key) in lib.keys() {
            let _ = lib.bind(&id, &key);
        }
        lib.verify_identities();
        lib.require_complete_bind();
    }

    #[test]
    fn all_compute_plug_ins_self_test() {
        let reports = check_all_compute_libraries().expect("compute plug-ins");
        assert!(!reports.is_empty());
        for r in &reports {
            assert!(r.compute_plug_in, "{}", r.path);
            assert!(r.bound_complete, "{}", r.path);
            assert!(r.value_keys > 0, "{}", r.path);
        }
    }

    fn assert_category_index(kind: &str, min_count: usize) {
        let index_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("knowledge_base")
            .join(kind)
            .join("INDEX.json");
        let text = std::fs::read_to_string(&index_path)
            .unwrap_or_else(|e| panic!("{}: {}", index_path.display(), e));
        let v: serde_json::Value = serde_json::from_str(&text).expect("index json");
        let paths = v.get("paths").and_then(|x| x.as_array()).expect("paths");
        assert!(
            paths.len() >= min_count,
            "{}: expected >= {} packs, got {}",
            kind,
            min_count,
            paths.len()
        );
        for p in paths {
            let rel = p.as_str().expect("path str");
            let report = check_plug_in(rel).unwrap_or_else(|e| panic!("{}: {}", rel, e));
            assert!(report.bound_complete, "{}", rel);
            assert!(report.value_keys > 0, "{}", rel);
        }
    }

    #[test]
    fn all_cs_packs_self_test() {
        assert_category_index("cs", 8);
    }

    #[test]
    fn all_or_data_quality_packs_self_test() {
        assert_category_index("or", 5);
        assert_category_index("data", 5);
        assert_category_index("quality", 4);
    }

    #[test]
    fn all_extra_category_packs_self_test() {
        assert_category_index("edu", 3);
        assert_category_index("finance_ops", 3);
        assert_category_index("reliability", 3);
        assert_category_index("logistics_net", 3);
        assert_category_index("design_doe", 3);
        assert_category_index("climate_acct", 3);
    }

    #[test]
    fn all_subject_packs_self_test() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("knowledge_base/subjects");
        let index_path = root.join("INDEX.json");
        let text = std::fs::read_to_string(&index_path).expect("subjects/INDEX.json");
        let v: serde_json::Value = serde_json::from_str(&text).expect("index json");
        let paths = v.get("paths").and_then(|x| x.as_array()).expect("paths");
        assert!(paths.len() >= 40, "expected a full subject catalog");
        for p in paths {
            let rel = p.as_str().expect("path str");
            let report = check_plug_in(rel).unwrap_or_else(|e| panic!("{}: {}", rel, e));
            assert!(report.bound_complete, "{}", rel);
            assert!(report.value_keys > 0, "{}", rel);
        }
    }
}
