//! Generic **site-data ingest** — overlay CRS / activity / scan rows onto a delivery directory.
//!
//! Hosts drop files under `inbound/` or pass paths to `swind ingest …`. Overlays are merged into
//! `site_overlay.json` (never silently clear PENDING).

use serde::Serialize;
use serde_json::{json, Map, Value};
use std::path::Path;

pub const OVERLAY_SCHEMA: &str = "swind.site_overlay.v1";

#[derive(Debug, Clone, Serialize)]
pub struct IngestReport {
    pub schema: &'static str,
    pub overlay_path: String,
    pub sources: Vec<String>,
    pub notes: Vec<String>,
}

/// Merge optional GeoJSON / activity CSV / WMS CSV into `dir/site_overlay.json`.
pub fn ingest_site_data(
    dir: &Path,
    geojson: Option<&Path>,
    activity_csv: Option<&Path>,
    wms_csv: Option<&Path>,
) -> Result<IngestReport, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let overlay_path = dir.join("site_overlay.json");
    let mut root = if overlay_path.exists() {
        serde_json::from_str(&std::fs::read_to_string(&overlay_path).map_err(|e| e.to_string())?)
            .unwrap_or_else(|_| json!({}))
    } else {
        json!({})
    };
    let obj = root.as_object_mut().unwrap();
    obj.insert("schema".into(), json!(OVERLAY_SCHEMA));
    obj.insert(
        "note".into(),
        json!("Site overlays do not clear PENDING / AHJ scope."),
    );

    let mut sources = Vec::new();
    let mut notes = Vec::new();

    if let Some(p) = geojson {
        let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {}", p.display(), e))?;
        let text = text.trim_start_matches('\u{feff}');
        let gj: Value = serde_json::from_str(text)
            .map_err(|e| format!("{}: parse geojson: {}", p.display(), e))?;
        let crs = extract_crs(&gj);
        obj.insert("geojson".into(), gj);
        if let Some(c) = crs {
            obj.insert("crs".into(), json!(c));
            notes.push(format!("CRS from GeoJSON: {}", c));
        } else {
            notes.push("GeoJSON had no CRS — treat coordinates as schematic until set.".into());
        }
        sources.push(p.display().to_string());
        // Copy into inbound for audit
        let inbound = dir.join("inbound");
        std::fs::create_dir_all(&inbound).ok();
        let _ = std::fs::copy(p, inbound.join("survey.geojson"));
    }

    if let Some(p) = activity_csv {
        let rows = parse_csv_table(p)?;
        obj.insert("activity".into(), json!(rows));
        sources.push(p.display().to_string());
        notes.push(format!("Activity rows: {}", rows.len()));
        let inbound = dir.join("inbound");
        std::fs::create_dir_all(&inbound).ok();
        let _ = std::fs::copy(p, inbound.join("activity.csv"));
    }

    if let Some(p) = wms_csv {
        let rows = parse_csv_table(p)?;
        obj.insert("wms_scans".into(), json!(rows));
        sources.push(p.display().to_string());
        notes.push(format!("WMS/scan rows: {}", rows.len()));
        let inbound = dir.join("inbound");
        std::fs::create_dir_all(&inbound).ok();
        let _ = std::fs::copy(p, inbound.join("wms_scans.csv"));
    }

    obj.insert("sources".into(), json!(sources));
    obj.insert("notes".into(), json!(notes));

    std::fs::write(
        &overlay_path,
        serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(IngestReport {
        schema: OVERLAY_SCHEMA,
        overlay_path: overlay_path.display().to_string(),
        sources,
        notes,
    })
}

fn extract_crs(gj: &Value) -> Option<String> {
    if let Some(s) = gj.pointer("/crs/properties/name").and_then(|v| v.as_str()) {
        return Some(s.to_string());
    }
    if let Some(s) = gj.get("crs").and_then(|v| v.as_str()) {
        return Some(s.to_string());
    }
    // Feature properties crs
    if let Some(feats) = gj.get("features").and_then(|v| v.as_array()) {
        for f in feats {
            if let Some(s) = f.pointer("/properties/crs").and_then(|v| v.as_str()) {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn parse_csv_table(path: &Path) -> Result<Vec<Map<String, Value>>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| format!("{}: empty CSV", path.display()))?;
    let cols: Vec<String> = split_csv_line(header);
    let mut rows = Vec::new();
    for line in lines {
        let cells = split_csv_line(line);
        let mut m = Map::new();
        for (i, col) in cols.iter().enumerate() {
            m.insert(col.clone(), json!(cells.get(i).cloned().unwrap_or_default()));
        }
        rows.push(m);
    }
    Ok(rows)
}

fn split_csv_line(line: &str) -> Vec<String> {
    // Minimal CSV (no nested quotes gymnastics beyond doubled quotes)
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_q && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_q = !in_q;
                }
            }
            ',' if !in_q => {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}
