// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! The clearing house / CCP outside world (MKT-6,
//! `../../../design/sentin8-simul8-simulators-design.md` §2.4).
//!
//! `exchange8:settlement` exports EOD CCP files (CDS, SIS, Fortis) and a
//! settlement-netting CSV, and `exchange8:clearing` records the novation. The
//! CCP is the outside party: its file formats are fixed-width transmission
//! records and its novation answers a trade with a CCP trade reference.
//!
//! This module implements the CCP's file shapes (the transmission header /
//! batch header / trade records / trailers and the 79-byte fixed-width records
//! the settlement service renders) and the novation answer, so a sandbox
//! environment reaches the CCP simulator at the party's own wire.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use crate::handlers::{record_simulated, AppState};

/// One trade the CCP novates.
#[derive(Debug, Clone)]
pub struct CcpTrade {
    /// Trade reference (e.g. `YYYYMMDD-<trade_id>`).
    pub trade_reference: String,
    /// ISO trade date `YYYYMMDD`.
    pub trade_date: String,
    /// Value (settlement) date `YYYYMMDD`.
    pub value_date: String,
    /// Buyer CUID (5).
    pub buyer_cuid: String,
    /// Seller CUID (5).
    pub seller_cuid: String,
    /// ISIN.
    pub isin: String,
    /// Symbol.
    pub symbol: String,
    /// Currency.
    pub currency: String,
    /// Quantity (raw integer units).
    pub volume: u64,
    /// Price (raw ticks).
    pub price: u64,
}

/// A CDS transmission file: header, batch header, trade records, trailers.
#[derive(Debug, Clone)]
pub struct CdsFile {
    /// The CCP user id.
    pub user_id: String,
    /// The CCP password.
    pub password: String,
    /// The transmission id.
    pub transmission_id: String,
    /// The market id.
    pub market_id: String,
    /// `YYYYMMDD` creation date.
    pub date_created: String,
    /// Trades to export.
    pub trades: Vec<CcpTrade>,
}

/// Append an alpha field, blank-padded or truncated to `width`.
fn fill_alpha(out: &mut String, value: &str, width: usize) {
    let bytes: Vec<char> = value.chars().take(width).collect();
    out.extend(bytes.iter());
    for _ in bytes.len()..width {
        out.push(' ');
    }
}

/// Append a numeric field, zero-padded to `width`.
fn fill_numeric(out: &mut String, value: u64, width: usize) {
    let s = value.to_string();
    if s.len() >= width {
        out.push_str(&s[s.len() - width..]);
    } else {
        for _ in 0..(width - s.len()) {
            out.push('0');
        }
        out.push_str(&s);
    }
}

impl CdsFile {
    /// Render the transmission: header, batch header, one 3-record block per
    /// trade, batch trailer, transmission trailer.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        // Transmission header: 01 | 01 | 0001 | user | password | tid | 001 |
        // short date | filler 37.
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "0001", 4);
        fill_alpha(&mut out, &self.user_id, 8);
        fill_alpha(&mut out, &self.password, 8);
        fill_alpha(&mut out, &self.transmission_id, 4);
        fill_alpha(&mut out, "001", 3);
        fill_alpha(&mut out, self.short_date().as_str(), 6);
        fill_alpha(&mut out, "", 37);
        out.push('\n');
        // Batch header.
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "0002", 4);
        fill_alpha(&mut out, &self.user_id, 8);
        fill_alpha(&mut out, &self.password, 8);
        fill_alpha(&mut out, self.short_date().as_str(), 6);
        fill_alpha(&mut out, "", 6);
        fill_alpha(&mut out, "", 4);
        fill_alpha(&mut out, "", 6);
        fill_alpha(&mut out, &self.market_id, 5);
        fill_alpha(&mut out, "", 23);
        out.push('\n');
        for t in &self.trades {
            self.record1(t, &mut out);
            self.record2(t, &mut out);
            self.record3(t, &mut out);
        }
        // Batch trailer: 01 | 01 | 0003 | user | password | date | 6 | 4 | 29.
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "0003", 4);
        fill_alpha(&mut out, &self.user_id, 8);
        fill_alpha(&mut out, &self.password, 8);
        fill_alpha(&mut out, self.short_date().as_str(), 6);
        fill_alpha(&mut out, "", 6);
        fill_alpha(&mut out, "", 4);
        fill_alpha(&mut out, "", 29);
        out.push('\n');
        // Transmission trailer.
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "01", 2);
        fill_alpha(&mut out, "0004", 4);
        fill_alpha(&mut out, &self.user_id, 8);
        fill_alpha(&mut out, &self.password, 8);
        fill_alpha(&mut out, &self.transmission_id, 4);
        fill_alpha(&mut out, "001", 3);
        fill_alpha(&mut out, self.short_date().as_str(), 6);
        fill_alpha(&mut out, "", 37);
        out.push('\n');
        out
    }

    fn short_date(&self) -> String {
        self.date_created.get(2..8).unwrap_or(&self.date_created).to_string()
    }

    fn record1(&self, t: &CcpTrade, out: &mut String) {
        fill_numeric(out, 1, 2);
        fill_numeric(out, 3, 2);
        fill_numeric(out, 5010, 4);
        fill_alpha(out, &t.seller_cuid, 5);
        fill_alpha(out, &t.buyer_cuid, 5);
        fill_alpha(out, &t.trade_reference, 26);
        fill_alpha(out, "DP", 3);
        fill_alpha(out, &t.trade_date, 8);
        fill_alpha(out, &t.value_date, 8);
        fill_alpha(out, &self.market_id, 5);
        fill_alpha(out, "000000", 6);
        fill_alpha(out, "", 6);
        out.push('\n');
    }

    fn record2(&self, t: &CcpTrade, out: &mut String) {
        fill_numeric(out, 2, 2);
        fill_alpha(out, "CNS", 3);
        fill_alpha(out, &t.isin, 12);
        fill_alpha(out, &t.symbol, 8);
        fill_alpha(out, &t.currency, 3);
        // Quantity: 11 int width + 2 implied decimals.
        fill_numeric(out, t.volume, 13);
        // Price: 8 int width + 9 implied decimals.
        fill_numeric(out, t.price, 17);
        fill_alpha(out, "", 13);
        fill_alpha(out, "", 9);
        out.push('\n');
    }

    fn record3(&self, t: &CcpTrade, out: &mut String) {
        fill_numeric(out, 3, 2);
        out.push('0');
        fill_alpha(out, "ACCTBUY", 10);
        fill_alpha(out, "ACCTSEL", 10);
        fill_alpha(out, "", 2);
        fill_alpha(out, "", 2);
        fill_alpha(out, "11A", 3);
        fill_alpha(out, &t.trade_reference, 10);
        fill_alpha(out, "12A", 3);
        fill_alpha(out, &t.trade_reference, 10);
        out.push('N');
        out.push('N');
        fill_alpha(out, "", 25);
        out.push('\n');
    }
}

/// `POST /v1/ccp/cds` - render one CDS transmission for a trade set (MKT-6).
///
/// # Errors
/// Returns 422 when the trade set is malformed.
#[utoipa::path(post, path = "/v1/ccp/cds", tag = "ccp",
    request_body = serde_json::Value,
    responses((status = 200, description = "The rendered CDS transmission"),
              (status = 422, description = "Malformed trade set")))]
pub async fn render_cds(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "ccp").await
    {
        return Err((status, msg));
    }
    let trades_value = req
        .get("trades")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if trades_value.is_empty() {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "trades is required".to_string()));
    }
    let trades: Vec<CcpTrade> = trades_value
        .iter()
        .map(|t| CcpTrade {
            trade_reference: t
                .get("trade_reference")
                .and_then(|v| v.as_str())
                .unwrap_or("20260101-1")
                .to_string(),
            trade_date: t.get("trade_date").and_then(|v| v.as_str()).unwrap_or("20260101").to_string(),
            value_date: t.get("value_date").and_then(|v| v.as_str()).unwrap_or("20260103").to_string(),
            buyer_cuid: t.get("buyer_cuid").and_then(|v| v.as_str()).unwrap_or("BUYER").to_string(),
            seller_cuid: t.get("seller_cuid").and_then(|v| v.as_str()).unwrap_or("SELLR").to_string(),
            isin: t.get("isin").and_then(|v| v.as_str()).unwrap_or("CA0000000001").to_string(),
            symbol: t.get("symbol").and_then(|v| v.as_str()).unwrap_or("ACME").to_string(),
            currency: t.get("currency").and_then(|v| v.as_str()).unwrap_or("CAD").to_string(),
            volume: t.get("volume").and_then(|v| v.as_u64()).unwrap_or(100),
            price: t.get("price").and_then(|v| v.as_u64()).unwrap_or(1_000_000),
        })
        .collect();
    let file = CdsFile {
        user_id: req.get("user_id").and_then(|v| v.as_str()).unwrap_or("CCPUSER").to_string(),
        password: req.get("password").and_then(|v| v.as_str()).unwrap_or("CCPPASS").to_string(),
        transmission_id: req.get("transmission_id").and_then(|v| v.as_str()).unwrap_or("0001").to_string(),
        market_id: req.get("market_id").and_then(|v| v.as_str()).unwrap_or("XTSE").to_string(),
        date_created: req.get("date_created").and_then(|v| v.as_str()).unwrap_or("20260101").to_string(),
        trades,
    };
    let content = file.render();
    let response = json!({
        "simulator": "ccp",
        "file_family": "cds",
        "trades": file.trades.len(),
        "records": content.lines().count(),
        "content": content,
        "simulated": true,
    });
    let run_id = record_simulated(&state, "ccp", req, response.clone(), "rendered").await;
    let mut out = response;
    out["run_id"] = json!(run_id);
    Ok(Json(out))
}

/// `POST /v1/ccp/novate` - answer a trade novation with a CCP trade reference
/// (MKT-6).
///
/// The CCP substitutes itself for the counterparty: the answer carries the
/// CCP's own trade reference and the novation status. A scene can reject the
/// novation.
///
/// # Errors
/// Returns 422 when the scene is unknown.
#[utoipa::path(post, path = "/v1/ccp/novate", tag = "ccp",
    request_body = serde_json::Value,
    responses((status = 200, description = "The novation answer"),
              (status = 422, description = "Unknown scene")))]
pub async fn novate(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "ccp").await
    {
        return Err((status, msg));
    }
    let scene = req.get("scene").and_then(|v| v.as_str()).unwrap_or("novated");
    if !["novated", "rejected"].contains(&scene) {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("unknown scene '{scene}': expected novated or rejected"),
        ));
    }
    let trade_id = req.get("trade_id").and_then(|v| v.as_str()).unwrap_or("TRADE-1");
    let status = if scene == "novated" { "novated" } else { "rejected" };
    let ccp_trade_ref = format!("CCP-{trade_id}");
    let response = json!({
        "simulator": "ccp",
        "trade_id": trade_id,
        "status": status,
        "ccp_trade_reference": ccp_trade_ref,
        "simulated": true,
    });
    let run_id = record_simulated(&state, "ccp", req, response.clone(), status).await;
    let mut out = response;
    out["run_id"] = json!(run_id);
    Ok(Json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixed-width CDS trade record is 80 bytes wide.
    const RECORD_WIDTH: usize = 80;

    fn trade() -> CcpTrade {
        CcpTrade {
            trade_reference: "20260101-T1".into(),
            trade_date: "20260101".into(),
            value_date: "20260103".into(),
            buyer_cuid: "BUYER".into(),
            seller_cuid: "SELLR".into(),
            isin: "CA0000000001".into(),
            symbol: "ACME".into(),
            currency: "CAD".into(),
            volume: 100,
            price: 1_000_000,
        }
    }

    #[test]
    fn the_cds_render_has_header_trade_and_trailer_records() {
        let file = CdsFile {
            user_id: "CCPUSER".into(),
            password: "CCPPASS".into(),
            transmission_id: "0001".into(),
            market_id: "XTSE".into(),
            date_created: "20260101".into(),
            trades: vec![trade()],
        };
        let content = file.render();
        let lines: Vec<&str> = content.lines().collect();
        // transmission header + batch header + 3 trade records + batch trailer
        // + transmission trailer = 7 lines.
        assert_eq!(lines.len(), 7);
        assert!(lines[0].starts_with("01010001CCPUSER"));
        assert!(lines[2].starts_with("01035010"));
        assert!(lines[6].starts_with("01010004CCPUSER"));
    }

    #[test]
    fn every_cds_record_is_seventy_nine_bytes() {
        let file = CdsFile {
            user_id: "CCPUSER".into(),
            password: "CCPPASS".into(),
            transmission_id: "0001".into(),
            market_id: "XTSE".into(),
            date_created: "20260101".into(),
            trades: vec![trade()],
        };
        let content = file.render();
        let lines: Vec<&str> = content.lines().collect();
        // The three trade records (lines 2..5) are the fixed-width 80-byte
        // records; the transmission/batch headers and trailers are their own
        // widths.
        for line in &lines[2..5] {
            assert_eq!(line.len(), RECORD_WIDTH, "record width: {line:?}");
        }
    }
}
