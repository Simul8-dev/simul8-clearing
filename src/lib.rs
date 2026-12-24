// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Clearing
// SPDX-License-Identifier: Apache-2.0

//! # Simul8:Clearing - the clearing house, custodian and regulatory portal
//! outside world
//!
//! Owns the post-trade outside parties the markets vertical talks to (design
//! of record §2.4):
//!
//! - **MKT-6**: the clearing house / CCP - the CDS fixed-width transmission
//!   file and the novation answer (`exchange8:settlement`,
//!   `exchange8:clearing`).
//! - **MKT-7**: the crypto custodian - custody movements and balances
//!   (`exchange8:settlement`).
//! - **MKT-8**: the regulatory reporting portals - IIROC, CAT, MiFIR, FCA,
//!   EMIR, Dodd-Frank accepting a report and answering ack/reject
//!   (`exchange8:regulatory`).
//!
//! Design reference: `simul8/DESIGN.md` and
//! `../../../design/sentin8-simul8-simulators-design.md` §2.4.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

/// The clearing house / CCP simulator (MKT-6).
pub mod ccp;
/// The crypto custodian simulator (MKT-7).
pub mod custodian;
/// HTTP handlers: state, run recorder and health.
pub mod handlers;
/// OpenAPI spec assembly.
pub mod openapi;
/// Service self-registration declarations.
pub mod registration;
/// The regulatory reporting portal simulator (MKT-8).
pub mod regulatory;
/// Axum state construction and the router.
pub mod server;
