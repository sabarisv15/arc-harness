---
name: finance
description: Market data, company financials, filings and personal finance analysis. Load for stocks, earnings, macro or crypto questions.
---

# Finance

Never answer current prices, financials or rates from memory; fetch them and give the as-of date.

## Sources (in order)
1. Connected finance data (`connector_discovery` {query: "stock prices"} or "brokerage"; connect with `connect_connector` if needed).
2. Primary documents: SEC EDGAR (10-K, 10-Q, 8-K, S-1, DEF 14A) via `fetch_url` on sec.gov, company IR pages, central banks and statistics offices.
3. `search_web` with `domains` set to reputable sources (sec.gov, the company IR site, federalreserve.gov, rbi.org.in, reuters.com) for news and context.

## Workflow
- Quote: value + currency + exchange + as-of time + source link.
- Company analysis: revenue, growth, margins, FCF, debt, share count from the filing tables; compute ratios in Python (`bash`) and show the formula; note fiscal year ends.
- Earnings: date, EPS and revenue vs consensus only when a source states consensus; guidance changes; key call quotes with links.
- Comparisons and screens: a table (CSV + markdown); load `deep-research` for many tickers.
- Charts: PNG or `render_widget` SVG with units and dates.
- Personal finance: only what the user shares; state assumptions; give ranges.

## Boundaries
- Information and analysis, not personalized investment advice; say so once, briefly, when suggesting actions.
- Flag stale data (older than the last trading day for prices, the last filing for fundamentals).
- Crypto: name the exchange or index for prices.
