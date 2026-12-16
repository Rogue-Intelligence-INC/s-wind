//! Delivery **provenance** + forced PENDING / disclaimer pages.
//!
//! Every materialised delivery directory should carry:
//! - `PENDING.md` — Not-computed / AHJ scope (never omit)
//! - `DISCLAIMER.md` — planning-envelope legal/product notice
//! - `provenance.json` — library paths, identity checks, pending, artifact hashes

use super::hashutil::{hmac_sha256_hex, sha256_hex};
use super::schema::SolutionBundle;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PROVENANCE_SCHEMA: &str = "swind.provenance.v1";

#[derive(Debug, Clone, Serialize)]
pub struct LibraryCheckEntry {
    pub path: String,
    pub ok: bool,
    pub constants: Option<usize>,
    pub identities: Option<usize>,
    pub pending_scope_ids: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArtifactHash {
    pub path: String,
    pub sha256_hex: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Provenance {
    pub schema: &'static str,
    pub run_key: String,
    pub pack_id: String,
    pub customer_id: String,
    pub case_id: String,
    pub pending_scope: Vec<String>,
    pub standards_priority: Vec<String>,
    pub library_paths: Vec<String>,
    pub pipeline_manifest: Option<String>,
    pub library_checks: Vec<LibraryCheckEntry>,
    pub artifact_hashes: Vec<ArtifactHash>,
    /// Optional HMAC-SHA256 over canonical provenance body (env `SWIND_SIGNING_KEY`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<DeliverySignature>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeliverySignature {
    pub alg: &'static str,
    pub key_id: String,
    pub sig_hex: String,
}

/// Run plug-in self-tests for libraries listed on the bundle (best-effort; missing file → error entry).
pub fn library_checks_for_bundle(bundle: &SolutionBundle) -> Vec<LibraryCheckEntry> {
    let mut out = Vec::new();
    for path in &bundle.library_paths {
        match crate::industry::check_plug_in(path) {
            Ok(rep) => out.push(LibraryCheckEntry {
                path: path.clone(),
                ok: true,
                constants: Some(rep.value_keys),
                identities: Some(rep.identities),
                pending_scope_ids: rep.not_computed.clone(),
                error: None,
            }),
            Err(e) => out.push(LibraryCheckEntry {
                path: path.clone(),
                ok: false,
                constants: None,
                identities: None,
                pending_scope_ids: vec![],
                error: Some(e),
            }),
        }
    }
    // Also check catalog libraries if bundle paths empty
    if out.is_empty() {
        if let Some(pack) = super::catalog::pack_by_id(&bundle.pack_id) {
            for path in &pack.libraries {
                match crate::industry::check_plug_in(path) {
                    Ok(rep) => out.push(LibraryCheckEntry {
                        path: path.clone(),
                        ok: true,
                        constants: Some(rep.value_keys),
                        identities: Some(rep.identities),
                        pending_scope_ids: rep.not_computed.clone(),
                        error: None,
                    }),
                    Err(e) => out.push(LibraryCheckEntry {
                        path: path.clone(),
                        ok: false,
                        constants: None,
                        identities: None,
                        pending_scope_ids: vec![],
                        error: Some(e),
                    }),
                }
            }
        }
    }
    out
}

pub fn pending_markdown(bundle: &SolutionBundle) -> String {
    let mut md = String::from("# PENDING / Not computed\n\n");
    md.push_str(
        "**This page is mandatory.** Drawings, 3D models, Excel sheets, and AI answers do **not** clear these items.\n\n",
    );
    md.push_str(&format!(
        "- Pack: `{}`\n- Case: `{}/{}`\n\n",
        bundle.pack_id, bundle.customer_id, bundle.case_id
    ));
    if bundle.pending_scope.is_empty() {
        md.push_str("No pack-level PENDING ids on this bundle. Site AHJ / listing evidence may still be required.\n");
    } else {
        md.push_str("| Scope id | Status |\n|---|---|\n");
        for id in &bundle.pending_scope {
            md.push_str(&format!("| `{}` | **PENDING** |\n", id));
        }
    }
    md.push_str("\n## Rule\n\nNever upgrade PENDING to OK / compliant / approved without new external evidence bound into the library.\n");
    md
}

pub fn disclaimer_markdown(bundle: &SolutionBundle) -> String {
    format!(
        r#"# Disclaimer — planning envelope

S-wind delivery for **{pack}** (`{customer}/{case}`).

## What this is
- Algebraic enumeration / screening evidence projected into Excel, drawings, 3D, and AI context.
- SVG/DXF/glTF/OBJ are **schematic planning envelopes** (AABB), not sealed construction documents.
- Connector files (GeoJSON, MPS, BIM JSON, …) are **handoff scaffolds**, not live ERP/CAD pushes.

## What this is not
- Not PE-stamped drawings, AHJ registration, UL listing, or CRN approval.
- Not a substitute for site survey CRS, as-built models, or certified fabrication models.
- Not permission to treat PENDING scope as cleared.

## Authority
The algebraic `SolutionBundle` in `delivery.json` is the source of truth. Floats are display-only.

"#,
        pack = bundle.pack_id,
        customer = bundle.customer_id,
        case = bundle.case_id
    )
}

pub fn hash_file(path: &Path) -> Result<ArtifactHash, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    Ok(ArtifactHash {
        path: path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        sha256_hex: sha256_hex(&data),
        bytes: data.len() as u64,
    })
}

pub fn build_provenance(
    bundle: &SolutionBundle,
    run_key: &str,
    artifact_paths: &[(String, PathBuf)],
) -> Provenance {
    let library_checks = library_checks_for_bundle(bundle);
    let mut artifact_hashes = Vec::new();
    for (rel, abs) in artifact_paths {
        if let Ok(mut h) = hash_file(abs.as_path()) {
            h.path = rel.clone();
            artifact_hashes.push(h);
        }
    }
    let mut prov = Provenance {
        schema: PROVENANCE_SCHEMA,
        run_key: run_key.into(),
        pack_id: bundle.pack_id.clone(),
        customer_id: bundle.customer_id.clone(),
        case_id: bundle.case_id.clone(),
        pending_scope: bundle.pending_scope.clone(),
        standards_priority: bundle.standards_priority.clone(),
        library_paths: bundle.library_paths.clone(),
        pipeline_manifest: bundle.pipeline_manifest.clone(),
        library_checks,
        artifact_hashes,
        signature: None,
        notes: vec![
            "artifact hash algorithm: SHA-256 (lowercase hex).".into(),
            "PENDING.md and DISCLAIMER.md are mandatory companions to drawings/3D/Excel.".into(),
            "library_checks run Industry::check_plug_in when library JSON is present on disk.".into(),
            "Set SWIND_SIGNING_KEY to HMAC-sign provenance (alg=HMAC-SHA256).".into(),
        ],
    };
    prov.signature = maybe_sign_provenance(&prov);
    prov
}

/// Sign a provenance document with HMAC-SHA256 when `SWIND_SIGNING_KEY` is set.
pub fn maybe_sign_provenance(p: &Provenance) -> Option<DeliverySignature> {
    let key = std::env::var("SWIND_SIGNING_KEY").ok()?;
    if key.is_empty() {
        return None;
    }
    let key_id = std::env::var("SWIND_SIGNING_KEY_ID").unwrap_or_else(|_| "default".into());
    // Canonical payload excludes signature field
    let mut unsigned = provenance_to_json(p);
    if let Some(obj) = unsigned.as_object_mut() {
        obj.remove("signature");
    }
    let body = serde_json::to_string(&unsigned).ok()?;
    let sig_hex = hmac_sha256_hex(key.as_bytes(), body.as_bytes());
    Some(DeliverySignature {
        alg: "HMAC-SHA256",
        key_id,
        sig_hex,
    })
}

/// Verify HMAC signature (same env key).
pub fn verify_provenance_signature(p: &Provenance) -> Result<bool, String> {
    let Some(sig) = &p.signature else {
        return Ok(false);
    };
    let key = std::env::var("SWIND_SIGNING_KEY")
        .map_err(|_| "SWIND_SIGNING_KEY not set for verify".to_string())?;
    let mut unsigned = provenance_to_json(p);
    if let Some(obj) = unsigned.as_object_mut() {
        obj.remove("signature");
    }
    let body = serde_json::to_string(&unsigned).map_err(|e| e.to_string())?;
    let expect = hmac_sha256_hex(key.as_bytes(), body.as_bytes());
    Ok(expect == sig.sig_hex)
}

pub fn provenance_to_json(p: &Provenance) -> Value {
    json!(p)
}

/// Compact digest map path → hash for manifests.
pub fn hash_map(p: &Provenance) -> BTreeMap<String, String> {
    p.artifact_hashes
        .iter()
        .map(|a| (a.path.clone(), a.sha256_hex.clone()))
        .collect()
}
