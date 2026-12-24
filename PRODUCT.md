# Simul8:Clearing - the clearing house, custodian and regulatory portals

The post-trade outside-world protocols the markets vertical talks to without a
live counterparty.

## What it stands in for

- **The clearing house / CCP** - the CDS fixed-width transmission file
  (transmission header, batch header, 80-byte trade records, trailers) and the
  trade novation answer
- **The crypto custodian** - custody deposits and withdrawals with the seeded
  treasury balances and the applied / insufficient / unknown / duplicate
  outcomes
- **The regulatory reporting portals** - IIROC, CAT, MiFIR, FCA, EMIR and
  Dodd-Frank accepting a formatted report and answering an acknowledgement or
  a rejection (a `quote` is rejected at CAT, MiFIR and FCA)

## How an environment adopts it

A CCP facility, a custody endpoint, or a regulatory session points at the
simulator. Settlement, clearing and regulatory services are unchanged.

## What it guarantees

The CDS transmission matches the settlement service's own renderer byte for
byte, so the end-to-end file path is exercised rather than mocked. The same
report always gets the same answer.

## Full documentation

- [Architecture (DDD)](design)
- [Business rules (BRD)](business)
- [Security](security)
- [Overview (repo README)](/docs/reference/clearing/)
