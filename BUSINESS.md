# Simul8:Clearing - Business Requirements & Functionality

> Audience: product owners, business analysts, and anyone evaluating what
> Simul8:Clearing **does for the business**. For architecture read `README.md`;
> for wire-level detail read `DESIGN.md`.

## 1. Business Purpose

- Export a CCP's fixed-width CDS file without a live CCP.
- Move crypto custody balances through a simulated custodian.
- File a regulatory report and get an acknowledgement or a rejection.

## 2. Business Scope (What the Service Provides)

| Capability | What it does |
|---|---|
| CCP file | Renders the fixed-width CDS transmission for a trade set |
| CCP novation | Answers a trade novation with a CCP trade reference |
| Custodian | Applies a custody deposit/withdraw and reports the balance |
| Regulatory portal | Accepts a formatted report and answers ack/reject |

### What the service does NOT own

| Concern | Owner |
|---|---|
| The clearing ledger and drop-copy | exchange8:clearing |
| Novation persistence and CCP routing | exchange8:settlement |
| Regulatory formatting and report history | exchange8:regulatory |

## 3. Business Capabilities

| Area | Business rule |
|---|---|
| File fidelity | Every CDS trade record is the counterparty's 80-byte width |
| Custody safety | A withdraw beyond the balance is insufficient |
| Report rules | A quote is rejected at CAT, MiFIR and FCA |

## 4. Business Events (Outbound)

| Event | When it fires |
|---|---|
| `simul8:clearing:ccp:novated` | A trade novation is answered |
| `simul8:clearing:report:filed` | A regulatory report is answered |

## 5. Business Rules & Invariants

1. Every protocol answer is deterministic.
2. A custodian withdraw never drives the balance negative.
3. The CDS record widths are the counterparty's contract.

## 6. Target-User Roles & Use Cases

| Persona | Use case |
|---|---|
| Settlement developer | Prove the EOD CCP export end to end |
| Clearing developer | Prove the novation path end to end |
| QA engineer | Reproduce a rejected report or an insufficient custody move |

## 7. KPIs / Success Criteria

- An EOD CCP file is produced with no live CCP.
- A regulatory report is acknowledged or rejected deterministically.

## 8. Dependencies & Reliance on Other Services

| Reliance | Service |
|---|---|
| Store, RLS, outbox | PostgreSQL schema `clearing` |
| Management surface | simul8::runtime |

## 9. Acceptance Criteria

1. The CCP renders the CDS transmission with the fixed-width records.
2. The custodian applies a deposit/withdraw and reports the balance.
3. The regulatory portal answers per the regime and report class.

## 10. Open Business Questions

- Which EOD file family (SIS, Fortis, netting CSV) an environment needs next.
