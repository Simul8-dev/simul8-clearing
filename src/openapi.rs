// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI spec assembly for Simul8:Clearing.

use utoipa::OpenApi;

/// The OpenAPI document for this service.
#[derive(OpenApi)]
#[openapi(
    info(title = "Simul8:Clearing", version = "1.0.0"),
    paths(crate::handlers::health, crate::ccp::render_cds, crate::ccp::novate,
        crate::custodian::move_asset, crate::custodian::balances,
        crate::regulatory::report, crate::regulatory::jurisdictions)
)]
pub struct ClearingOpenApi;

/// Dump the OpenAPI document as JSON (for the registration printer).
#[must_use]
pub fn dump() -> serde_json::Value {
    serde_json::to_value(ClearingOpenApi::openapi()).unwrap_or(serde_json::Value::Null)
}
