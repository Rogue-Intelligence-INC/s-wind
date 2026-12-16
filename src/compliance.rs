//! Generic honesty gates for industry libraries, optimiser `data-check` lines, and evidence claims.
//!
//! These rules catch the systemic failure mode where a run prints compliance / registration / listing
//! success (or registers a library entry as Verified) while the knowledge base itself says the item
//! is not computed by the model.

/// Strong claim statuses that assert external grounding beyond the optimiser's declared model.
pub const STRONG_CLAIM_STATUSES: &[&str] = &[
    "measured by us",
    "third-party measured",
    "published specification or quote",
];

pub const CLAIM_STATUSES: &[&str] = &[
    "measured by us",
    "third-party measured",
    "published specification or quote",
    "model prediction",
    "to be validated",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataCheckOutcome {
    Ok,
    Pending,
}

/// True when a library formula `source` declares the entry out of computational scope.
pub fn source_not_computed(source: &str) -> bool {
    source.to_ascii_lowercase().contains("not computed")
}

/// Classify one optimiser `data-check` / `data-check-scope` line.
///
/// Protocol: every such line must end with `: OK` / ` OK` or `: PENDING` / ` PENDING`.
/// A line that ends in OK must not also admit `not computed` (false compliance theater).
pub fn classify_data_check(line: &str) -> Result<DataCheckOutcome, String> {
    let t = line.trim_end();
    let outcome = if ends_with_status(t, "PENDING") {
        DataCheckOutcome::Pending
    } else if ends_with_status(t, "OK") {
        DataCheckOutcome::Ok
    } else {
        return Err(format!(
            "data-check must end with ': OK' or ': PENDING' (got: {})",
            truncate(t, 160)
        ));
    };
    if outcome == DataCheckOutcome::Ok {
        let low = t.to_ascii_lowercase();
        if low.contains("not computed") {
            return Err(format!(
                "data-check ends with OK but admits 'not computed' (got: {})",
                truncate(t, 160)
            ));
        }
    }
    Ok(outcome)
}

fn ends_with_status(line: &str, status: &str) -> bool {
    let colon = format!(": {}", status);
    line.ends_with(&colon) || line.ends_with(&format!(" {}", status))
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// Summarise every `data-check` / `data-check-scope` line in optimiser stdout.
pub fn summarise_data_checks(stdout: &str) -> Result<(usize, usize), String> {
    let mut ok = 0usize;
    let mut pending = 0usize;
    let mut any = false;
    for line in stdout.lines() {
        let t = line.trim_start();
        if !(t.starts_with("data-check ") || t.starts_with("data-check-scope:")) {
            continue;
        }
        any = true;
        match classify_data_check(t)? {
            DataCheckOutcome::Ok => ok += 1,
            DataCheckOutcome::Pending => pending += 1,
        }
    }
    if !any {
        return Err("optimiser printed no data self-check".into());
    }
    if ok == 0 {
        return Err("optimiser printed no data-check that ended with OK".into());
    }
    Ok((ok, pending))
}

/// Every library formula marked Not computed must be acknowledged as PENDING in stdout
/// (`data-check-scope: <ID>: … PENDING` or any `data-check` line that contains `<ID>` and ends PENDING).
pub fn require_not_computed_ack(stdout: &str, not_computed_ids: &[String]) -> Result<(), String> {
    for id in not_computed_ids {
        let acked = stdout.lines().any(|line| {
            let t = line.trim_start();
            if !(t.starts_with("data-check ") || t.starts_with("data-check-scope:")) {
                return false;
            }
            if !t.contains(id.as_str()) {
                return false;
            }
            matches!(classify_data_check(t), Ok(DataCheckOutcome::Pending))
        });
        if !acked {
            return Err(format!(
                "library formula {} is marked Not computed but optimiser never printed a PENDING data-check acknowledging it",
                id
            ));
        }
        // An OK line that names the exact library id is compliance theater.
        let overclaim = stdout.lines().any(|line| {
            let t = line.trim_start();
            if !(t.starts_with("data-check ") || t.starts_with("data-check-scope:")) {
                return false;
            }
            t.contains(id.as_str()) && matches!(classify_data_check(t), Ok(DataCheckOutcome::Ok))
        });
        if overclaim {
            return Err(format!(
                "data-check ends with OK while naming Not-computed library formula {}",
                id
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ClaimView<'a> {
    pub claim: &'a str,
    pub status: &'a str,
    pub basis: &'a str,
}

/// Validate claim status vocabulary and forbid strong statuses that admit non-computation
/// or name a Not-computed library formula id.
pub fn validate_claims(claims: &[ClaimView<'_>], not_computed_ids: &[String]) -> Result<(), String> {
    for c in claims {
        if !CLAIM_STATUSES.contains(&c.status) {
            return Err(format!(
                "claim '{}' has status '{}', expected one of {:?}",
                c.claim, c.status, CLAIM_STATUSES
            ));
        }
        if !STRONG_CLAIM_STATUSES.contains(&c.status) {
            continue;
        }
        let blob = format!("{} {}", c.claim, c.basis).to_ascii_lowercase();
        if blob.contains("not computed") {
            return Err(format!(
                "claim '{}' uses strong status '{}' while admitting 'not computed' — use 'model prediction' or 'to be validated'",
                c.claim, c.status
            ));
        }
        for id in not_computed_ids {
            if blob.contains(&id.to_ascii_lowercase()) {
                return Err(format!(
                    "claim '{}' uses strong status '{}' while naming Not-computed library formula {} — use 'model prediction' or 'to be validated'",
                    c.claim, c.status, id
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_not_computed_detects_marker() {
        assert!(source_not_computed("… Not computed."));
        assert!(source_not_computed("Not computed: listing by a lab"));
        assert!(!source_not_computed("data-checked against Table C-1"));
    }

    #[test]
    fn data_check_ok_and_pending() {
        assert_eq!(
            classify_data_check("data-check units: OK").unwrap(),
            DataCheckOutcome::Ok
        );
        assert_eq!(
            classify_data_check("data-check-scope: CSA_B51_ONTARIO: Not computed — AHJ: PENDING").unwrap(),
            DataCheckOutcome::Pending
        );
        assert_eq!(
            classify_data_check("data-check attenuation (EPA er=5: 3.8) OK").unwrap(),
            DataCheckOutcome::Ok
        );
    }

    #[test]
    fn data_check_rejects_ok_with_not_computed() {
        let err = classify_data_check(
            "data-check CSA B51 registration Not computed: OK",
        )
        .unwrap_err();
        assert!(err.contains("not computed"));
    }

    #[test]
    fn data_check_requires_trailing_status() {
        assert!(classify_data_check("data-check soil v=0.1").is_err());
    }

    #[test]
    fn summarise_counts_and_requires_ok() {
        let stdout = "\
data-check steam table: OK
data-check-scope: CSA_B51_ONTARIO: library marks Not computed: PENDING
OPTIMUM x
";
        assert_eq!(summarise_data_checks(stdout).unwrap(), (1, 1));
        assert!(summarise_data_checks("data-check-scope: X: PENDING\n").is_err());
    }

    #[test]
    fn not_computed_must_be_acked_pending_not_ok() {
        let ids = vec!["CSA_B51_ONTARIO".into()];
        let good = "data-check steam: OK\ndata-check-scope: CSA_B51_ONTARIO: PENDING\n";
        require_not_computed_ack(good, &ids).unwrap();
        let missing = "data-check steam: OK\n";
        assert!(require_not_computed_ack(missing, &ids).is_err());
        let theater = "data-check steam: OK\ndata-check CSA_B51_ONTARIO registration: OK\n";
        assert!(require_not_computed_ack(theater, &ids).is_err());
    }

    #[test]
    fn strong_claim_cannot_admit_not_computed_or_name_id() {
        let ids = vec!["UL_9540".into()];
        validate_claims(
            &[ClaimView {
                claim: "EPA factor matches Table C-1",
                status: "published specification or quote",
                basis: "40 CFR 98",
            }],
            &ids,
        )
        .unwrap();
        assert!(validate_claims(
            &[ClaimView {
                claim: "CRN done",
                status: "published specification or quote",
                basis: "Not computed in this model",
            }],
            &ids,
        )
        .is_err());
        assert!(validate_claims(
            &[ClaimView {
                claim: "UL_9540 listing complete",
                status: "published specification or quote",
                basis: "lab",
            }],
            &ids,
        )
        .is_err());
        validate_claims(
            &[ClaimView {
                claim: "UL_9540 listing remains outside the model",
                status: "to be validated",
                basis: "accredited laboratory",
            }],
            &ids,
        )
        .unwrap();
    }
}
