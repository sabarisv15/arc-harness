---
name: business-playbooks
description: Business work: contract review, marketing copy, product specs, sales prep, accounting steps. Load for those tasks.
---

# Business playbooks

Pick the playbook, follow its steps, and deliver a usable artifact (memo, redline, table, draft). Not legal, tax or financial advice; say so once when it matters.

## Contract review / NDA screen
1. Read the whole document (`read`; PDFs via `pdftotext` in `bash`).
2. Table: clause | what it says | risk (low/med/high) | suggested change. Cover parties, term, termination, payment, liability cap, indemnity, IP, confidentiality, non-solicit/non-compete, governing law, assignment, auto-renewal, data protection.
3. NDA screen: mutual vs one-way, definition breadth, standard exclusions, term <= 3-5 years, no hidden licenses or non-competes, residuals clause.
4. Output `review.md` (tracked-changes DOCX if they sent DOCX; load `office`).

## Privacy / legal risk
Data inventory (what, where, who), lawful basis, retention, cross-border transfers, vendors, top risks with mitigations. Cite regulations (GDPR, DPDP Act 2023, CCPA) from official sources with links.

## Marketing
Audience, one core message, proof points, CTA. Brand voice: collect 3-5 samples, extract rules (tone, sentence length, banned words), then write. Campaign plan table: channel | asset | message | date | KPI. Give 2-3 headline variants.

## Product
- Spec: problem, users, goals/non-goals, requirements (must/should), UX flow, metrics, risks, open questions.
- Roadmap: now / next / later with outcomes.
- Metrics: north star + 3-5 input metrics with exact definitions.
- Research: interview guide (open, non-leading questions); synthesis table theme | quotes | count.

## Sales
Account research (company, recent news with links, org, likely pains), call prep (agenda, discovery questions, objections and answers), outreach (3 short personalized emails under 120 words). Sending anything needs the user's confirmation.

## Accounting / close
Journal entries table (date, account, debit, credit, memo; debits = credits), reconciliations (book vs bank, reconciling items), close checklist, audit evidence index with file links. Compute in Python and show totals.
