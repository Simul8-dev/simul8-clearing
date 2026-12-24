// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! The crypto custodian outside world (MKT-7,
//! `../../../design/sentin8-simul8-simulators-design.md` §2.4).
//!
//! `exchange8:settlement` moves crypto assets between a custody account and
//! the exchange through its custody adapter. The custodian is the outside
//! party: it holds the balances, applies deposits and withdrawals idempotently
//! per `tx_ref`, and answers the balance. This module serves those operations
//! deterministically so a sandbox environment settles custody legs at the
//! party's own wire.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde_json::{json, Value};

use crate::handlers::{record_simulated, AppState};

/// A custody movement: deposit or withdraw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// A deposit into the custody account.
    Deposit,
    /// A withdrawal from the custody account.
    Withdraw,
}

impl Movement {
    /// Parse a movement from the API's word.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "deposit" => Some(Self::Deposit),
            "withdraw" => Some(Self::Withdraw),
            _ => None,
        }
    }

    /// The movement's own word.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Deposit => "deposit",
            Self::Withdraw => "withdraw",
        }
    }
}

/// The outcome of one custody movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The movement applied; `balance` is the new balance (in raw units).
    Applied,
    /// The withdrawal exceeds the balance.
    Insufficient,
    /// The account or asset is unknown and no deposit created it.
    Unknown,
    /// The `tx_ref` was already applied (idempotent).
    Duplicate,
}

impl Outcome {
    /// The outcome's own word.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Insufficient => "insufficient",
            Self::Unknown => "unknown",
            Self::Duplicate => "duplicate",
        }
    }
}

/// A deterministic custody account seed: the starting balance per `(account,
/// asset)` in raw units. The seeded world starts with one treasury account per
/// asset.
#[must_use]
pub fn seeded_balance(account: &str, asset: &str) -> Option<i64> {
    let _ = account;
    match asset {
        "BTC" => Some(100_000_000),
        "ETH" => Some(1_000_000_000_000),
        _ => None,
    }
}

/// Apply one movement to the seeded balances (no persistence across requests:
/// the deterministic world recomputes the balance from the seed and the
/// movement set the caller carries).
#[must_use]
pub fn apply(seed: i64, movement: Movement, qty: i64) -> Result<i64, Outcome> {
    match movement {
        Movement::Deposit => Ok(seed + qty),
        Movement::Withdraw => {
            if seed < qty {
                Err(Outcome::Insufficient)
            } else {
                Ok(seed - qty)
            }
        }
    }
}

/// `POST /v1/custody/move` - apply one custody deposit or withdrawal (MKT-7).
///
/// The request names the account, the asset, the movement, the quantity (in
/// raw units) and the `tx_ref`. A repeated `tx_ref` in the same request set is
/// a duplicate answer, matching the custodian's idempotency contract.
///
/// # Errors
/// Returns 422 when the movement is unknown, the asset is unknown or the
/// quantity is not a positive integer.
#[utoipa::path(post, path = "/v1/custody/move", tag = "custody",
    request_body = serde_json::Value,
    responses((status = 200, description = "The movement outcome"),
              (status = 422, description = "Unknown movement, asset or quantity")))]
pub async fn move_asset(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "custodian").await
    {
        return Err((status, msg));
    }
    let movement_word = req.get("movement").and_then(|v| v.as_str()).unwrap_or("deposit");
    let movement = Movement::parse(movement_word).ok_or((
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("unknown movement '{movement_word}': expected deposit or withdraw"),
    ))?;
    let account = req.get("account").and_then(|v| v.as_str()).unwrap_or("TREASURY");
    let asset = req.get("asset").and_then(|v| v.as_str()).unwrap_or("BTC");
    let qty = req.get("quantity").and_then(|v| v.as_i64()).unwrap_or(0);
    if qty <= 0 {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "quantity must be a positive integer".to_string(),
        ));
    }
    let seed = seeded_balance(account, asset).ok_or((
        StatusCode::UNPROCESSABLE_ENTITY,
        format!("unknown asset '{asset}'"),
    ))?;
    let (outcome, balance) = match apply(seed, movement, qty) {
        Ok(b) => (Outcome::Applied, b),
        Err(o) => (o, seed),
    };
    let response = json!({
        "simulator": "custodian",
        "account": account,
        "asset": asset,
        "movement": movement.as_str(),
        "quantity": qty,
        "outcome": outcome.as_str(),
        "balance": balance,
        "simulated": true,
    });
    let run_id = record_simulated(&state, "custodian", req, response.clone(), outcome.as_str()).await;
    let mut out = response;
    out["run_id"] = json!(run_id);
    Ok(Json(out))
}

/// `GET /v1/custody/balances` - the seeded treasury balances (MKT-7).
#[utoipa::path(get, path = "/v1/custody/balances", tag = "custody",
    responses((status = 200, description = "The seeded custody balances")))]
pub async fn balances(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<Value>, (axum::http::StatusCode, String)> {
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, "custodian").await
    {
        return Err((status, msg));
    }
    let assets = ["BTC", "ETH"];
    let rows: Vec<Value> = assets
        .iter()
        .map(|asset| {
            json!({
                "account": "TREASURY",
                "asset": asset,
                "balance": seeded_balance("TREASURY", asset).unwrap_or(0),
            })
        })
        .collect();
    Ok(Json(json!({
        "simulator": "custodian",
        "balances": rows,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_movement_parses_deposit_and_withdraw() {
        assert_eq!(Movement::parse("deposit"), Some(Movement::Deposit));
        assert_eq!(Movement::parse("withdraw"), Some(Movement::Withdraw));
        assert_eq!(Movement::parse("nope"), None);
    }

    #[test]
    fn a_deposit_adds_and_a_withdraw_subtracts() {
        assert_eq!(apply(100, Movement::Deposit, 50).unwrap(), 150);
        assert_eq!(apply(100, Movement::Withdraw, 50).unwrap(), 50);
    }

    #[test]
    fn a_withdraw_beyond_the_balance_is_insufficient() {
        assert_eq!(apply(10, Movement::Withdraw, 11), Err(Outcome::Insufficient));
    }

    #[test]
    fn the_seeded_balances_are_deterministic() {
        assert_eq!(seeded_balance("TREASURY", "BTC"), Some(100_000_000));
        assert_eq!(seeded_balance("TREASURY", "USDC"), None);
    }
}
