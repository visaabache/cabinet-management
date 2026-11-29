# ADR-0005: Moroccan legal context

- Status: **Accepted** by the firm's lawyers on 2026-11-29. Each deadline rule (M6) still
  records which lawyer approved it.
- Date: 2026-11-27

The original brief references US rules (ABA Model Rules 1.6, 1.15, 1.1, IOLTA). The
firm practises in Morocco, so the system follows Moroccan rules instead:

| Brief (US) | This system (Morocco) |
|---|---|
| ABA 1.6 confidentiality, 1.1 competence | Law 28.08 on the legal profession and the bar's internal rules; professional secrecy |
| Data protection | Law 09-08 on personal data; the firm may need to declare the processing to the CNDP |
| IOLTA trust account (ABA 1.15) | Client funds handled through the bar's deposits and payments account (حساب الودائع والأداءات). Three-way reconciliation = that account's statement / the firm's books / the per-client ledger |
| Hourly billing | Flat or per-matter fees (اتفاقية الأتعاب) are the default; hourly supported |
| Tax on fees | Configurable (rates, numbering), never hard-coded; to confirm with the firm's accountant |
| US court deadlines | A rules table (appeal, cassation, opposition, …) entered or confirmed by the lawyers. No deadline rule ships without a recorded approver |

Interface: Arabic (RTL) first, French second; Gregorian dates.

## Open points for the lawyers
1. Exact handling of client funds through the bar account and which reports they need.
2. The list of procedural deadlines to seed, with their legal basis.
3. Whether the firm must declare this processing to the CNDP.
