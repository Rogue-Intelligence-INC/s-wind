//! Industry libraries (`knowledge_base/**/*.json`).
//!
//! An optimiser loads its library and calls [`Library::bind`] for every constant it takes from that
//! file. The returned value is the one the model uses, so a missing key stops the run and an edited
//! value changes the result. [`Library::announce`] prints the `library-check:` line the pipeline requires.

use crate::EPR;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(serde::Deserialize)]
struct File { formulas: Vec<Entry> }

#[derive(serde::Deserialize)]
struct Entry {
    id: String,
    #[serde(default)]
    values: HashMap<String, String>,
}

pub struct Library {
    pub path: String,
    pub formulas: usize,
    values: HashMap<(String, String), String>,
    bound: Cell<usize>,
}

impl Library {
    pub fn load(rel: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("industry library {}: {}", rel, e));
        let file: File = serde_json::from_str(&text).unwrap_or_else(|e| panic!("industry library {} schema: {}", rel, e));
        let mut values = HashMap::new();
        for entry in &file.formulas {
            for (key, value) in &entry.values {
                values.insert((entry.id.clone(), key.clone()), value.clone());
            }
        }
        Library { path: rel.to_string(), formulas: file.formulas.len(), values, bound: Cell::new(0) }
    }

    /// Exact rational stored under `id.values[key]`.
    pub fn bind(&self, id: &str, key: &str) -> EPR {
        let raw = self.values.get(&(id.to_string(), key.to_string()))
            .unwrap_or_else(|| panic!("industry library {} has no value {}.{}", self.path, id, key));
        self.bound.set(self.bound.get() + 1);
        let (n, d) = match raw.split_once('/') { Some((n, d)) => (n.trim(), d.trim()), None => (raw.trim(), "1") };
        let n: i128 = n.parse().unwrap_or_else(|_| panic!("bad numerator {}.{} = {}", id, key, raw));
        let d: i128 = d.parse().unwrap_or_else(|_| panic!("bad denominator {}.{} = {}", id, key, raw));
        assert!(d != 0, "zero denominator {}.{}", id, key);
        EPR::from_ratio(n, d)
    }

    /// [`bind`] for a value that is a whole number.
    pub fn bind_i(&self, id: &str, key: &str) -> i128 {
        let v = self.bind(id, key);
        assert!(v.is_integer(), "{}.{} is {}, expected an integer", id, key, v);
        v.to_string().parse().unwrap_or_else(|_| panic!("{}.{} does not fit i128", id, key))
    }

    pub fn announce(&self) {
        println!("library-check: {} — {} formulas, {} constants bound into the model", self.path, self.formulas, self.bound.get());
    }
}
