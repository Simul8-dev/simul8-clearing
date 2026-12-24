# Simul8:Clearing - Detailed Design Document

## 1. Scope & Context

Simul8:Clearing owns the post-trade outside-world protocols the markets
vertical talks to (design of record
`../../../design/sentin8-simul8-simulators-design.md` §2.4 MKT-6..MKT-8). It
owns the CCP, the custodian and the regulatory portals, and the simulator
records, scenario store, run log and audit journal in schema `clearing`.

It explicitly does NOT own:

| Concern | Owner |
|---|---|
| The clearing ledger and drop-copy | exchange8:clearing |
| Novation persistence and CCP facility routing | exchange8:settlement |
| Regulatory formatting and report history | exchange8:regulatory |
| The CCP / custody / session configuration | the environment (Sentin8:Sys config) |

### System Context

```mermaid
graph TD
    ENV["environment config (CCP / custody / regulatory)"] -->|"endpoint / address"| C["Simul8:Clearing"]
    SETTLE["exchange8:settlement"] -->|"CDS file / custody move"| C
    CLEAR["exchange8:clearing"] -->|"novation"| C
    REG["exchange8:regulatory"] -->|"formatted report"| C
    C --> DB[("PostgreSQL schema `clearing`")]
```

## 2. Runtime Architecture

```mermaid
graph TD
    subgraph "simul8-clearing"
        R["server::routes"] --> CC["ccp"]
        R --> CU["custodian"]
        R --> RE["regulatory"]
        CC --> H["handlers::record_simulated"]
        CU --> H
        RE --> H
        H --> RT["simul8::runtime"]
    end
    RT --> DB[("clearing.* tables")]
```

### Request lifecycle - regulatory report

```mermaid
sequenceDiagram
    participant Reg as exchange8:regulatory
    participant C as Simul8:Clearing
    participant DB as clearing schema
    Reg->>C: POST /v1/regulatory/report {jurisdiction, report_class}
    C->>C: answer per the deterministic rule or the explicit scene
    C->>DB: INSERT clearing.runs
    DB-->>C: run id
    C-->>Reg: 200 { answer, ack_reference, run_id }
```

## 3. Data Model

```mermaid
erDiagram
    SIMULATORS {
        uuid id PK
        uuid env_id
        text simulator
    }
    SCENARIOS {
        uuid id PK
        uuid env_id
        text simulator
        jsonb script
    }
    RUNS {
        uuid id PK
        uuid env_id
        text simulator
        jsonb request
        jsonb response
    }
    SIMULATORS ||--o{ RUNS : "records"
```

## 4. API Surface

| Endpoint | Protocol | Auth |
|---|---|---|
| `POST /v1/ccp/cds` | Render a CDS transmission (MKT-6) | M2M / caller token |
| `POST /v1/ccp/novate` | Answer a trade novation | M2M / caller token |
| `POST /v1/custody/move` | Custody deposit/withdraw (MKT-7) | M2M / caller token |
| `GET /v1/custody/balances` | Seeded custodian balances | M2M / caller token |
| `POST /v1/regulatory/report` | Accept a formatted report (MKT-8) | M2M / caller token |
| `GET /v1/regulatory/jurisdictions` | The accepted regimes | public |
| `GET /v1/health` | Liveness | public |

## 5. Cross-Cutting Concerns

- **Tenant isolation**: RLS `ENABLE` + `FORCE` on every table.
- **Run recording**: every simulated interaction writes one `clearing.runs` row.
- **Determinism**: pure builders; no clock, no randomness.

## 6. Failure Modes & Recovery

- An unknown jurisdiction, report class, movement or scene is refused 422.
- A withdrawal beyond the balance answers `insufficient` rather than a negative
  balance.

## 7. Concurrency & Performance Model

The protocol functions are pure and lock-free.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

1. Every protocol answer is deterministic.
2. Every CDS trade record is 80 bytes wide.
3. A custodian withdraw never drives the balance negative.
4. No table has RLS without `FORCE`.

## 9. Testing Strategy

The unit tests cover the CDS render (record count and 80-byte width), the
custodian movement and balance rules, and the regulatory answer rule
(9 tests).

## 10. Open Questions

- Whether an environment needs the SIS/Fortis EOD file variants and the netting
  CSV beyond the CDS transmission.
