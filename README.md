# Simul8:Clearing

**Website: [simul8.sentin8.dev](https://simul8.sentin8.dev/)** - the product
pages, the per-service design of record, and the security model.

The clearing house, crypto custodian and regulatory portal outside world
(MKT-6..MKT-8).

## 1. Summary

Simul8:Clearing serves the post-trade outside-world protocols the markets
vertical talks to without a live counterparty:

- the **clearing house / CCP**: the CDS fixed-width transmission file and the
  trade novation answer;
- the **crypto custodian**: custody deposits and withdrawals with balances;
- the **regulatory reporting portals**: IIROC, CAT, MiFIR, FCA, EMIR and
  Dodd-Frank accepting a formatted report and answering an acknowledgement or
  a rejection.

## 2. Motivation

`exchange8:settlement` exports EOD CCP files and moves custody legs,
`exchange8:clearing` records the novation, and `exchange8:regulatory` files
regulatory reports. None of those outside parties exists in a sandbox.
Simul8:Clearing is that outside world as its own service, reached by pointing
a CCP facility, a custody endpoint or a regulatory session at the simulator.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    SETTLE["exchange8:settlement (CCP facility / custody)"] -->|"CDS file / novation / custody move"| C["ccp + custodian"]
    REG["exchange8:regulatory (session)"] -->|"formatted report"| R["regulatory"]
    C --> RUN[("clearing.runs")]
    R --> RUN
    OP["operator console / Dash"] --> MGMT["shared management surface"]
```

## 4. Key Traits and Data Structures

- **`CdsFile`**: the fixed-width CDS transmission (transmission header, batch
  header, three 80-byte trade records per trade, batch trailer, transmission
  trailer), matching the `exchange8-settlement` renderer.
- **`CcpTrade`**: the trade fields (references, dates, CUIDs, ISIN, symbol,
  currency, volume, price).
- **`Movement` / `Outcome`**: the custodian deposit/withdraw and the
  applied / insufficient / unknown / duplicate outcomes; the seeded treasury
  balances.
- **`Jurisdiction` / `ReportClass` / `Answer`**: the six regulatory regimes,
  the five report classes and the ack/reject answer; a `quote` is rejected at
  CAT, MiFIR and FCA.

## 5. Rationale, Trade-offs, and Alternatives

- **Why one service for the post-trade family**: the CCP, the custodian and the
  regulatory portals are the same post-trade outside party family and share the
  deterministic answer model.
- **Why the record widths are asserted**: the fixed-width CDS layout is the
  counterparty's contract; a width drift would break the settlement export.

## 6. Internal Implementation & Invariants

- Every protocol function is pure: no I/O, no clock, no randomness.
- Every CDS trade record is 80 bytes wide.
- The custodian withdraw never exceeds the balance; a deposit creates the row.
- A quote report is rejected at CAT, MiFIR and FCA.
- Every interaction is recorded in the run log and audit journal.

## 7. Unresolved Questions / Future Designs

- The SIS and Fortis EOD file variants and the netting CSV are deferred until
  an exchange8 consumer needs them.
