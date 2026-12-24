// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! The regulatory reporting portal outside world (MKT-8,
//! `../../../design/sentin8-simul8-simulators-design.md` §2.4).
//!
//! `exchange8:regulatory` formats a reportable event per regime (IIROC, CAT,
//! MiFIR, FCA, EMIR, Dodd-Frank) and pushes the formatted report to the portal.
//! The portal is the outside party: it accepts a report and returns an
//! acknowledgement or a rejection. This module serves those answers
//! deterministically so a sandbox environment files a report at the party's
//! own wire.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use crate::handlers::{record_simulated, AppState};

/// A reporting regime the portal accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jurisdiction {
    /// IIROC (Canada).
    Iiroc,
    /// US CAT (consolidated audit trail).
    Cat,
    /// MiFIR (EU).
    Mifir,
    /// FCA (UK).
    Fca,
    /// EMIR (EU derivatives).
    Emir,
    /// Dodd-Frank (US).
    DoddFrank,
}

impl Jurisdiction {
    /// Parse a regime from its wire key.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "iiroc" => Some(Self::Iiroc),
            "cat" => Some(Self::Cat),
            "mifir" => Some(Self::Mifir),
            "fca" => Some(Self::Fca),
            "emir" => Some(Self::Emir),
            "dodd_frank" | "dodd-frank" => Some(Self::DoddFrank),
            _ => None,
        }
    }

    /// The regime's wire key.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::Iiroc => "iiroc",
            Self::Cat => "cat",
            Self::Mifir => "mifir",
            Self::Fca => "fca",
            Self::Emir => "emir",
            Self::DoddFrank => "dodd_frank",
        }
    }
}

/// A report class the portal can receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportClass {
    /// A new order report.
    OrderNew,
    /// An order modify report.
    OrderModify,
    /// An order cancel report.
    OrderCancel,
    /// A trade report.
    Trade,
    /// A quote report.
    Quote,
}

impl ReportClass {
    /// Parse a report class from its wire key.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "order_new" | "new" => Some(Self::OrderNew),
            "order_modify" | "modify" => Some(Self::OrderModify),
            "order_cancel" | "cancel" => Some(Self::OrderCancel),
            "trade" => Some(Self::Trade),
            "quote" => Some(Self::Quote),
            _ => None,
        }
    }

    /// The class's wire key.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Self::OrderNew => "order_new",
            Self::OrderModify => "order_modify",
            Self::OrderCancel => "order_cancel",
            Self::Trade => "trade",
            Self::Quote => "quote",
        }
    }
}

/// The portal's answer to a formatted report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The report was accepted (with a portal reference).
    Acked,
    /// The report was rejected (with a plain-word reason).
    Rejected,
}

impl Answer {
    /// The answer's own word.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Acked => "acked",
            Self::Rejected => "rejected",
        }
    }
}

/// A deterministic answer: a `quote` report is not reportable at CAT, MiFIR or
/// FCA (the exchange8 regulatory core rejects those), while every other class
/// is acknowledged.
#[must_use]
pub fn answer_for(jurisdiction: Jurisdiction, class: ReportClass) -> Answer {
    match (jurisdiction, class) {
        (Jurisdiction::Cat | Jurisdiction::Mifir | Jurisdiction::Fca, ReportClass::Quote) => {
            Answer::Rejected
        }
        _ => Answer::Acked,
    }
}

/// `POST /v1/regulatory/report` - accept one formatted report and answer it
/// (MKT-8).
///
/// # Errors
/// Returns 422 when the jurisdiction, report class or answer scene is unknown.
#[utoipa::path(post, path = "/v1/regulatory/report", tag = "regulatory",
    request_body = serde_json::Value,
    responses((status = 200, description = "The portal's answer"),
              (status = 422, description = "Unknown jurisdiction, class or scene")))]
pub async fn report(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "regulatory").await
    {
        return Err((status, msg));
    }
    let jurisdiction_word = req.get("jurisdiction").and_then(|v| v.as_str()).unwrap_or("iiroc");
    let jurisdiction = Jurisdiction::parse(jurisdiction_word).ok_or((
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("unknown jurisdiction '{jurisdiction_word}'"),
    ))?;
    let class_word = req.get("report_class").and_then(|v| v.as_str()).unwrap_or("trade");
    let class = ReportClass::parse(class_word).ok_or((
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("unknown report class '{class_word}'"),
    ))?;
    // An explicit scene overrides the deterministic default.
    let answer = match req.get("scene").and_then(|v| v.as_str()) {
        Some("acked") | Some("accept") => Answer::Acked,
        Some("rejected") | Some("reject") => Answer::Rejected,
        Some(other) => {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("unknown scene '{other}': expected acked or rejected"),
            ))
        }
        None => answer_for(jurisdiction, class),
    };
    let seq = req.get("seq").and_then(|v| v.as_u64()).unwrap_or(1);
    let ack_ref = format!("REG-{}-{seq}", jurisdiction.key());
    let response = json!({
        "simulator": "regulatory",
        "jurisdiction": jurisdiction.key(),
        "report_class": class.key(),
        "answer": answer.as_str(),
        "ack_reference": ack_ref,
        "sequential": true,
        "simulated": true,
    });
    let run_id = record_simulated(&state, "regulatory", req, response.clone(), answer.as_str()).await;
    let mut out = response;
    out["run_id"] = json!(run_id);
    Ok(Json(out))
}

/// `GET /v1/regulatory/jurisdictions` - the regimes the portal accepts.
#[utoipa::path(get, path = "/v1/regulatory/jurisdictions", tag = "regulatory",
    responses((status = 200, description = "The accepted regimes")))]
pub async fn jurisdictions(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<Value>, (axum::http::StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "regulatory").await
    {
        return Err((status, msg));
    }
    Ok(Json(json!({
        "simulator": "regulatory",
        "jurisdictions": ["iiroc", "cat", "mifir", "fca", "emir", "dodd_frank"],
        "report_classes": ["order_new", "order_modify", "order_cancel", "trade", "quote"],
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_regimes_parse_and_round_trip() {
        for key in ["iiroc", "cat", "mifir", "fca", "emir", "dodd_frank"] {
            let j = Jurisdiction::parse(key).expect("regime parses");
            assert_eq!(j.key(), key);
        }
        assert!(Jurisdiction::parse("unknown").is_none());
    }

    #[test]
    fn a_quote_is_rejected_at_cat_mifir_fca_and_acked_elsewhere() {
        assert_eq!(answer_for(Jurisdiction::Cat, ReportClass::Quote), Answer::Rejected);
        assert_eq!(answer_for(Jurisdiction::Mifir, ReportClass::Quote), Answer::Rejected);
        assert_eq!(answer_for(Jurisdiction::Fca, ReportClass::Quote), Answer::Rejected);
        assert_eq!(answer_for(Jurisdiction::Iiroc, ReportClass::Quote), Answer::Acked);
        assert_eq!(answer_for(Jurisdiction::Cat, ReportClass::Trade), Answer::Acked);
    }

    #[test]
    fn report_classes_parse_and_round_trip() {
        for key in ["order_new", "order_modify", "order_cancel", "trade", "quote"] {
            let c = ReportClass::parse(key).expect("class parses");
            assert_eq!(c.key(), key);
        }
    }
}
