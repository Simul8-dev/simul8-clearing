// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! Axum state and router for Simul8:Clearing (`simul8/DESIGN.md` §2.1).

use std::collections::HashMap;
use std::sync::Arc;

use axum::routing::{get, post};
use uuid::Uuid;

use crate::handlers::AppState;

/// The simulator ids this family owns.
pub const SIMULATORS: &[&str] = &["ccp", "custodian", "regulatory"];

/// The schema this family owns.
pub const SCHEMA: &str = "clearing";

/// Build the service state.
///
/// # Errors
///
/// Returns the error from any boot step the shell surfaces.
pub async fn build_state(core: sentin8::shell::ServiceCore) -> anyhow::Result<AppState> {
    let workload_registry =
        match sentin8::auth::workload_registry::WorkloadMap::boot_load("simul8:clearing").await {
            Ok(map) => map,
            Err(e) => {
                tracing::warn!(error = %e, "simul8-clearing: workload registry unavailable at boot");
                sentin8::auth::workload_registry::WorkloadMap::boot_load_empty("simul8:clearing")
            }
        };

    let runtime = simul8::runtime::SimulatorState {
        config: Arc::new(simul8::runtime::SimulatorConfig::new(
            "simul8:clearing",
            simul8::contracts::SimulatorFamily::Clearing,
            SIMULATORS,
            SCHEMA,
        )
        .declaring(simul8::contracts::ProviderConfigDeclaration {
            provider_kind: "ccp".to_string(),
            config_keys: vec!["endpoint".to_string(), "ccp_facility".to_string()],
            target: "exchange8.settlement.ccp_facility.endpoint".to_string(),
            description: "A CCP facility endpoint pointing at the simulator".to_string(),
        })
        .declaring(simul8::contracts::ProviderConfigDeclaration {
            provider_kind: "custodian".to_string(),
            config_keys: vec!["endpoint".to_string()],
            target: "exchange8.settlement.custody.endpoint".to_string(),
            description: "A crypto custodian endpoint pointing at the simulator".to_string(),
        })
        .declaring(simul8::contracts::ProviderConfigDeclaration {
            provider_kind: "regulatory".to_string(),
            config_keys: vec!["jurisdiction".to_string(), "address".to_string()],
            target: "exchange8.regulatory.session.address".to_string(),
            description: "A regulatory session whose address points at the simulator".to_string(),
        })),
        pool: core.pool.clone(),
        shell_config: core.config.clone(),
        workload_registry,
        policy: core.admin.policy.clone(),
        admin: core.admin.clone(),
        scenarios: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        opt_ins: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
    };

    let env_id = std::env::var("SIMUL8_CLEARING_ENV_ID")
        .ok()
        .and_then(|v| Uuid::parse_str(v.trim()).ok());

    // Load this environment's opt-in at boot (best effort; the
    // enabled rows below remain the gate authority).
    simul8::runtime::boot_load_opt_in(&runtime, env_id).await;

    Ok(AppState { runtime, env_id })
}

/// Add this service's routes onto the shell-provided router.
pub fn routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    router
        .route("/v1/health", get(crate::handlers::health))
        // MKT-6: the clearing house / CCP.
        .route("/v1/ccp/cds", post(crate::ccp::render_cds))
        .route("/v1/ccp/novate", post(crate::ccp::novate))
        // MKT-7: the crypto custodian.
        .route("/v1/custody/move", post(crate::custodian::move_asset))
        .route("/v1/custody/balances", get(crate::custodian::balances))
        // MKT-8: the regulatory reporting portals.
        .route("/v1/regulatory/report", post(crate::regulatory::report))
        .route("/v1/regulatory/jurisdictions", get(crate::regulatory::jurisdictions))
        .merge(simul8::runtime::management_routes(axum::Router::new()))
        .route(
            "/v1/admin/policy-sets",
            get(sentin8::shield::admin::list_policy_sets::<AppState>),
        )
        .route(
            "/v1/admin/policy-sets/{name}",
            get(sentin8::shield::admin::get_policy_set::<AppState>)
                .put(sentin8::shield::admin::put_policy_set::<AppState>)
                .delete(sentin8::shield::admin::delete_policy_set::<AppState>),
        )
        .route(
            "/v1/admin/policy-sets/{name}/test",
            post(sentin8::shield::admin::test_policy_set::<AppState>),
        )
}
