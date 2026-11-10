# Changelog and release notes: agent behaviour (cluster LOG)
Agent coverage: 27 sources assigned (Claude Code changelog; What's new index + 24 weekly pages w13-w37, no w31 exists; platform release notes), 0 read in full line by line, 27 lossy (keyword-filtered, method stated per source), 0 failed. All 27 were downloaded in full with curl (raw markdown). 234 rule rows: 210 from the changelog, 5 from the weekly pages, 19 from the platform notes. Status: SAME 107, PARTIAL 50, MISSING 29, DIFFERENT 18, N/A 28, CHECK 2. Verdict: ADOPT 30, CHECK 35, OWNER 3, NO 166.

Rules are grouped by topic, not by version. Where later entries superseded earlier ones, the row states the latest behaviour and the "Version history" column keeps the chain (e.g. `2.1.172 5 levels -> 2.1.217 off -> 2.1.219 depth 3`). Harness evidence is from `D:\arcnave-harness` as of 2026-10-29 (read only).

## Claude Code changelog
URL: https://code.claude.com/docs/en/changelog.md | fetched: 2026-10-29 | raw: inv/raw/LOG/changelog.txt (12,313 lines, 432 versions 0.2.21 to 2.1.312, 8,323 bullets) | method: curl-md, LOSSY (see "How the changelog was read")

### How the changelog was read
- A script (inv/scripts/parse_cl.py, classify2.py) split the 8,323 bullets into topic buckets by keyword (inv/buckets/*.txt) and set aside 2,651 bullets matching UI / IDE / install / login / billing / Slack / cloud-product words (`ex.txt`) and 1,303 bullets matching no topic word (`none.txt`).
- Read line by line: the whole `compact` bucket (253) and the newest 398 of the 590 `agent` bullets.
- The other topic buckets (4,369 - 651 bullets) were read after a second filter that dropped lines naming UI, IDE, desktop, cloud, agents-view, plugin-marketplace, crash and performance terms (inv/tight/*.txt, 2,240 bullets kept), and in some buckets a third topic filter; roughly 1,900 bullets were read in full this way.
- `none.txt` and `ex.txt` were only swept with a targeted pattern (lines saying what Claude / the model is told or does, untrusted content, injection).
- Every row cites its versions; the ledger below lists, for each of the 432 version headings, its bullet count and the rule IDs that cite it.
- Helper agents could not be started (session limit of 20 concurrent subagents reached), so the reading was done by the lead alone within one context; see Doubts.

### Section ledger (one row per version heading)
| Version (date) | bullets | rules citing it (IDs) |
|---|---|---|
| 2.1.312 (October 27, 2026) | 39 | LOG-01-017, LOG-01-062, LOG-01-205, LOG-01-422 |
| 2.1.311 (October 26, 2026) | 92 | LOG-01-003, LOG-01-004, LOG-01-011, LOG-01-017, LOG-01-056, LOG-01-100, LOG-01-118, LOG-01-434, LOG-01-440 |
| 2.1.310 (October 23, 2026) | 26 | LOG-01-004 |
| 2.1.309 (October 22, 2026) | 79 | LOG-01-029, LOG-01-104, LOG-01-118, LOG-01-408 |
| 2.1.308 (October 22, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.307 (October 21, 2026) | 43 | LOG-01-002, LOG-01-048, LOG-01-237, LOG-01-500 |
| 2.1.306 (October 21, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.305 (October 20, 2026) | 38 | LOG-01-006, LOG-01-104 |
| 2.1.304 (October 19, 2026) | 76 | LOG-01-007, LOG-01-017 |
| 2.1.303 (October 18, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.302 (October 16, 2026) | 63 | LOG-01-016, LOG-01-045, LOG-01-048, LOG-01-062, LOG-01-202 |
| 2.1.301 (October 15, 2026) | 51 | LOG-01-130, LOG-01-201, LOG-01-407, LOG-01-501 |
| 2.1.300 (October 14, 2026) | 88 | LOG-01-010, LOG-01-120, LOG-01-302, LOG-01-423, LOG-01-503, LOG-01-504 |
| 2.1.299 (October 14, 2026) | 190 | LOG-01-007, LOG-01-016, LOG-01-028, LOG-01-401, LOG-01-436, LOG-01-441 |
| 2.1.296 (October 9, 2026) | 79 | LOG-01-017, LOG-01-140, LOG-01-200, LOG-01-308, LOG-01-503 |
| 2.1.295 (October 8, 2026) | 143 | LOG-01-051, LOG-01-053, LOG-01-101, LOG-01-131, LOG-01-203, LOG-01-204, LOG-01-503, LOG-01-603, LOG-01-605 |
| 2.1.294 (October 8, 2026) | 2 | LOG-01-316 |
| 2.1.293 (October 7, 2026) | 56 | LOG-01-009, LOG-01-226, LOG-01-320 |
| 2.1.292 (October 6, 2026) | 92 | LOG-01-008, LOG-01-203, LOG-01-206, LOG-01-306, LOG-01-433 |
| 2.1.291 (October 6, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.290 (October 5, 2026) | 190 | LOG-01-010, LOG-01-201, LOG-01-230, LOG-01-240, LOG-01-302, LOG-01-401, LOG-01-431 |
| 2.1.289 (October 3, 2026) | 27 | LOG-01-110 |
| 2.1.288 (October 2, 2026) | 89 | LOG-01-004, LOG-01-017, LOG-01-018, LOG-01-054, LOG-01-108, LOG-01-301, LOG-01-412, LOG-01-432 |
| 2.1.287 (October 1, 2026) | 106 | LOG-01-011, LOG-01-605 |
| 2.1.286 (September 30, 2026) | 88 | LOG-01-314, LOG-01-327, LOG-01-440 |
| 2.1.285 (September 29, 2026) | 136 | LOG-01-048, LOG-01-052, LOG-01-141, LOG-01-328 |
| 2.1.284 (September 28, 2026) | 100 | LOG-01-004, LOG-01-411, LOG-01-431, LOG-01-440 |
| 2.1.283 (September 25, 2026) | 94 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.282 (September 24, 2026) | 86 | LOG-01-015, LOG-01-104, LOG-01-432, LOG-01-435 |
| 2.1.281 (September 23, 2026) | 177 | LOG-01-005, LOG-01-108, LOG-01-206, LOG-01-215, LOG-01-320, LOG-01-500, LOG-01-501, LOG-01-502 |
| 2.1.280 (September 22, 2026) | 114 | LOG-01-032, LOG-01-124, LOG-01-206, LOG-01-321 |
| 2.1.278 (September 19, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.277 (September 18, 2026) | 87 | LOG-01-040, LOG-01-130, LOG-01-209, LOG-01-221, LOG-01-223, LOG-01-412, LOG-01-505 |
| 2.1.276 (September 18, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.275 (September 17, 2026) | 95 | LOG-01-011, LOG-01-056, LOG-01-420 |
| 2.1.274 (September 17, 2026) | 108 | LOG-01-020, LOG-01-105, LOG-01-121, LOG-01-242, LOG-01-316 |
| 2.1.273 (September 15, 2026) | 64 | LOG-01-018, LOG-01-108, LOG-01-109 |
| 2.1.272 (September 15, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.271 (September 14, 2026) | 96 | LOG-01-010, LOG-01-051, LOG-01-058, LOG-01-113 |
| 2.1.270 (September 12, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.269 (September 11, 2026) | 98 | LOG-01-004, LOG-01-012, LOG-01-141, LOG-01-226 |
| 2.1.268 (September 10, 2026) | 96 | LOG-01-213, LOG-01-233, LOG-01-320, LOG-01-415 |
| 2.1.267 (September 9, 2026) | 53 | LOG-01-101, LOG-01-420 |
| 2.1.266 (September 8, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.265 (September 8, 2026) | 50 | LOG-01-211, LOG-01-501 |
| 2.1.263 (September 6, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.261 (September 4, 2026) | 67 | LOG-01-418 |
| 2.1.260 (September 3, 2026) | 66 | LOG-01-001, LOG-01-054, LOG-01-207, LOG-01-241 |
| 2.1.259 (September 2, 2026) | 37 | LOG-01-324, LOG-01-405, LOG-01-432 |
| 2.1.258 (September 1, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.257 (September 1, 2026) | 104 | LOG-01-047, LOG-01-053, LOG-01-109, LOG-01-125 |
| 2.1.252 (August 31, 2026) | 4 | LOG-01-417 |
| 2.1.251 (August 28, 2026) | 71 | LOG-01-109, LOG-01-310, LOG-01-430, LOG-01-435 |
| 2.1.250 (August 28, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.248 (August 27, 2026) | 49 | LOG-01-117, LOG-01-300 |
| 2.1.247 (August 26, 2026) | 33 | LOG-01-001, LOG-01-014, LOG-01-305, LOG-01-604 |
| 2.1.246 (August 25, 2026) | 61 | LOG-01-046, LOG-01-053, LOG-01-109, LOG-01-501 |
| 2.1.245 (August 25, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.243 (August 25, 2026) | 60 | LOG-01-103, LOG-01-114, LOG-01-120, LOG-01-435 |
| 2.1.241 (August 23, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.240 (August 22, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.239 (August 21, 2026) | 59 | LOG-01-008, LOG-01-232, LOG-01-600 |
| 2.1.238 (August 20, 2026) | 39 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.237 (August 20, 2026) | 2 | LOG-01-421 |
| 2.1.236 (August 19, 2026) | 33 | LOG-01-142 |
| 2.1.235 (August 18, 2026) | 19 | LOG-01-050 |
| 2.1.234 (August 17, 2026) | 51 | LOG-01-417, LOG-01-601 |
| 2.1.233 (August 14, 2026) | 20 | LOG-01-105, LOG-01-232, LOG-01-415 |
| 2.1.232 (August 13, 2026) | 49 | LOG-01-045, LOG-01-048 |
| 2.1.231 (August 13, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.229 (August 12, 2026) | 32 | LOG-01-325 |
| 2.1.228 (August 11, 2026) | 18 | LOG-01-205 |
| 2.1.227 (August 10, 2026) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.226 (August 8, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.225 (August 8, 2026) | 14 | LOG-01-321 |
| 2.1.224 (August 7, 2026) | 31 | LOG-01-044, LOG-01-102, LOG-01-103, LOG-01-112, LOG-01-504 |
| 2.1.223 (August 6, 2026) | 19 | LOG-01-018 |
| 2.1.222 (August 4, 2026) | 21 | LOG-01-058, LOG-01-409 |
| 2.1.221 (August 4, 2026) | 39 | LOG-01-121 |
| 2.1.220 (July 25, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.219 (July 24, 2026) | 24 | LOG-01-043, LOG-01-113, LOG-01-442 |
| 2.1.218 (July 22, 2026) | 36 | LOG-01-332, LOG-01-501, LOG-01-516 |
| 2.1.217 (July 21, 2026) | 20 | LOG-01-043, LOG-01-044, LOG-01-055 |
| 2.1.216 (July 20, 2026) | 40 | LOG-01-053, LOG-01-060, LOG-01-241, LOG-01-330 |
| 2.1.215 (July 19, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.214 (July 18, 2026) | 47 | LOG-01-109, LOG-01-123, LOG-01-300, LOG-01-602 |
| 2.1.212 (July 17, 2026) | 48 | LOG-01-044, LOG-01-049, LOG-01-106, LOG-01-122, LOG-01-142, LOG-01-234, LOG-01-237, LOG-01-308 |
| 2.1.211 (July 15, 2026) | 37 | LOG-01-045, LOG-01-053, LOG-01-303 |
| 2.1.210 (July 14, 2026) | 33 | LOG-01-060, LOG-01-100, LOG-01-123, LOG-01-132, LOG-01-213 |
| 2.1.209 (July 14, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.208 (July 14, 2026) | 46 | LOG-01-050, LOG-01-208, LOG-01-220 |
| 2.1.207 (July 11, 2026) | 24 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.206 (July 9, 2026) | 27 | LOG-01-245 |
| 2.1.205 (July 8, 2026) | 23 | LOG-01-115, LOG-01-141, LOG-01-417 |
| 2.1.204 (July 8, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.203 (July 7, 2026) | 37 | LOG-01-042, LOG-01-126 |
| 2.1.202 (July 6, 2026) | 18 | LOG-01-400 |
| 2.1.201 (July 3, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.200 (July 3, 2026) | 17 | LOG-01-047 |
| 2.1.199 (July 2, 2026) | 24 | LOG-01-047, LOG-01-440, LOG-01-442, LOG-01-511 |
| 2.1.198 (July 1, 2026) | 33 | LOG-01-014, LOG-01-041, LOG-01-045, LOG-01-329, LOG-01-440 |
| 2.1.197 (June 30, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.196 (June 29, 2026) | 27 | LOG-01-124, LOG-01-441 |
| 2.1.195 (June 26, 2026) | 12 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.193 (June 25, 2026) | 15 | LOG-01-045, LOG-01-105 |
| 2.1.191 (June 24, 2026) | 20 | LOG-01-311 |
| 2.1.190 (June 24, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.187 (June 23, 2026) | 21 | LOG-01-043, LOG-01-053, LOG-01-112 |
| 2.1.186 (June 22, 2026) | 33 | LOG-01-030, LOG-01-061, LOG-01-402, LOG-01-440 |
| 2.1.185 (June 20, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.183 (June 19, 2026) | 17 | LOG-01-057, LOG-01-430 |
| 2.1.181 (June 17, 2026) | 39 | LOG-01-043, LOG-01-431 |
| 2.1.179 (June 16, 2026) | 9 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.178 (June 15, 2026) | 24 | LOG-01-015, LOG-01-025, LOG-01-058, LOG-01-061, LOG-01-408 |
| 2.1.176 (June 12, 2026) | 22 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.175 (June 12, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.174 (June 12, 2026) | 13 | LOG-01-404 |
| 2.1.173 (June 11, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.172 (June 10, 2026) | 30 | LOG-01-043 |
| 2.1.170 (June 9, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.169 (June 8, 2026) | 30 | LOG-01-029, LOG-01-416 |
| 2.1.168 (June 6, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.167 (June 6, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.166 (June 6, 2026) | 21 | LOG-01-329, LOG-01-445 |
| 2.1.165 (June 5, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.163 (June 4, 2026) | 22 | LOG-01-056 |
| 2.1.162 (June 3, 2026) | 28 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.161 (June 2, 2026) | 22 | LOG-01-107 |
| 2.1.160 (June 2, 2026) | 27 | LOG-01-106, LOG-01-204 |
| 2.1.159 (May 31, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.158 (May 30, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.157 (May 29, 2026) | 33 | LOG-01-238 |
| 2.1.156 (May 29, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.154 (May 28, 2026) | 44 | LOG-01-330, LOG-01-422, LOG-01-434 |
| 2.1.153 (May 28, 2026) | 36 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.152 (May 27, 2026) | 33 | LOG-01-404, LOG-01-405, LOG-01-445 |
| 2.1.150 (May 23, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.149 (May 22, 2026) | 26 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.148 (May 22, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.147 (May 21, 2026) | 33 | LOG-01-212 |
| 2.1.145 (May 19, 2026) | 20 | LOG-01-027, LOG-01-515, LOG-01-516 |
| 2.1.144 (May 19, 2026) | 50 | LOG-01-204 |
| 2.1.143 (May 15, 2026) | 33 | LOG-01-245, LOG-01-307 |
| 2.1.142 (May 14, 2026) | 24 | LOG-01-004 |
| 2.1.141 (May 13, 2026) | 61 | LOG-01-017, LOG-01-021, LOG-01-312 |
| 2.1.140 (May 12, 2026) | 13 | LOG-01-206 |
| 2.1.139 (May 11, 2026) | 50 | LOG-01-013, LOG-01-309, LOG-01-311 |
| 2.1.138 (May 9, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.137 (May 9, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.136 (May 8, 2026) | 52 | LOG-01-330 |
| 2.1.133 (May 7, 2026) | 17 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.132 (May 6, 2026) | 28 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.131 (May 6, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.129 (May 6, 2026) | 27 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.128 (May 4, 2026) | 37 | LOG-01-245 |
| 2.1.126 (May 1, 2026) | 32 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.123 (April 29, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.122 (April 28, 2026) | 18 | LOG-01-313 |
| 2.1.121 (April 28, 2026) | 39 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.120 (April 28, 2026) | 22 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.119 (April 23, 2026) | 51 | LOG-01-008, LOG-01-416 |
| 2.1.118 (April 23, 2026) | 34 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.117 (April 22, 2026) | 28 | LOG-01-434 |
| 2.1.116 (April 20, 2026) | 25 | LOG-01-108 |
| 2.1.114 (April 18, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.113 (April 17, 2026) | 38 | LOG-01-110, LOG-01-113 |
| 2.1.112 (April 16, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.111 (April 16, 2026) | 35 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.110 (April 15, 2026) | 33 | LOG-01-302, LOG-01-304, LOG-01-409 |
| 2.1.109 (April 15, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.108 (April 14, 2026) | 24 | LOG-01-240 |
| 2.1.107 (April 14, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.105 (April 13, 2026) | 37 | LOG-01-022, LOG-01-025, LOG-01-231, LOG-01-245 |
| 2.1.101 (April 10, 2026) | 46 | LOG-01-303, LOG-01-313, LOG-01-331 |
| 2.1.98 (April 9, 2026) | 57 | LOG-01-121, LOG-01-441, LOG-01-511 |
| 2.1.97 (April 8, 2026) | 46 | LOG-01-113, LOG-01-440 |
| 2.1.96 (April 8, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.94 (April 7, 2026) | 25 | LOG-01-442 |
| 2.1.92 (April 4, 2026) | 21 | LOG-01-316, LOG-01-443 |
| 2.1.91 (April 2, 2026) | 13 | LOG-01-225 |
| 2.1.90 (April 1, 2026) | 19 | LOG-01-220, LOG-01-300, LOG-01-322, LOG-01-323 |
| 2.1.89 (April 1, 2026) | 52 | LOG-01-002, LOG-01-204, LOG-01-305, LOG-01-312, LOG-01-420 |
| 2.1.87 (March 29, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.86 (March 27, 2026) | 26 | LOG-01-025, LOG-01-026 |
| 2.1.85 (March 26, 2026) | 30 | LOG-01-311, LOG-01-440 |
| 2.1.84 (March 26, 2026) | 40 | LOG-01-412 |
| 2.1.83 (March 25, 2026) | 76 | LOG-01-032, LOG-01-111, LOG-01-112, LOG-01-209, LOG-01-213, LOG-01-236, LOG-01-330, LOG-01-514, LOG-01-600 |
| 2.1.81 (March 20, 2026) | 27 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.80 (March 19, 2026) | 17 | LOG-01-242, LOG-01-405, LOG-01-433 |
| 2.1.79 (March 18, 2026) | 18 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.78 (March 17, 2026) | 26 | LOG-01-111, LOG-01-307, LOG-01-323 |
| 2.1.77 (March 17, 2026) | 44 | LOG-01-033, LOG-01-105, LOG-01-222, LOG-01-303 |
| 2.1.76 (March 14, 2026) | 35 | LOG-01-002, LOG-01-022, LOG-01-511 |
| 2.1.75 (March 13, 2026) | 19 | LOG-01-018, LOG-01-116 |
| 2.1.74 (March 12, 2026) | 17 | LOG-01-410 |
| 2.1.73 (March 11, 2026) | 26 | LOG-01-106, LOG-01-314, LOG-01-420 |
| 2.1.72 (March 10, 2026) | 51 | LOG-01-206, LOG-01-214, LOG-01-245, LOG-01-443, LOG-01-514 |
| 2.1.71 (March 7, 2026) | 28 | LOG-01-032, LOG-01-202 |
| 2.1.70 (March 6, 2026) | 29 | LOG-01-014, LOG-01-407 |
| 2.1.69 (March 5, 2026) | 103 | LOG-01-020, LOG-01-024, LOG-01-402, LOG-01-403, LOG-01-405, LOG-01-408, LOG-01-501, LOG-01-512 |
| 2.1.68 (March 4, 2026) | 3 | LOG-01-434 |
| 2.1.66 (March 4, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.63 (February 28, 2026) | 26 | LOG-01-311 |
| 2.1.62 (February 27, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.61 (February 26, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.59 (February 26, 2026) | 8 | LOG-01-410 |
| 2.1.58 (February 25, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.56 (February 25, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.55 (February 25, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.53 (February 25, 2026) | 8 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.52 (February 24, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.51 (February 24, 2026) | 11 | LOG-01-023 |
| 2.1.50 (February 20, 2026) | 25 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.49 (February 19, 2026) | 27 | LOG-01-245, LOG-01-514 |
| 2.1.47 (February 18, 2026) | 68 | LOG-01-010, LOG-01-116, LOG-01-133, LOG-01-221, LOG-01-224, LOG-01-328, LOG-01-512, LOG-01-515 |
| 2.1.46 (February 18, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.45 (February 17, 2026) | 15 | LOG-01-407 |
| 2.1.44 (February 16, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.43 (February 16, 2026) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.42 (February 13, 2026) | 5 | LOG-01-238, LOG-01-420 |
| 2.1.41 (February 13, 2026) | 22 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.39 (February 10, 2026) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.38 (February 10, 2026) | 7 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.37 (February 7, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.36 (February 7, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.34 (February 6, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.33 (February 6, 2026) | 16 | LOG-01-514 |
| 2.1.32 (February 5, 2026) | 12 | LOG-01-021, LOG-01-025, LOG-01-116, LOG-01-410 |
| 2.1.31 (February 4, 2026) | 11 | LOG-01-203, LOG-01-210 |
| 2.1.30 (February 3, 2026) | 19 | LOG-01-059, LOG-01-203, LOG-01-420 |
| 2.1.29 (January 31, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.27 (January 30, 2026) | 9 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.25 (January 29, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.23 (January 29, 2026) | 11 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.22 (January 28, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.21 (January 28, 2026) | 10 | LOG-01-019, LOG-01-140, LOG-01-210 |
| 2.1.20 (January 27, 2026) | 28 | LOG-01-416 |
| 2.1.19 (January 23, 2026) | 14 | LOG-01-406 |
| 2.1.18 (January 23, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.17 (January 22, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.16 (January 22, 2026) | 7 | LOG-01-416 |
| 2.1.15 (January 21, 2026) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.14 (January 20, 2026) | 16 | LOG-01-001 |
| 2.1.12 (January 17, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.11 (January 17, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.10 (January 17, 2026) | 7 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.9 (January 16, 2026) | 9 | LOG-01-031, LOG-01-304, LOG-01-403, LOG-01-501 |
| 2.1.7 (January 14, 2026) | 15 | LOG-01-019, LOG-01-031, LOG-01-326, LOG-01-444, LOG-01-504, LOG-01-512 |
| 2.1.6 (January 13, 2026) | 25 | LOG-01-408 |
| 2.1.5 (January 12, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.4 (January 11, 2026) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.3 (January 9, 2026) | 13 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.1.2 (January 9, 2026) | 22 | LOG-01-211 |
| 2.1.0 (January 7, 2026) | 109 | LOG-01-027, LOG-01-028, LOG-01-211, LOG-01-227, LOG-01-302, LOG-01-311, LOG-01-328, LOG-01-404, LOG-01-501, LOG-01-510, LOG-01-514, LOG-01-516 |
| 2.0.76 (January 7, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.75 (January 7, 2026) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.74 (December 19, 2025) | 13 | LOG-01-133, LOG-01-405 |
| 2.0.73 (December 19, 2025) | 9 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.72 (December 17, 2025) | 10 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.71 (December 16, 2025) | 7 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.70 (December 15, 2025) | 12 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.69 (December 13, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.68 (December 12, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.67 (December 12, 2025) | 11 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.65 (December 11, 2025) | 6 | LOG-01-202 |
| 2.0.64 (December 10, 2025) | 14 | LOG-01-120, LOG-01-127, LOG-01-412 |
| 2.0.62 (December 9, 2025) | 7 | LOG-01-330 |
| 2.0.61 (December 7, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.60 (December 6, 2025) | 6 | LOG-01-235 |
| 2.0.59 (December 4, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.58 (December 3, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.57 (December 3, 2025) | 2 | LOG-01-326 |
| 2.0.56 (December 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.55 (November 26, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.54 (November 26, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.52 (November 24, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.51 (November 24, 2025) | 9 | LOG-01-328 |
| 2.0.50 (November 21, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.49 (November 21, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.47 (November 19, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.46 (November 19, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.45 (November 18, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.43 (November 18, 2025) | 8 | LOG-01-312, LOG-01-514 |
| 2.0.42 (November 15, 2025) | 1 | LOG-01-515 |
| 2.0.41 (November 14, 2025) | 12 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.37 (November 11, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.36 (November 7, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.35 (November 6, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.34 (November 5, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.33 (November 4, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.32 (November 4, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.31 (October 31, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.30 (October 30, 2025) | 16 | LOG-01-311, LOG-01-513, LOG-01-514 |
| 2.0.28 (October 27, 2025) | 9 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.27 (October 24, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.25 (October 21, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.24 (October 20, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.22 (October 17, 2025) | 4 | LOG-01-327 |
| 2.0.21 (October 18, 2025) | 5 | LOG-01-328 |
| 2.0.20 (October 16, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.19 (October 15, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.17 (October 15, 2025) | 6 | LOG-01-513 |
| 2.0.15 (October 14, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.14 (October 10, 2025) | 7 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.13 (October 9, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.12 (October 9, 2025) | 11 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.11 (October 8, 2025) | 4 | LOG-01-422 |
| 2.0.10 (October 8, 2025) | 6 | LOG-01-302 |
| 2.0.9 (October 6, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.8 (October 4, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.5 (October 4, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.1 (September 30, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 2.0.0 (September 29, 2025) | 10 | LOG-01-240 |
| 1.0.126 (September 26, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.124 (September 25, 2025) | 5 | LOG-01-320 |
| 1.0.123 (September 23, 2025) | 7 | LOG-01-434 |
| 1.0.120 (September 19, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.119 (September 19, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.117 (September 19, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.115 (September 16, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.113 (September 13, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.112 (September 12, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.111 (September 10, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.110 (September 10, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.109 (September 9, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.106 (September 5, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.97 (August 29, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.94 (August 27, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.93 (August 26, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.90 (August 25, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.88 (August 22, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.86 (August 22, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.85 (August 19, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.84 (August 18, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.83 (August 18, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.82 (August 16, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.81 (August 14, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.80 (August 14, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.77 (August 14, 2025) | 4 | LOG-01-116 |
| 1.0.73 (August 11, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.72 (August 11, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.71 (August 7, 2025) | 2 | LOG-01-120 |
| 1.0.70 (August 7, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.69 (August 5, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.68 (August 4, 2025) | 7 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.65 (July 31, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.64 (July 30, 2025) | 5 | LOG-01-514 |
| 1.0.63 (July 29, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.62 (July 28, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.61 (July 25, 2025) | 8 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.60 (July 24, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.59 (July 23, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.58 (July 23, 2025) | 3 | LOG-01-312 |
| 1.0.57 (July 23, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.56 (July 23, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.55 (July 23, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.54 (July 19, 2025) | 5 | LOG-01-312 |
| 1.0.53 (July 18, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.52 (July 18, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.51 (July 11, 2025) | 9 | LOG-01-001 |
| 1.0.48 (July 10, 2025) | 7 | LOG-01-022, LOG-01-115 |
| 1.0.45 (July 10, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.44 (July 7, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.43 (July 3, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.42 (July 3, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.41 (July 3, 2025) | 5 | LOG-01-312 |
| 1.0.40 (July 3, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.39 (July 3, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.38 (June 30, 2025) | 1 | LOG-01-310 |
| 1.0.37 (June 30, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.36 (June 30, 2025) | 2 | LOG-01-238 |
| 1.0.35 (June 25, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.34 (June 24, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.33 (June 24, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.32 (June 24, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.31 (June 24, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.30 (June 24, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.29 (June 24, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.28 (June 24, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.27 (June 18, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.25 (June 16, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.24 (June 16, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.23 (June 16, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.22 (June 12, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.21 (June 12, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.18 (June 9, 2025) | 8 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.17 (June 9, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.11 (June 4, 2025) | 5 | LOG-01-010 |
| 1.0.10 (June 4, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.8 (June 2, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.7 (June 2, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.6 (June 2, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.4 (May 28, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.1 (May 22, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 1.0.0 (May 22, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.125 (May 21, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.117 (May 17, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.108 (May 13, 2025) | 6 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.107 (May 9, 2025) | 1 | LOG-01-412 |
| 0.2.106 (May 9, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.105 (May 8, 2025) | 4 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.102 (May 5, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.100 (May 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.98 (May 1, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.96 (May 1, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.93 (April 30, 2025) | 2 | LOG-01-415 |
| 0.2.82 (April 25, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.75 (April 21, 2025) | 5 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.74 (April 18, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.72 (April 18, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.70 (April 17, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.69 (April 17, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.67 (April 17, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.66 (April 17, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.63 (April 17, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.61 (April 2, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.59 (April 2, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.54 (April 2, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.53 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.50 (April 2, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.49 (April 2, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.47 (April 2, 2025) | 3 | LOG-01-001 |
| 0.2.44 (April 2, 2025) | 1 | LOG-01-434 |
| 0.2.41 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.37 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.36 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.34 (April 2, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.32 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.31 (April 2, 2025) | 2 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.30 (April 2, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.26 (April 2, 2025) | 3 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |
| 0.2.21 (April 2, 2025) | 1 | 0 (UI / install / IDE / cloud / bug fixes without a stated behaviour, or not read: see Doubts) |

### Rules

### Topic: context and compaction (changelog buckets `compact`, read by LOG lead)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-001 | Auto-compaction fires only shortly before the window is full (1M models compact at about 967K, i.e. window minus an output reserve), not at an early fixed threshold | 0.2.47 added; 1.0.51 warn 60%->80%; 2.1.14 block at ~98% not 65%; 2.1.247 Sonnet 5 at ~967K; 2.1.260 Opus/Fable "shortly before" 1M | SAME | harness/context.py:379-405 (trigger = window - 33K); harness/config.py:101-103; config.ui.yaml:33 | NO | Benchmarks (config.yaml) still use the older 60K/85K/100K thresholds |
| LOG-01-002 | Thrash guard: if the context refills to the limit right after compacting 3 times in a row, stop with an actionable error instead of burning calls; consecutive compaction failures stop after 3 attempts (circuit breaker) | 2.1.76 circuit breaker 3; 2.1.89 thrash 3-in-a-row; 2.1.307 fewer false thrash errors on many PDF/image results | SAME | harness/context.py:32, 396-403 | NO | A failed summary frees little, so it also counts toward the 3 |
| LOG-01-003 | When the summariser's reply contains no summary, ask for the summary once more before replacing the conversation | 2.1.311 | MISSING | harness/context.py:367-374 (empty reply keeps the older partial summary, then "(summary unavailable)" replaces the history) | ADOPT | One retry when `res.content` is empty; never drop history for an empty summary |
| LOG-01-004 | "Prompt is too long" is recovered by compacting and continuing; if the compacted request is still too long, compact again keeping less of the recent conversation; dense text (base64, SVG) in the kept part must shrink too | 2.1.142 seed from overflow size; 2.1.269 no complete exchange; 2.1.284 compact once more; 2.1.288 zero-usage case; 2.1.310 dense text; 2.1.311 200K overflow | PARTIAL | harness/orchestrator.py:680-734 (mask -> summarize keep_last=4 -> minimal); harness/context.py:347-355 | CHECK | The kept tail is counted in messages (6, then 4), not tokens: a huge tool result in the tail survives every step until `minimal` |
| LOG-01-005 | A very large first prompt is summarised on its own instead of being left out of (or kept whole beside) the summary | 2.1.281 | PARTIAL | harness/context.py:356, 374 (every user message kept verbatim) | CHECK | A pasted 300K-token user message stays verbatim after every compaction, so compaction cannot free it; cap or summarise user messages over a size |
| LOG-01-006 | When compaction must leave the oldest messages out to fit, the agent is told | 2.1.305 | SAME | harness/context.py:322-345, 364-370 (chunked, refined summary: nothing is cut unseen) | NO | Harness never drops; it chunks |
| LOG-01-007 | After compaction the skill list is sent again (`/reload-skills` re-sends it) | 2.1.299; 2.1.304 | SAME | harness/context.py:91-98 (skills index is part of the system message, never compacted) | NO | |
| LOG-01-008 | After compaction, skills invoked earlier are not re-executed against the next message and their original arguments are not re-run as a new request | 2.1.119; 2.1.239; 2.1.292 (reserved user skill) | SAME | harness/orchestrator.py:808-828 (bodies re-attached as "loaded earlier", no arguments) | NO | |
| LOG-01-009 | After compaction the model must not treat its own last actions before the summary as still to do (no retracting or redoing finished work) | 2.1.293 | PARTIAL | harness/prompts.py:106-114 (summary keeps "done" and "open"), 138 (COMPACTED_NOTE has no "already done" line) | CHECK | Add one line to COMPACTED_NOTE: work listed as done in the summary is done; continue from the next step |
| LOG-01-010 | Re-attached after compaction: recently read files, the task/todo list, plan mode, running background commands (so they are not started twice), MCP tools, scheduled tasks, session name | 1.0.11 todos; 2.1.47 plan mode, name; 2.1.271 background commands; 2.1.290 scheduled tasks; 2.1.300 MCP tools | SAME | harness/orchestrator.py:808-869; harness/config.py:104-105; harness/prompts.py:138-142 | NO | No plan mode / MCP / scheduler in the harness |
| LOG-01-011 | After compaction memory files (MEMORY.md, CLAUDE.md) are re-read fresh, not the stale copy from session start | 2.1.311; 2.1.275 stable age note; 2.1.287 no double attach | PARTIAL | harness/api.py:95-100 (Memory read once when the Orchestrator is made); harness/context.py:96-97 | CHECK | Memory edited through /memory during a chat stays stale until a new session |
| LOG-01-012 | After compaction the agent is told the current git status, not the one from session start | 2.1.269 | N/A | - | NO | Harness injects no git status |
| LOG-01-013 | The compaction prompt asks the model to keep the user's sensitive instructions | 2.1.139 | SAME | harness/context.py:347-374 (user messages kept verbatim) | NO | |
| LOG-01-014 | Compaction runs with the conversation's own system prompt and thinking settings (it is a continuation of the same conversation, so it reuses the prompt cache; images kept for cache reuse) | 2.1.70 images; 2.1.198 thinking; 2.1.247 own system prompt | DIFFERENT | harness/context.py:367-369 (separate SUMMARIZER_AUTO_SYSTEM call, thinking off, text only) | CHECK | A summary request built as "system + history + summarise request" would hit vLLM's prefix cache on the first chunk; measure before changing |
| LOG-01-015 | Compaction falls back to the fallback model chain on refusal / overload | 2.1.178; 2.1.282 | N/A | - | NO | One local model; on error the harness masks instead (context.py:393-395) |
| LOG-01-016 | Idle compaction: a 200K+ conversation idle about 54 min is compacted before its 1-hour prompt cache expires (`CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS`, `idleCompaction`) | 2.1.299; 2.1.302 `/config` row | N/A | - | NO | vLLM prefix cache has no paid TTL |
| LOG-01-017 | Auto-compact window settings: `CLAUDE_CODE_AUTO_COMPACT_WINDOW` (k/M suffixes, warns when out of range), per-model `/autocompact`, `DISABLE_COMPACT` can only switch compaction off; a subagent's `autoCompactWindow` can only lower the window | 2.1.141; 2.1.288; 2.1.296; 2.1.304; 2.1.311; 2.1.312 | PARTIAL | harness/config.py:101-103 (one window for every agent) | NO | Subagent windows are not needed at current subagent sizes |
| LOG-01-018 | Unknown model IDs are held to the assumed context window; token counts use server-reported values (no over-count of thinking / tool_use blocks); the first request uses the server's limits | 2.1.75; 2.1.223; 2.1.273; 2.1.288 | SAME | harness/context.py:86-131, 294-304 (anchor on server prompt_tokens; window from /v1/models) | NO | |
| LOG-01-019 | The blocking limit uses the effective window, which reserves room for max output tokens | 2.1.7; 2.1.21 | SAME | harness/orchestrator.py:766-774 | NO | |
| LOG-01-020 | The kept tail never breaks a tool call from its result (API 400 on half batches) | 2.1.69; 2.1.274 | SAME | harness/context.py:352-354, 412-413, 440-442 | NO | |
| LOG-01-021 | Rewind menu can "Summarize from here" / "Summarize up to here" (partial compaction keeping recent turns) | 2.1.32; 2.1.141 | MISSING | harness/orchestrator.py:190-211 (rewind cuts only) | CHECK | UI feature; low priority |
| LOG-01-022 | PreCompact hook can block compaction (exit 2 or `{"decision":"block"}`); PostCompact fires after | 1.0.48; 2.1.76; 2.1.105 | MISSING | harness/hooks.py:356-361 (PreToolUse, PostToolUse, Stop, SubagentStop only) | NO | No hook users today |
| LOG-01-023 | Tool results over 50K characters are saved to disk and the model gets a reference (was 100K) | 2.1.51 | SAME | harness/tools/base.py:125-156; harness/config.py:93 (8,000 tokens, stricter) | NO | |
| LOG-01-024 | Binary tool output (PDF, Office, audio) is saved to disk with the right extension instead of base64 in context; WebFetch also saves binary responses next to its summary | 2.1.69 | PARTIAL | harness/tools/web.py:373 (binary is an error, not saved) | ADOPT | Save the body to /work/downloads/<name>.<ext> and return the path; the docs tools can then open it |
| LOG-01-025 | Each skill description in the listing is capped (now 1,536 characters, with a startup warning when one is cut); the whole skill list has a budget of 2% of the context window | 2.1.32 budget 2%; 2.1.86 cap 250 -> 2.1.105 cap 1,536 + warning; 2.1.178 warning names how many | MISSING | harness/prompts.py:160-166 (full description, no cap) | ADOPT | Cheap guard as skills grow (cap per description + total budget) |
| LOG-01-026 | Read uses a compact line-number format and de-duplicates unchanged re-reads | 2.1.86 | PARTIAL | harness/tools/fs.py:96-97 (six-digit number, bar, space); fs.py:206-282 (re-read always returns the full text) | CHECK | Dedupe is safe only while the earlier result is still in context (not masked/cleared); test before adopting |
| LOG-01-027 | A whole-file read over the token limit returns its first part with a "PARTIAL view" notice instead of an error; `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` overrides the limit | 2.1.0; 2.1.145 | SAME | harness/tools/fs.py:262-276; harness/config.py:90; config.ui.yaml:30 | NO | |
| LOG-01-028 | A reply cut at the output token limit is continued automatically instead of ending with an error (also after a non-streaming fallback) | 2.1.0; 2.1.299 | SAME | harness/orchestrator.py:502-515; config.ui.yaml:64 | NO | |
| LOG-01-029 | A nested instruction file over the size limit loads only its start; the "too long" threshold scales with the context window | 2.1.169; 2.1.309 | SAME | harness/memory.py:21, 40-42 (2,000 chars) | NO | |
| LOG-01-030 | The agent is reminded to compact its MEMORY.md index when it nears the size limit | 2.1.186 | DIFFERENT | harness/memory.py:60-77 (nightly LLM consolidation, the agent has no memory tool) | NO | |
| LOG-01-031 | MCP tool descriptions over 10% of the window are deferred and found through tool search (`auto:N`) | 2.1.7; 2.1.9 | N/A | - | NO | Fixed small tool set, no MCP |
| LOG-01-032 | A subagent's finished report survives the parent's compaction; completion notices carry the output file path so results can be recovered | 2.1.71; 2.1.83; 2.1.280 | SAME | harness/subagents.py:79-86 (synchronous; result and output path in the tool result) | NO | |
| LOG-01-033 | Default max output for Opus 4.6 is 64K, upper bound 128K | 2.1.77 | N/A | harness/config.py:120-125 | NO | Owner thinking budgets 6K/12K/24K; max_tokens per effort |

### Topic: subagents (changelog bucket `agent`, lines 1-398, read by LOG lead)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-040 | A subagent's result reaches the parent under a header that marks it as subagent output, with the result indented, so its text cannot pass as the session's own instructions | 2.1.277 | PARTIAL | harness/subagents.py:83-91 (header line, result pasted raw) | ADOPT | Indent / fence the result and say it is the subagent's report, data not instructions |
| LOG-01-041 | Subagents treat messages from the agent that launched them as task direction; an agent's message is never the user's approval | 2.1.198 | SAME | harness/subagents.py:65 (same ApprovalGate: approvals still go to the user) | NO | |
| LOG-01-042 | Subagents are discouraged from re-delegating their whole task | 2.1.203 | SAME | harness/subagents.py:53-55 (no grandchildren) | NO | |
| LOG-01-043 | Nesting depth: subagents may spawn subagents up to depth 3 by default (`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`); foreground and background share the limit; forks count toward it; resumed agents keep their depth | 2.1.172 (5 levels) -> 2.1.181 -> 2.1.187 -> 2.1.217 (off) -> 2.1.219 (3) | DIFFERENT | harness/subagents.py:2-3, 53-55 | NO | Deliberate: two levels for a 27B local model |
| LOG-01-044 | Concurrent subagents capped at 20 by default (`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`); the per-session 200-spawn cap was removed | 2.1.212 cap 200 -> 2.1.217 concurrency 20 -> 2.1.224 spawn cap removed | DIFFERENT | harness/config.py:120-125 (subagents_allowed 0/2/4/8); harness/subagents.py:104-118 (semaphore 4) | NO | Budget per effort, by design |
| LOG-01-045 | Subagents run in the background by default; the parent keeps working and is notified on completion; it reports still-running agents' status instead of inventing results | 2.1.193; 2.1.198; 2.1.211; 2.1.232; 2.1.302 | DIFFERENT | harness/subagents.py:73-76 (run awaited inside the tool call) | CHECK | Needs vLLM concurrency tests; wide_research already runs items in parallel |
| LOG-01-046 | A subagent stopped at its `maxTurns` returns its output marked partial, with a hint to continue it | 2.1.246 | SAME | harness/subagents.py:87-91 | NO | |
| LOG-01-047 | A subagent cut off by a rate limit, server error or dropped stream returns its partial work (or auto-continues) instead of failing silently or empty | 2.1.199; 2.1.200; 2.1.257 | PARTIAL | harness/subagents.py:73-76 (exception propagates); harness/tools/base.py:87-88 ("[error] run_subagent failed") | ADOPT | Catch the error in _run_sub, save state, return PARTIAL + resume handle like a step-cap stop |
| LOG-01-048 | Fork subagents inherit the full conversation and prompt cache; forks launched together are each told which launch is their own; a fork runs under its parent's permission mode | 2.1.232; 2.1.285; 2.1.302 (default on everywhere); 2.1.307 | MISSING | harness/subagents.py:62-66 (fresh context only) | CHECK | A fork would reuse vLLM's prefix cache; size it first |
| LOG-01-049 | Subagents inherit the parent session's permission mode (Task `mode` parameter deprecated) | 2.1.212 | SAME | harness/subagents.py:65 | NO | |
| LOG-01-050 | An agent's tool list that resolves to nothing, or a missing / unavailable `subagent_type`, returns a clear error naming the valid entries | 2.1.208; 2.1.235 | SAME | harness/subagents.py:36-37, 139 (enum of kinds) | NO | |
| LOG-01-051 | Subagents may skip CLAUDE.md (`omitClaudeMd`) and preload at most 32 skills from `skills` | 2.1.271; 2.1.295 | SAME | harness/subagents.py:62-66 (no memory_text, skills loaded on demand) | NO | |
| LOG-01-052 | A subagent's run ends as soon as it hands its report back (no extra turns) | 2.1.285 | SAME | harness/orchestrator.py:519-534 | NO | |
| LOG-01-053 | Finished / stopped subagents can be resumed (SendMessage) with their own context, model override, tool restrictions and depth | 2.1.187; 2.1.211; 2.1.216; 2.1.246; 2.1.257; 2.1.295 | SAME | harness/subagents.py:56-57, 73-74, 96-101 | NO | |
| LOG-01-054 | Background commands started by subagents have no time limit (a limit applies only in unattended sessions) | 2.1.260; 2.1.288 | DIFFERENT | harness/orchestrator.py:249-250, 407-412 (every job killed at run end) | NO | Owner rule: 0 orphans at run end |
| LOG-01-055 | Spend cap: once `--max-budget-usd` is reached, new subagent spawns are denied and running ones halted | 2.1.217 | PARTIAL | harness/subagents.py:62-76 (sub-Orchestrator has its own HookState; its tokens are not added to the parent's 600K budget) | CHECK | Count subagent usage into the parent message budget (owner's 600K per message) |
| LOG-01-056 | Stop/SubagentStop hooks may return `hookSpecificOutput.additionalContext` to give feedback and keep the turn going; SubagentStop fires once per finished subagent and its matcher filters on agent type | 2.1.163; 2.1.275; 2.1.311 | SAME (re-checked 2026-11-04: orchestrator.py:701-726 `_stop_hook`; tests/test_fix_c_hooks.py TestStopHook 8/8) | harness/orchestrator.py:701-726; harness/hooks.py | NO | done (C9 hooks fix) |
| LOG-01-057 | Auto mode blocks destructive git (`git reset --hard`, `git checkout -- .`, `git clean -fd`, `git stash drop`), `git commit --amend` of commits it did not make, and `terraform/pulumi/cdk destroy`, unless the user asked | 2.1.183 | PARTIAL | harness/approvals.py:19 (`git push`, `git reset --hard` only) | ADOPT | Add the other patterns to _DESTRUCTIVE |
| LOG-01-058 | Subagent spawns, SendMessage and the hand-back are reviewed by the auto-mode classifier | 2.1.178; 2.1.222; 2.1.271 | DIFFERENT | harness/approvals.py:66-90 (rule gate on each inner call) | NO | No classifier; inner calls are gated |
| LOG-01-059 | Subagent results carry token count, tool uses and duration | 2.1.30 | PARTIAL | harness/subagents.py:85-86 (steps only) | NO | |
| LOG-01-060 | Worktree isolation keeps a subagent's git commands in its own worktree | 2.1.210; 2.1.216 | N/A | harness/subagents.py:61 (shared /work by design) | NO | |
| LOG-01-061 | Permission rules can name agent types and tool parameters (`Agent(type)`, `Tool(param:value)`) | 2.1.178; 2.1.186 | N/A | harness/approvals.py:66-90 | NO | No rule language; category gate |
| LOG-01-062 | Prompt / agent hooks: at most 24 at a time per session (12 per event), timeout under 1 s counts as 1 s | 2.1.302; 2.1.312 | N/A | harness/hooks.py:416-418 | NO | Command hooks only |

### Topic: Bash tool (bucket `bash`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-100 | The Bash description must not claim the working directory persists between calls; when a command is moved to the background, the result says the shell's cwd is unchanged | 2.1.210; 2.1.311 | SAME | harness/tools/shell.py:40-41, 159-161 | NO | |
| LOG-01-101 | Bash takes a short `description` of what the command does, written in plain words rather than echoing the command (alias `command_description` accepted) | 2.1.267; 2.1.295 | MISSING | harness/tools/shell.py:28-37 (no description field) | CHECK | Only useful if the chat UI shows it on the tool card |
| LOG-01-102 | The Bash description says command output is shown to the model, not reliably to the user | 2.1.224 | MISSING | harness/tools/shell.py:38-48 | ADOPT | One sentence; stops "see the output above" answers |
| LOG-01-103 | Sandbox violations (which file or network access was denied, and why) are returned in the Bash result, even when the command still exits 0 | 2.1.224; 2.1.243 | SAME | harness/netproxy.py:84-87 (403 body names the host); harness/sandbox.py:116-118 | NO | bwrap file denials arrive as the command's own stderr |
| LOG-01-104 | A full disk is reported plainly (disk full, folder to free, nothing ran), not hidden behind "exit code 1" or a raw ENOSPC path | 2.1.282; 2.1.305; 2.1.309 | MISSING | harness/sandbox.py:157 (RLIMIT_FSIZE only) | CHECK | Low priority |
| LOG-01-105 | Runaway output is bounded: background tasks killed past 5 GB of output; optional per-command memory cgroup (`CLAUDE_CODE_TOOL_MEMORY_LIMIT`); idle background shells reaped under memory pressure | 2.1.77; 2.1.193; 2.1.233; 2.1.274 (only at critical memory) | SAME | harness/config.py:50-54; harness/sandbox.py:149-163 (RLIMIT_AS / CPU / FSIZE 2048 MB / NPROC) | NO | |
| LOG-01-106 | Stopping a command kills its whole process tree, SIGTERM first so cleanup handlers run, then SIGKILL; background processes of an agent are cleaned up when it exits | 2.1.73; 2.1.160; 2.1.212 | SAME | harness/fixes.py:317-352 (killpg SIGTERM then SIGKILL); harness/sandbox.py:166 (setsid) | NO | |
| LOG-01-107 | A failed Bash call in a parallel batch does not cancel the other calls; each returns its own result | 2.1.161 | SAME | harness/orchestrator.py:547-642 | NO | |
| LOG-01-108 | Removal of `/`, `$HOME`, critical dirs, `rm -rf "$(pwd)"`, or rm hidden in `bash -c` always asks, even under allow rules or sandbox auto-allow | 2.1.116; 2.1.273; 2.1.281; 2.1.288 | SAME | harness/approvals.py:19-31 (every rm / rmdir / shred / find -delete / os.remove needs approval) | NO | |
| LOG-01-109 | Commands the checker cannot analyse fail closed: over 10,000 characters, a dangling `&&` or double-bar operator, odd redirects, zsh-only syntax, special shell variables -> prompt | 2.1.214; 2.1.246; 2.1.251; 2.1.257; 2.1.273 | DIFFERENT | harness/approvals.py:19-31 (regex categories, no parser) | NO | The bwrap sandbox, not a parser, is the boundary |
| LOG-01-110 | Deny rules match commands behind wrappers (`env`, `sudo`, `watch`, `ionice`, `setsid`) and env-var prefixes; `find` allow rules never approve `-exec` / `-delete` | 2.1.113; 2.1.289 | SAME | harness/approvals.py:22-27 (word match anywhere in the command; `find ... -delete` pattern) | NO | `find -exec rm` is caught by the rm word |
| LOG-01-111 | If the sandbox is enabled but cannot start, exit with an error instead of running unsandboxed (`sandbox.failIfUnavailable`) | 2.1.78; 2.1.83 | SAME | harness/config.py:47; harness/sandbox.py (fail_closed self-test) | NO | |
| LOG-01-112 | Credentials are kept out of commands: subprocess env scrub (`CLAUDE_CODE_SUBPROCESS_ENV_SCRUB`), `sandbox.credentials` blocks credential files and secret env vars | 2.1.83; 2.1.187; 2.1.224 | SAME | harness/sandbox.py:116-118 (`--clearenv`, only listed env set) | NO | |
| LOG-01-113 | Sandbox network: strict allowlist denies other hosts without prompting (`sandbox.network.strictAllowlist`), `deniedDomains` beats wildcards, per-command `allowed_domains` in auto mode | 2.1.97; 2.1.113; 2.1.219; 2.1.271 | SAME | harness/netproxy.py:84-89; harness/config.py:58; config.ui.yaml:18-21 (UI has full network by owner decision) | NO | |
| LOG-01-114 | The sandboxed Bash prompt no longer lists the allowed hosts, so the model tries a request instead of assuming it is blocked | 2.1.243 | DIFFERENT | harness/prompts.py:21-24 (Web on/off line) | NO | Owner Web toggle |
| LOG-01-115 | Bash output over the inline limit (30K) goes to a file; progress shows the last 5 lines while it runs | 1.0.48; 2.1.205 | SAME | harness/tools/base.py:125-156 (8,000-token cap + /spill file) | NO | No live progress lines in the UI |
| LOG-01-116 | Commands are passed to the shell verbatim: heredocs, template literals `${...}`, `!` in pipes and backslash continuations must survive | 2.1.32; 2.1.47; 2.1.75; 1.0.77 | SAME | harness/sandbox.py:206-211 (cmd handed to bash as one argument) | NO | |
| LOG-01-117 | Restricted mode removes the command/code tools and WebFetch and keeps file tools inside the working directory | 2.1.248 | SAME | harness/orchestrator.py:99, 281-285 (tool_allowlist) | NO | |
| LOG-01-118 | Checkpoints and `/rewind` cover files changed through Bash, subagents and other tools, not only the file tools | 2.1.309; 2.1.311 | SAME | harness/workspace.py:52-76 (git commit of the whole workspace per user message) | NO | |

### Topic: background tasks and Monitor (bucket `bg`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-120 | Background commands and agents report back by notification; the model should not poll the output file or sleep while they run | 1.0.71 Ctrl-B; 2.0.64 async + wake; 2.1.243; 2.1.300 | DIFFERENT | harness/tools/shell.py:32-36, 132-138 (poll with wait_s is the only way) | CHECK | The loop has no mid-turn wake-up; poll(wait_s) is a blocking wait, which is the closest equivalent |
| LOG-01-121 | Monitor tool streams a background script's events; final output and exit arrive as one notification; a watch that ends with no output says so | 2.1.98; 2.1.221; 2.1.274 | PARTIAL | harness/fixes.py:294-316 (poll returns new output and exit code) | NO | Covered by poll for our use |
| LOG-01-122 | Long tool calls move to the background automatically (MCP calls after 2 minutes, `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`) | 2.1.212 | SAME | harness/tools/shell.py:150-162 (bash moved to background at its timeout) | NO | |
| LOG-01-123 | Long tool calls send a periodic progress heartbeat instead of going silent | 2.1.214; 2.1.210 elapsed counter | MISSING | harness/orchestrator.py:296, 618 (tool_start / tool_end events only) | CHECK | UI only |
| LOG-01-124 | Background shell tasks report benign non-zero exits (grep with no match) as success, as foreground Bash does | 2.1.196; 2.1.280 | PARTIAL | harness/hooks.py:290-299 (foreground only); harness/fixes.py:316 (poll prints raw exit) | ADOPT | Reuse benign_exit1 in the poll result |
| LOG-01-125 | While a background command it started is running, the agent idles (no filler messages or repeated log reads) | 2.1.257 | SAME | harness/orchestrator.py:628-631 (poll of a running job is not a repeat) | NO | |
| LOG-01-126 | Task output / stop on an unknown id returns an error listing the running tasks by id | 2.1.203 | SAME | harness/fixes.py:297-299 | NO | |
| LOG-01-127 | BashOutput / AgentOutput replaced by one TaskOutput tool | 2.0.64 | SAME | harness/tools/shell.py:34-35 (poll / kill on bash) | NO | |

### Topic: Grep and Glob (bucket `search`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-130 | If the search could not run (program failed, out of processes / memory / handles), Grep and Glob return an error saying so, never "no matches" | 2.1.277; 2.1.301 | PARTIAL | harness/tools/fs.py:443-450 (unreadable files skipped silently) | NO | Python search; only per-file read errors |
| LOG-01-131 | Grep accepts grep-style `-l`, `-c`, `-r` flags instead of failing | 2.1.295 | PARTIAL | harness/tools/fs.py:421-425 (aliases for output_mode and -i only) | ADOPT | Map -l -> files_with_matches, -c -> count, ignore -r |
| LOG-01-132 | Paging past the end of Grep content says there are no entries at that offset, not "no matches" | 2.1.210 | SAME | harness/tools/fs.py:476-478 | NO | |
| LOG-01-133 | An LSP tool gives definitions / references; results from gitignored files are excluded | 2.0.74; 2.1.47 | N/A | - | NO | Document work, no code-intelligence server |

### Topic: interrupts, queued messages, resume (bucket `loop`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-140 | A session interrupted during tool execution must resume without API errors: every interrupted tool call gets a result saying it was interrupted (not "the user rejected it") | 2.1.21; 2.1.296 | MISSING | harness/orchestrator.py:238-240 (state saved on cancel); harness/llm.py:50-85 (no repair of a tool call left without a result) | ADOPT | On CancelledError, add "[interrupted by the user before it finished]" results for unanswered calls before save_state; verify with a stop-mid-tool test |
| LOG-01-141 | A message sent while the agent works is never lost, including when the turn ends at the turn cap; an interrupted turn is auto-resumed only if recent and not ended by the cap | 2.1.205; 2.1.269; 2.1.285 | PARTIAL | harness/orchestrator.py:255-258 (follow_up keeps context); harness/queue.py | CHECK | Check the UI queue path when a run ends by budget |
| LOG-01-142 | SIGTERM in headless mode terminates running commands and exits 143 without inventing denials | 2.1.212; 2.1.236 | SAME | harness/orchestrator.py:238-250 (_kill_jobs in finally) | NO | |

### Topic: Read tool (bucket `read`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-200 | Read has an `allow_large` option: read a text file past the usual size limits in one call when the whole file is needed and the context has room | 2.1.296 | MISSING | harness/tools/fs.py:187-191, 228-232 (256 KB / token cap always applies) | CHECK | With a 1M window a 60K-token CSV could be read whole; test with bank statements |
| LOG-01-201 | Binary files (.xlsm, .parquet, .epub, .heic, ...) are never read as text; the message names a skill or shell command that can read the format | 2.1.290; 2.1.301 | PARTIAL | harness/tools/fs.py:33 (fixed extension list), 220-222 (message SAME), 233 (other binaries decoded with errors="replace") | ADOPT | Detect binary by content (NUL bytes in the first 8 KB), not only by extension |
| LOG-01-202 | Images: format detected from the bytes, not the extension; sources over 128 MB refused; an image that fails processing is never put into context oversized | 2.0.65; 2.1.71; 2.1.302 | CHECK | harness/tools/docs.py:32, 468, 488 (prepare_image, 8000 px per side) | CHECK | Size cap and byte sniffing not verified |
| LOG-01-203 | PDFs: `pages` parameter (e.g. "1-5"); a PDF over 10 pages is read in ranges; limits 100 pages / 20 MB per request; an empty `pages` counts as omitted; a list like "6,9,15" is refused with advice to read ranges separately | 2.1.30; 2.1.31; 2.1.292; 2.1.295 | SAME | harness/tools/fs.py:37, 115-135, 145-172 (lists accepted, 20 pages per call) | NO | Harness accepts lists; more permissive, fine |
| LOG-01-204 | A file viewed through Bash (`cat`, `sed -n`, `head`, `tail`, single-file `grep`) counts as read for the read-before-edit check; a `cat` that printed nothing does not | 2.1.89; 2.1.144; 2.1.160; 2.1.295 | MISSING | harness/tools/fs.py:58-68 (only read / write count) | CHECK | Qwen often views with cat then edits and gets "read first"; needs a safe parser for single-file views |
| LOG-01-205 | Write: newer models may overwrite an existing unread file (as Edit allows); older models still need a read first; a huge instruction file seen only partly must be read in full or edited in place | 2.1.228; 2.1.312 | SAME | harness/tools/fs.py:300-306 (full read required, the older-model rule) | NO | Conservative rule kept for the 27B model |
| LOG-01-206 | Tool inputs are forgiving: stray parameters are ignored, `file_path` / `path` / `file_text` / `file_content` aliases accepted, numbers sent as padded strings parsed | 2.1.72; 2.1.140; 2.1.280; 2.1.281; 2.1.292 | PARTIAL | harness/tools/base.py:75-80 (stray keys dropped), but `file_path` for `path` or `file_text` for `content` gives "[error] bad arguments" (base.py:85-86) | ADOPT | Small alias map in ToolRegistry.call |
| LOG-01-207 | A rewind clears the file-read tracking of the rewound turns (else stale "unchanged since last read" or edits of unseen content) | 2.1.260 | PARTIAL | harness/orchestrator.py:190-211 (messages cut; files_read / read_stamps kept) | ADOPT | Drop files_read entries whose read happened after the cut, or clear all and let the model re-read |
| LOG-01-208 | A very long single line read with offset/limit returns a clean error instead of loading the whole line | 2.1.208 | SAME | harness/tools/fs.py:249-254, 268-271 | NO | |
| LOG-01-209 | A background task's output is read with Read on its output file (TaskOutput removed) | 2.1.83 deprecated; 2.1.277 removed | SAME | harness/tools/shell.py:65-73, 145 (job output files under /spill, readable with read) | NO | poll kept as well |
| LOG-01-210 | The system prompt steers the model to the dedicated tools (Read, Edit, Glob, Grep) instead of cat / sed / grep / find in Bash | 2.1.21; 2.1.31 | SAME | harness/tools/shell.py:47-48; harness/prompts.py:54-55 | NO | |
| LOG-01-211 | Large tool output is saved to disk (cap 1 GB) instead of truncated; the preview says when the saved file was cut | 2.1.0 (30K + path); 2.1.2; 2.1.265 | SAME | harness/tools/base.py:125-156; harness/config.py:54 | NO | |
| LOG-01-212 | Images stripped from context must not make the model re-read the missing media again and again | 2.1.147 | PARTIAL | harness/context.py:29 (stub invites "View it again if you need it") | CHECK | Watch trajectories for view_pages loops after image stubbing |
| LOG-01-213 | MEMORY.md is cut at 200 lines / 25 KB; the agent is told how many lines were cut and where; a memory write that would exceed the limit is an explicit error | 2.1.83; 2.1.210; 2.1.268 | PARTIAL | harness/memory.py:21, 40-42 (2,000 chars, silent cut) | ADOPT | Add "(memory truncated: N more lines not shown)" |
| LOG-01-214 | HTML comments in auto-injected CLAUDE.md are hidden from the model (visible with Read) | 2.1.72 | N/A | harness/memory.py:40-42 | NO | Memory file is written by the harness |
| LOG-01-215 | A null byte in a path fails only that tool call with a clear error | 2.1.281 | SAME | harness/tools/base.py:87-88 | NO | |

### Topic: Edit and Write (bucket `edit`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-220 | Edit succeeds on a file changed since it was read when the target text still matches exactly once (also after a format-on-save hook rewrote it) | 2.1.90; 2.1.208 | SAME | harness/tools/fs.py:344-372 | NO | |
| LOG-01-221 | Edit never rewrites characters it was not asked to: curly quotes stay curly, `\uXXXX` text stays literal; a failed match says "string not found", not a regex error | 2.1.47; 2.1.277 | SAME | harness/tools/fs.py:346-363 (plain str.count / replace) | NO | |
| LOG-01-222 | Write keeps the file's line endings (no silent CRLF/LF conversion) | 2.1.77 | PARTIAL | harness/tools/fs.py:310 (bytes as given); fs.py:365 (edit keeps CRLF) | NO | Overwrite of a CRLF file with LF text changes endings; rare in our use |
| LOG-01-223 | Write to a path that is an existing directory reports a clear error | 2.1.277 | SAME | harness/tools/base.py:87-88 (IsADirectoryError) | NO | |
| LOG-01-224 | One failed write or edit does not abort the other independent file changes in the same turn | 2.1.47 | SAME | harness/orchestrator.py:547-642 | NO | |
| LOG-01-225 | Edit anchors (`old_string`) should be short, just enough to be unique, to save output tokens | 2.1.91 | SAME | harness/tools/fs.py:316-322 ("add a few surrounding lines") | NO | |
| LOG-01-226 | A Bash command that changes files can return a diff of what it changed (`bashEditDiffEnabled`), noting other processes may have written too | 2.1.269; 2.1.293 | MISSING | harness/tools/shell.py:60-62 (file names tracked, no diff) | NO | workspace_files note lists changed files |
| LOG-01-227 | Files created by Write follow the system umask | 2.1.0 | SAME | harness/tools/fs.py:308-310 | NO | |

### Topic: WebFetch / WebSearch (bucket `web`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-230 | WebFetch reads up to 100,000 characters per call, says how much went unread and takes an `offset` to read on | 2.1.290 | SAME | harness/tools/web.py:8-9, 415-437; harness/config.py:226 | NO | |
| LOG-01-231 | WebFetch drops `<style>` and `<script>` contents before conversion | 2.1.105 | SAME | harness/tools/web.py:142 | NO | |
| LOG-01-232 | WebFetch caches pages 15 minutes (`CLAUDE_CODE_WEBFETCH_CACHE_TTL_MS`) and frees expired entries | 2.1.233; 2.1.239 | PARTIAL | harness/config.py:228; harness/tools/web.py:35, 347-356 (expired entries never removed from _CACHE) | NO | Minor memory growth |
| LOG-01-233 | Localhost and dotless hosts are refused with an explanation (and a pointer to curl) | 2.1.268 | SAME | harness/tools/web.py:57-101 | NO | |
| LOG-01-234 | Web fetch / search retry 529 and rate-limited requests with bounded backoff; API errors never come back as page content | 2.1.212 | PARTIAL | harness/tools/web.py:113-137 (no retry), 366-373 (errors labelled) | CHECK | One retry with backoff on 429/5xx |
| LOG-01-235 | Fetch skips summarisation for pre-approved (documentation) sites | 2.0.60 | DIFFERENT | harness/tools/web.py:10, 420-428 (always a separate model call) | NO | |
| LOG-01-236 | WebFetch identifies itself with a recognisable user agent (`Claude-User`) | 2.1.83 | SAME | harness/tools/web.py:32 | NO | |
| LOG-01-237 | WebSearch has a session cap (200, `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION`); when used up, the model is told not to search through a browser either | 2.1.212; 2.1.307 | N/A | harness/config.py:220-224 | OWNER | web_search dropped by the owner |
| LOG-01-238 | The agent is given today's date (web search "takes today's date into context"; background sessions after sleep must be told the correct date) | 1.0.36; 2.1.42 (date moved out of the system prompt for cache hits); 2.1.157 | MISSING | harness/prompts.py:32-96 (no date); no strftime / datetime.now in harness/*.py | ADOPT | Add the date as a per-message note (keeps SYSTEM static for the prefix cache) |

### Topic: checkpoints and rewind (bucket `checkpoint`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-240 | `/rewind` (alias `/undo`) restores the conversation and/or the code to before a chosen prompt; prompts sent while the agent worked are listed too | 2.0.0; 2.1.108; 2.1.290 | SAME | harness/api.py:16, 288-300; harness/workspace.py:52-76; harness/orchestrator.py:190-211 | NO | |
| LOG-01-241 | Rewind reports failure when the backups are missing instead of claiming success, and skips (and counts) paths that are symlinks or hard links | 2.1.216; 2.1.260 | CHECK | harness/workspace.py:52-76 | CHECK | git restore path not verified for these cases |
| LOG-01-242 | Resume restores every tool_use/tool_result pair of parallel calls; a transcript with an orphan tool_use_id self-heals instead of looping on 400 errors | 2.1.80; 2.1.274 | PARTIAL | harness/orchestrator.py:173-188 (load_state as saved) | ADOPT | Same repair as LOG-01-140 at load time |

### Topic: worktrees (bucket `worktree`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-245 | Worktree tools (EnterWorktree / ExitWorktree, `--worktree`) give isolated checkouts; a new branch starts from local HEAD; cleanup never falls back to `rm -rf`; leaving one outside `.claude/worktrees/` asks first | 2.1.49; 2.1.72; 2.1.105; 2.1.128; 2.1.143; 2.1.206 | N/A | - | NO | Per-chat /work folder with git checkpoints instead |

### Topic: hooks (bucket `hooks`, plus hook lines found in `bash`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-300 | Exit code 2 blocks the call even when the hook also printed JSON (valid or not); a stdout `{...}` that is not valid JSON is reported as a hook error, not read as text | 2.1.90; 2.1.214; 2.1.248 | PARTIAL | harness/hooks.py:420-429 (exit 2 blocks; bad JSON silently ignored) | NO | Log-only gap |
| LOG-01-301 | If matching a hook fails or the tool input cannot be serialised, the PreToolUse / PermissionRequest call is blocked (fail closed) | 2.1.288 | PARTIAL | harness/hooks.py:374-381 (bad regex falls back to equality), 413 (json.dumps default=str) | NO | |
| LOG-01-302 | PreToolUse `updatedInput` rewrites the tool input; it is validated like the model's own input (unknown keys dropped, rejected input denies the call) and permission rules / safety checks run again on the rewritten input | 2.0.10; 2.1.0; 2.1.110; 2.1.290; 2.1.300 | MISSING | harness/hooks.py:430-438 (only decision / reason / additionalContext read) | CHECK | No hook users today |
| LOG-01-303 | A hook "allow" or "ask" never overrides a deny rule | 2.1.77; 2.1.101; 2.1.211 | SAME | harness/orchestrator.py:575-592 (PreToolUse hook runs before, never instead of, the approval gate) | NO | |
| LOG-01-304 | PreToolUse `additionalContext` reaches the model, also when the tool call then fails | 2.1.9; 2.1.110 | SAME | harness/orchestrator.py:320-334 | NO | |
| LOG-01-305 | Hook output over 10,000 characters is saved to a file and the model gets the path plus a 2,000-character preview; megabytes of hook (or background agent) error output can no longer overflow the conversation | 2.1.89; 2.1.247 | MISSING | harness/orchestrator.py:327-333, 346-348, 364 (hook reason / context appended whole) | ADOPT | Pass hook text through cap_output (harness/tools/base.py:125) |
| LOG-01-306 | `<system-reminder>` tags inside hook output are escaped before they reach the model | 2.1.292 | N/A | harness/prompts.py:146 | NO | Harness notes use [Harness note] brackets, not tags |
| LOG-01-307 | A Stop hook that keeps blocking ends the turn with a warning after 8 consecutive blocks (`CLAUDE_CODE_STOP_HOOK_BLOCK_CAP`); stop hooks never loop on API errors (`StopFailure` fires instead) | 2.1.78; 2.1.143 | SAME | harness/orchestrator.py:42, 350-364 | NO | StopFailure event not offered |
| LOG-01-308 | `"continue": false` from a hook halts the turn (also when the tool fails mid-stream) | 2.1.212; 2.1.296 | MISSING | harness/hooks.py:430-438 | CHECK | |
| LOG-01-309 | PostToolUse blocks feed the reason back to the model and the turn continues (`continueOnBlock`) | 2.1.139 | SAME | harness/orchestrator.py:336-348 | NO | |
| LOG-01-310 | Hook events beyond tool / stop: SessionStart, SessionEnd, UserPromptSubmit (can add context, runs before a skill expands), PreCompact / PostCompact, PermissionRequest / PermissionDenied (retry), Notification, SubagentStart, InstructionsLoaded, ConfigChange, CwdChanged / FileChanged, StopFailure, PreModelSwitch / PostModelSwitch, DirectoryAdded | 1.0.38 -> 2.1.251 (see versions in the bucket) | PARTIAL | harness/hooks.py:356-361 (PreToolUse, PostToolUse, Stop, SubagentStop) | CHECK | UserPromptSubmit and SessionStart are the useful next ones |
| LOG-01-311 | Hook kinds and options: command, http, prompt, agent; exec-form `args`; `if` filter in permission syntax; `once: true`; async with rewake; comma-separated matchers such as "Bash,PowerShell" must fire | 2.0.30; 2.1.0; 2.1.63; 2.1.85; 2.1.139; 2.1.191 | PARTIAL | harness/hooks.py:374-391 (command only; matcher is a regex fullmatch, so "read,write" never matches) | ADOPT | Split the matcher on commas before matching; other kinds not needed |
| LOG-01-312 | Hook input carries `hook_event_name`, `cwd`, `tool_use_id`, absolute `file_path`, a valid `transcript_path`; commands get `CLAUDE_PROJECT_DIR` | 1.0.41; 1.0.54; 1.0.58; 2.0.43; 2.1.89; 2.1.141 | PARTIAL | harness/hooks.py:409-414 (no tool_use_id, no CLAUDE_PROJECT_DIR) | ADOPT | Small |
| LOG-01-313 | A malformed hooks entry or unknown event name does not invalidate the rest of the settings | 2.1.101; 2.1.122 | SAME | harness/hooks.py:383-391 | NO | |
| LOG-01-314 | Hooks with JSON output must not inject empty notes every turn; a tool or hook returning an object / number / boolean must not break the request | 2.1.73; 2.1.286 | SAME | harness/orchestrator.py:327-328; harness/tools/base.py:84 | NO | |
| LOG-01-315 | Stop hook input says whether a Stop hook is already active | 1.0.x (docs) | SAME | harness/orchestrator.py:356 | NO | |
| LOG-01-316 | Prompt and agent hooks written as instructions ("Block commands that ...") must block what they describe; Stop prompt hooks are judged so the agent does not stop early | 2.1.92; 2.1.274; 2.1.294 | N/A | - | NO | No prompt / agent hooks |

### Topic: permissions, auto mode and asking the user (buckets `perm`, `ask`, `claude`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-320 | A denial message names what blocked the action and asks the model to try a safer way and finish the unrelated work before stopping; the list of allowed tools is not repeated to the model | 1.0.124; 2.1.268; 2.1.281 "covers the outcome" -> reverted 2.1.293 | PARTIAL | harness/orchestrator.py:588-592; harness/prompts.py:75-80 | CHECK | Harness says "do not look for another way" (the reverted 2.1.281 wording); add "finish the work that does not need it" |
| LOG-01-321 | When the safety check gives no answer, the action is denied once ("retrying won't help"), retries back off, and the turn stops after ten in a row; a refusal of the check itself does not count toward the block limit | 2.1.225; 2.1.280 | SAME | harness/orchestrator.py:40, 790-806 (3 in a row / 20 per session -> back to the user) | NO | |
| LOG-01-322 | Explicit user boundaries ("don't push", "wait for X before Y") are respected even when the action would otherwise be allowed | 2.1.90 | MISSING | harness/prompts.py:75-80 (safety section has no such line) | ADOPT | One sentence in <safety> |
| LOG-01-323 | Protected directories (`.git`, `.claude`, `.husky`, ...) are never written without a prompt, even in bypass mode | 2.1.78; 2.1.90 | MISSING | harness/tools/fs.py:294-313 (write / edit accept /work/.git/...); harness/workspace.py:27 (checkpoints live in /work/.git) | ADOPT | A write into /work/.git could break rewind; refuse writes there |
| LOG-01-324 | Unattended runs deny anything that would prompt (`--permission-prompts none`) | 2.1.259 | SAME | harness/approvals.py:1-7, 96 (deny_all); config.yaml:32 | NO | |
| LOG-01-325 | git and gh with dangerous flags (`--force`, `--amend`, `--no-verify`) are not auto-approved | 2.1.229 | PARTIAL | harness/approvals.py:19 | ADOPT | Merge with LOG-01-057 |
| LOG-01-326 | The user can attach feedback text when approving or rejecting a prompt or a plan; the model receives it | 2.0.57; 2.1.7 | MISSING | harness/approvals.py:90-111 (yes / no only); harness/orchestrator.py:589 | CHECK | UI change plus one string |
| LOG-01-327 | Parallel tool calls never show duplicate permission prompts; stacked prompts show "2 of 5" | 2.0.22; 2.1.286 | SAME | harness/orchestrator.py:580-592 (one approval at a time, in order) | NO | |
| LOG-01-328 | Plan mode: read-only exploration, more questions, plan approval with feedback; plan mode survives compaction; a fork cannot leave plan mode | 2.0.21; 2.0.51; 2.1.0; 2.1.47; 2.1.285 | N/A | harness/orchestrator.py:234-235, 438-445 (plan_preview, off in the UI) | NO | No plan mode in the harness |
| LOG-01-329 | Messages relayed from other sessions or agents never carry the user's authority (no relayed approvals) | 2.1.166; 2.1.198 | SAME | harness/subagents.py:65; harness/prompts.py:44-45 | NO | |
| LOG-01-330 | AskUserQuestion is kept for decisions the agent truly cannot make; free-text answers are relayed neutrally (not "continue"); multi-select answers as arrays; a recommended option goes first marked "(Recommended)"; the tool is off when nobody can answer | 2.0.62; 2.1.83; 2.1.136; 2.1.154; 2.1.216 | PARTIAL | harness/tools/user.py:8-21, 72-78, 119-122 (all but the "(Recommended)" convention) | ADOPT | One clause in the ask_user description |
| LOG-01-331 | When the user sees only the final message, the agent writes a self-contained summary | 2.1.101 | SAME | harness/prompts.py:82-90 | NO | |
| LOG-01-332 | A long-running `/deep-research`-style workflow starts only when the user asks for it | 2.1.218 | N/A | - | NO | |

### Topic: skills and slash commands (bucket `skills`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-400 | Invoking a skill that is already loaded must not append a second copy of its instructions | 2.1.202 | SAME | harness/tools/skill.py:34-37 | NO | |
| LOG-01-401 | A skill is found by the `name` in its SKILL.md even when its folder name differs; the "Unknown skill" error suggests the listed name | 2.1.290; 2.1.299 | SAME | harness/skills.py:78; harness/tools/skill.py:19-24, 32-33 (enum + list of names) | NO | |
| LOG-01-402 | Frontmatter is parsed forgivingly: descriptions with colons load, a skill without `description` still appears, malformed YAML loads the body with empty metadata, key styles (kebab / snake / camel) accepted | 2.1.69; 2.1.186 | PARTIAL | harness/skills.py:38-56 (flat `key: value` parser; YAML block scalars such as `description: >` are not read) | CHECK | Check that every SKILL.md uses one-line descriptions |
| LOG-01-403 | Skills can refer to their own folder (`${CLAUDE_SKILL_DIR}`) and the session id | 2.1.9; 2.1.69 | SAME | harness/tools/skill.py:53-59 ("Skill folder: /work/.skills/<name>/") | NO | |
| LOG-01-404 | Skills hot-reload when created or changed; `/reload-skills` re-scans; only changed skills are re-announced | 2.1.0; 2.1.152; 2.1.174 | PARTIAL | harness/skills.py:69-90 (reload() exists; registry built at start-up) | NO | Skills change with deploys only |
| LOG-01-405 | Skill frontmatter can restrict tools while the skill is active (`allowed-tools`, `disallowed-tools`) and set `model` / `effort`; interactive tools in `allowed-tools` still ask | 2.0.74; 2.1.69; 2.1.80; 2.1.152; 2.1.259 | MISSING | harness/skills.py:23-35 | NO | Not needed by current skills |
| LOG-01-406 | A skill that needs no extra permissions or hooks loads without approval | 2.1.19 | SAME | harness/tools/skill.py:27 (read_only, no approval) | NO | |
| LOG-01-407 | The skill listing is not re-sent on resume or after rewind; skills a subagent invoked do not show up in the main context | 2.1.45; 2.1.70; 2.1.301 | SAME | harness/context.py:91-98 (in the static system message); harness/subagents.py:62-67 (own tool context) | NO | |
| LOG-01-407a | A skill marked `disable-model-invocation`: the model is told to ask the user to run it instead of replicating its workflow | 2.1.110; 2.1.222 | N/A | - | NO | No such skills |
| LOG-01-409 | A skill marked `disable-model-invocation`: the model is told to ask the user to run it instead of replicating its workflow | 2.1.110; 2.1.222 | N/A | - | NO | No such skills |
| LOG-01-408 | Nested `.claude/skills` folders are discovered when working on files there (never from gitignored folders); name clashes become `<dir>:<name>` | 2.1.6; 2.1.69; 2.1.178; 2.1.309 | N/A | - | NO | One skills folder |

### Topic: memory and instruction files (bucket `memory`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-410 | Auto-memory: the agent records and recalls useful memories itself while it works (managed with /memory) | 2.1.32; 2.1.59; 2.1.74 `autoMemoryDirectory` | DIFFERENT | harness/memory.py:44-77 (session note at the end + nightly LLM merge; no agent memory tool) | CHECK | Design choice (Brain-lite, user claims never promoted); revisit only with the owner |
| LOG-01-411 | Memory text is cleaned before it reaches the model: invisible characters and tags that imitate the harness's own markup are neutralised | 2.1.284 | MISSING | harness/prompts.py:169-172; harness/memory.py:40-42 (raw text); session notes hold task and answer text (memory.py:44-47) | ADOPT | Run gates.scan_injection over the memory block before injection |
| LOG-01-412 | Project instruction files: CLAUDE.md imports (`@path`), `.claude/rules` with `paths:` globs, nested CLAUDE.md loaded when files under it are read or written, AGENTS.md when no CLAUDE.md | 0.2.107; 2.0.64; 2.1.84; 2.1.277; 2.1.288 | N/A | - | NO | One per-user memory file |

### Topic: task list (bucket `todo`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-415 | Task-list tools are offered only to older models (Claude 3.x, Opus 4.0-4.7, Sonnet 4.0-4.6, Haiku 4.5) and dropped for Opus 4.8, Sonnet 5, Fable 5 and newer (env var re-enables) | 0.2.93 added; 2.1.233; 2.1.268 | SAME | harness/tools/todo.py:1-5 (kept for the open model, as for unrecognised models) | NO | |
| LOG-01-416 | Task system with ids and dependencies (TaskCreate / Get / Update / List, delete); malformed inputs repaired; list sorted by id | 2.1.16; 2.1.20; 2.1.119; 2.1.169 | DIFFERENT | harness/tools/todo.py:21-46 (TodoWrite style: whole list each time) | NO | |
| LOG-01-417 | Background-task notices between turns arrive in the same tagged form as mid-turn ones and say plainly that no human input happened (so invented approvals are not acted on); huge failure output in a notice is capped | 2.1.205; 2.1.234; 2.1.252 | SAME | harness/prompts.py:44-45 ([Harness note] blocks are the application, not the user); harness/tools/base.py:125-156 | NO | |
| LOG-01-418 | Inline output limits before saving to a file are configurable (`bashOutputMaxChars`, `taskOutputMaxChars`) | 2.1.261 | SAME | harness/config.py:93 (tool_output_max_tokens) | NO | |

### Topic: system prompt, output style, prompt cache (bucket `prompt`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-420 | The request prefix stays byte-stable inside a session: tool schemas do not change mid-session, a model switch does not re-send tool definitions, output style is fixed at session start, the date is not in the system prompt | 2.1.30; 2.1.42; 2.1.73; 2.1.89; 2.1.267; 2.1.275 | SAME | harness/prompts.py:1-6; harness/orchestrator.py:115-126; harness/api.py:44, 100 (fixed AGENT_TOOLS; Web toggled by note, not by the tool list) | NO | |
| LOG-01-421 | A "Concise" output style leads with results and skips preamble and narration while doing the same work | 2.1.237 | SAME | harness/prompts.py:82-90 | NO | |
| LOG-01-422 | Lean system prompt by default on newer models; a shorter prompt for model names it does not recognise | 2.0.11; 2.1.154; 2.1.312 | N/A | harness/prompts.py:32-96 | NO | Own prompt for Qwen |
| LOG-01-423 | The transcript records each request's system prompt, tools and parameters so a request can be reproduced | 2.1.300 | PARTIAL | harness/orchestrator.py:756-761 (stage, tokens, content; not the full request) | NO | |

### Topic: thinking and effort (bucket `thinking`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-430 | A turn whose reply is only thinking (no visible text, no tool call) is re-prompted once instead of ending silently with no output | 2.1.183; 2.1.251 | MISSING | harness/orchestrator.py:519-534 (no tool calls -> final_text = content, even ""); 736-737 (no result -> empty content) | ADOPT | Proven in Claude Code; one re-prompt "write your answer now" when final_text is empty |
| LOG-01-431 | A stream cut during thinking (content filter, overload, server error, dropped connection) is retried once instead of failing the turn | 2.1.181; 2.1.284; 2.1.290 | PARTIAL | harness/orchestrator.py:710-718 (stream error re-raised unless it is a context overflow); harness/config.py:31 (retries only on connection / HTTP status) | CHECK | |
| LOG-01-432 | Earlier thinking is preserved across turns, resumes and Stop-hook blocks (history is never re-sent in a changed form) | 2.1.259; 2.1.282; 2.1.288 | DIFFERENT | harness/context.py:141-143, 199-214 (reasoning kept only on the latest assistant turn) | NO | Qwen3.8 preserve_thinking trade-off for tokens |
| LOG-01-433 | Subagents can be given their own effort level (Agent tool `effort`; skill / agent `effort:` frontmatter) | 2.1.80; 2.1.292 | SAME | harness/subagents.py:94-95, 142 | NO | |
| LOG-01-434 | Default effort is high on current Claude models (`ultrathink` raises it for one turn, not when quoted or inside a path; negations like "don't think" never trigger it) | 0.2.44; 1.0.123; 2.1.68; 2.1.117; 2.1.154; 2.1.311 | DIFFERENT | harness/config.py:33-34, 120-125 | OWNER | Owner budgets 6K/12K/24K; medium default (xhigh over-thinks on Qwen) |
| LOG-01-435 | A max / xhigh effort with thinking off is sent as high instead of failing | 2.1.243; 2.1.251; 2.1.282 | N/A | harness/orchestrator.py:748-751 | NO | vLLM has no such constraint |
| LOG-01-436 | WebFetch page extraction runs at the caller's effort on the caller's model | 2.1.299 | DIFFERENT | harness/tools/web.py:10 (separate call, thinking off) | NO | Speed |

### Topic: retries, streaming and output limits (bucket `model`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-440 | Retries: one retry budget per model call (at most 14 requests by default); exponential backoff is a floor even when `Retry-After` is small; requests the API marks non-retryable and TLS errors fail at once; dropped connections retry on a fresh connection | 2.1.85; 2.1.97; 2.1.186; 2.1.198; 2.1.199; 2.1.284; 2.1.286; 2.1.311 | PARTIAL | harness/config.py:31; harness/llm.py:192-218 (2 retries, 1 s / 2 s) | NO | Fine for a local server |
| LOG-01-441 | A stream that sends no events for 5 minutes is aborted and retried (idle watchdog on by default) | 2.1.98; 2.1.196; 2.1.299 | PARTIAL | harness/llm.py:192 (socket timeout 600 s, then error) | CHECK | |
| LOG-01-442 | When a stream fails after partial output, the partial reply is kept (marked incomplete) instead of discarded | 2.1.94; 2.1.199; 2.1.219 | MISSING | harness/orchestrator.py:710-711, 241-248 (error ends the run; streamed text is not added to context) | CHECK | |
| LOG-01-443 | Tool-call arguments that arrive as JSON-encoded strings for array / object / boolean fields are parsed to the schema's type | 2.1.72; 2.1.92 | MISSING | harness/tools/base.py:70-88 (arguments passed as given; e.g. todo_write gets a string) | ADOPT | Coerce by the tool's JSON schema before the call; common with open models |
| LOG-01-444 | Every tool_use gets exactly one tool_result, also when sibling calls fail during streaming | 2.1.7 | SAME | harness/orchestrator.py:535-560 | NO | |
| LOG-01-445 | Fallback models (`--fallback-model`, `fallbackModel` up to 3) take over on overload or a missing model | 2.1.152; 2.1.166 | N/A | - | NO | One local model |

### Topic: tool calls and tool results (buckets `mcp`, `maybe`)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-500 | An unparseable tool call is retried up to twice before the turn ends with an error; a turn that alternates unparseable calls and output-limit cuts must still stop at the turn cap | 2.1.281; 2.1.307 | PARTIAL | harness/llm.py:100-118, 235 (lenient JSON parse); harness/tools/base.py:85-86 (bad arguments -> error result); harness/hooks.py:236-251 (stuck detector) | CHECK | The model sees the error and retries itself; no harness-side re-ask |
| LOG-01-501 | A session that stopped during a tool call resumes with that call kept and marked interrupted ("outcome unknown"), never shown as completed with no output or as rejected by the user; no unpaired tool_use / orphan tool_result is left | 2.1.0; 2.1.9; 2.1.69; 2.1.218; 2.1.246; 2.1.265; 2.1.281; 2.1.301 | MISSING | see LOG-01-140 | ADOPT | Version history for LOG-01-140 |
| LOG-01-502 | A tool that returns an oversized image must not leave its sibling calls unanswered or the turn without a final message | 2.1.281 | SAME | harness/orchestrator.py:547-644 (each call answered in order); harness/tools/docs.py:32 (8000 px cap) | NO | |
| LOG-01-503 | Tool descriptions loaded up front are capped (MCP: 2,048 -> 4,096 characters; 16,384 when loaded through tool search); an input schema the API rejects is sent without parameters instead of failing every turn | 2.1.295; 2.1.296; 2.1.300 | N/A | - | NO | Fixed own tool set |
| LOG-01-504 | Tool search: deferred tools are discovered on demand; tools already loaded are not searched again; tools that connect mid-turn are announced | 2.1.7; 2.1.224; 2.1.300 | N/A | - | NO | ~15 tools, all loaded |
| LOG-01-505 | Escaped control characters in tool arguments stay literal (no early turn end) | 2.1.277 | SAME | harness/tools/base.py:87-88 | NO | |

### Topic: subagents, older entries (bucket `agent`, lines 399-590)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-510 | A subagent continues after a permission denial and tries another approach | 2.1.0 | SAME | harness/orchestrator.py:588-592; harness/prompts.py:75-80 | NO | |
| LOG-01-511 | A killed or failed subagent's partial results reach the parent (also API errors such as a usage limit are reported as errors, not success) | 2.1.76; 2.1.98; 2.1.199 | PARTIAL | see LOG-01-047 | ADOPT | Version history for LOG-01-047 |
| LOG-01-512 | The parent gets the subagent's final answer, kept short (not its raw transcript) | 2.1.7; 2.1.47; 2.1.69 | SAME | harness/subagents.py:83-86 (final text, first 1,500 chars) | NO | |
| LOG-01-513 | Read-only exploring agents must not create files (Explore wrote unwanted .md files) | 2.0.17; 2.0.30 | SAME | harness/subagents.py:27-34 (checker has read / grep / glob / view_pages only) | NO | |
| LOG-01-514 | Agent definitions: `tools` / `disallowedTools`, `model`, `permissionMode`, `skills` to preload, `memory` scope, `hooks`, `background: true`, `isolation: worktree`, `initialPrompt`; the Agent tool takes per-call `model` | 1.0.64; 2.0.30; 2.0.43; 2.1.0; 2.1.33; 2.1.49; 2.1.72; 2.1.83 | PARTIAL | harness/subagents.py:21-38 (fixed kinds with tool lists; effort per call) | NO | Fixed kinds by design |
| LOG-01-515 | Stop / SubagentStop hook input carries `last_assistant_message`, `agent_id`, `agent_transcript_path`, `background_tasks` | 2.0.42; 2.1.47; 2.1.145 | PARTIAL | harness/orchestrator.py:356 (last_assistant_message, stop_hook_active) | NO | |
| LOG-01-516 | Skills can run in a forked sub-agent (`context: fork`, `agent:` field), now in the background by default | 2.1.0; 2.1.145; 2.1.218 | MISSING | harness/tools/skill.py:27-50 | NO | Skills load into the main context by design |

### Topic: sweep of unclassified changelog lines (buckets `none`, `ex`, targeted grep)
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-01-600 | Uploaded and pasted images come with their saved file path, so the agent can copy them into files it makes | 2.1.83; 2.1.239 | SAME | harness/workspace.py:105-141 (files_note lists /work paths); config.ui.yaml:76 | NO | |
| LOG-01-601 | The agent is told to use the account email only to identify the user and never to send it to unrelated services | 2.1.234 | N/A | - | NO | No account email in the harness prompt |
| LOG-01-602 | An EndConversation tool lets the agent end sessions with highly abusive users or jailbreak attempts | 2.1.214 | MISSING | - | NO | Local single-user assistant |
| LOG-01-603 | Child processes do not inherit forced-colour settings, so tool output the model reads has no colour escape codes | 2.1.295 | PARTIAL | harness/sandbox.py:116-118 (`--clearenv`; programs may still emit ANSI codes) | NO | |
| LOG-01-604 | When a configured service fails to connect, the agent is told so instead of concluding its tools do not exist | 2.1.247 | PARTIAL | harness/tools/base.py:35, 59-61 (an unavailable tool is silently left out, e.g. check_page) | NO | |
| LOG-01-605 | If a file the agent sends fails, it reports the failure instead of quietly shrinking or changing the file | 2.1.287; 2.1.295 | SAME | harness/prompts.py:87 ("Say plainly what is not done") | NO | |

## What's new (weekly digests)
URL: https://code.claude.com/docs/en/whats-new/index.md and .../whats-new/2026-w13.md ... 2026-w37.md (24 weekly pages; no w31 in llms.txt) | fetched: 2026-10-29 | raw: inv/raw/LOG/whatsnew-index.txt (249 lines) and whatsnew-2026-wNN.txt (31-118 lines each, 1,553 lines in all) | method: curl-md, read by script extraction (LOSSY: page titles, feature headings and the full "Other wins" text were read; the feature body paragraphs and code samples were not read line by line)
### Section ledger
| Section heading | rules |
|---|---|
| index: one "Week NN" summary per week (w13-w37) | 0 (each repeats its weekly page) |
| w13: Computer use; PR auto-fix; Transcript search; preview; Conditional hooks; Other wins | 1 (conditional hooks `if` -> LOG-01-311) |
| w14: /powerup; Flicker-free rendering; MCP result-size override; Plugin executables on PATH; Other wins | 2 (PermissionDenied retry, `defer` -> LOG-01-310; Edit after cat / sed -n -> LOG-01-204) |
| w15: Monitor tool; /autofix-pr; /team-onboarding; Other wins | 1 (Monitor -> LOG-01-121) |
| w16: /usage breakdown; Native binaries; Other wins | 1 (deny rules through wrappers, find -exec -> LOG-01-110) |
| w17: Session recap; Custom themes; Other wins | 2 (Opus 4.7 1M window -> LOG-01-018; `mcp_tool` hooks -> LOG-02-001) |
| w18: Sign in without a browser callback; claude project purge; Resume by PR URL; Other wins | 1 (PostToolUse `updatedToolOutput` -> LOG-02-002) |
| w19: History search across projects; Other wins | 2 (`hard_deny` -> N/A; effort in hooks -> N/A) |
| w20: /goal; Other wins | 4 (exec-form args, continueOnBlock -> LOG-01-311/309; Summarize up to here -> LOG-01-021; subagent_type matching -> LOG-02-003) |
| w21: Auto mode on the Pro plan; Other wins | 0 (plan / UI) |
| w22: Other wins | 2 (reload-skills, disallowed-tools -> LOG-01-404/405) |
| w23: Auto mode on Bedrock / Vertex / Foundry; Safer automatic edits; /plugin list; Version requirements; Other wins | 1 (Stop additionalContext -> LOG-01-056) |
| w24: Move a session with /cd; Subagents can spawn subagents; Safe mode; Other wins | 1 (nesting -> LOG-01-043) |
| w25: Match by input parameter; Set any setting from the prompt; Other wins | 2 (destructive git -> LOG-01-057; nested skills -> LOG-01-408) |
| w26: Authenticate MCP servers from the CLI; Shell mode responds to command output; Other wins | 2 (background subagent prompts -> LOG-02-004; sandbox.credentials -> LOG-01-112) |
| w27: Claude in Chrome GA; Subagents run in the background by default; Claude Desktop on Linux; /radio; Other wins | 3 (background subagents -> LOG-01-045; Explore inherits model -> N/A; stream idle watchdog -> LOG-01-441) |
| w28: In-app browser on Desktop; /doctor; Other wins | 1 (transcript tampering, rm -rf on unresolved variable -> LOG-02-005) |
| w29: Screen reader mode; Other wins | 2 (MCP auto-background -> LOG-01-122; elapsed counter -> LOG-01-123) |
| w30: iOS Simulator in Desktop; Other wins | 2 (fork skills in background, 20 concurrent subagents -> LOG-01-044, LOG-01-516) |
| w32: Cross-session messaging; Self-hosted environments; Auto mode becomes the default; Other wins | 1 (200-spawn cap removed -> LOG-01-044) |
| w33: Auto-continue after a usage limit on Desktop; Fork mode on by default; GitLab MRs and marketplaces; Other wins | 2 (fork default -> LOG-01-048; todo tools off on new models -> LOG-01-415) |
| w34: Concise output style; Other wins | 1 (Concise -> LOG-01-421) |
| w35: Resume terminal sessions in Desktop; Claude-drafted feedback; Restricted mode; Other wins | 1 (restricted mode -> LOG-01-117) |
| w36: Computer use in the background on Desktop; Live diff panel; /skill-doctor; Other wins | 1 (PreModelSwitch / PostModelSwitch -> LOG-01-310) |
| w37: claude plugin eval; Pop Desktop panes out; Other wins | 1 (`maxEffortLevel` -> N/A, owner budgets) |

### Topic: rules found only in the weekly pages
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-02-001 | Hooks can call an already-connected MCP tool directly (`type: "mcp_tool"`) instead of spawning a process | w17 | N/A | harness/hooks.py:356-361 | NO | No MCP |
| LOG-02-002 | PostToolUse hooks can replace any tool's output (`hookSpecificOutput.updatedToolOutput`) | w18 | MISSING | harness/orchestrator.py:336-348 | NO | No hook users today |
| LOG-02-003 | The Agent tool's `subagent_type` matches case- and separator-insensitively ("Code Reviewer" -> code-reviewer) | w20 | PARTIAL | harness/subagents.py:36-37, 62-64 (unknown kind silently falls back to the general prompt and tools) | ADOPT | Normalise `kind` (lower-case, strip separators) and error on a truly unknown kind |
| LOG-02-004 | Background subagents raise their permission prompts in the main session (naming the agent) instead of auto-denying | w26; 2.1.285 | SAME | harness/subagents.py:65 (same ApprovalGate, UI prompt) | NO | |
| LOG-02-005 | Auto mode blocks tampering with session transcript files | w28 | SAME | harness/config.py:130-133 (trajectories under data/, outside the /work sandbox) | NO | |

## Claude platform release notes
URL: https://platform.claude.com/docs/en/release-notes/overview.md | fetched: 2026-10-29 | raw: inv/raw/LOG/platform-release-notes.txt (848 lines, 158 date headings, 346 bullets) | method: curl-md, LOSSY: 123 bullets matching agent keywords (tools, context, compaction, thinking, effort, caching, files, PDFs, images, citations, structured outputs, stop reasons, skills) were read in full; the other 223 bullets were screened only by keyword (pricing, model launches, deprecations, console, SDK versions, regions, rate limits) and not read line by line
### Section ledger
| Section heading | rules |
|---|---|
| 2026-10-07 (web_fetch only fetches URLs already in the session; url_not_allowed) | 2 |
| 2026-10-05 / 10-06 / 10-15 (Models API capability fields) | 0 (API surface) |
| 2026-09-28, 09-01 (forced tool_choice 400 on new models; thinking blocks bound to the producing model) | 1 |
| 2026-09-23, 09-18, 09-09, 05-13 (cache diagnostics) | 0 (Claude API caching tool) |
| 2026-09-22 (inline tool definitions in mid-conversation system messages) | 1 |
| 2026-09-14 (compaction on demand) | 1 |
| 2026-09-03, 09-01 (per-message effort; turn-scoped system messages `clear_at`) | 2 |
| 2026-08-19 / 08-20 (computer and browser toolsets GA; Files API and Skills GA; web tool domain lists) | 2 |
| 2026-08-07 (advisor in Managed Agents; skills from a mounted repo) | 1 |
| 2026-07-24 (effort ladder; mid-conversation tool changes; fallbacks) | 2 |
| 2026-06-11, 06-18 (code execution 90-second cell limit in the description; `response_inclusion`; REPL state) | 2 |
| 2026-06-09, 06-02, 05-28 (refusal stop_reason; adaptive thinking; thinking display omitted; mid-conversation system messages; Opus 4.8 effort default high; 2576 px images) | 3 |
| 2026-05-27 (thinking_tokens in usage) | 1 |
| 2026-04-16 (task budgets; xhigh; high-res images) | 2 |
| 2026-03-13 (600 images / PDF pages per request with 1M) | 1 |
| 2026-02-17, 02-05 (dynamic filtering; compaction API; effort replaces budget_tokens) | 2 |
| 2025-11-24, 11-14 (programmatic tool calling; tool search; client-side compaction; structured outputs / strict tools) | 2 |
| 2025-10-28, 09-29 (context editing: clear tool uses, clear thinking; memory tool) | 2 |
| 2025-10-16 (Agent Skills) | 1 |
| 2025-09-10, 09-02 (web fetch tool incl. PDFs; code execution v2 with Bash) | 1 |
| 2025-07-28 (text editor `max_characters`) | 1 |
| 2025-07-03, 2025-01-23 (search result blocks; citations) | 1 |
| 2024-10-08, 2024-10-03 (consecutive turns merged; disable_parallel_tool_use) | 2 |
| All other 125 date headings | 0 (pricing, model launches, deprecations, regions, console, SDK versions, batch, rate limits) |

### Topic: platform behaviour rules
| ID | Rule (paraphrased) | Version history | Harness status | Evidence (file:line) | Verdict | Note |
|---|---|---|---|---|---|---|
| LOG-03-001 | web_fetch only fetches URLs that already appeared in the session (a user message, a search result, a page fetched earlier), to reduce data exfiltration; a blocked host returns a `url_not_allowed` error result | 2025-09-10 web fetch; 2026-08-19 domain lists; 2026-10-07 | PARTIAL | harness/tools/web.py:57-101, 397-437 (private hosts refused; any public URL the model writes is fetched) | CHECK | Strong guard against leaking document data in a query string; check how often the agent fetches URLs it composed itself |
| LOG-03-002 | Turn-scoped system messages render for the current turn only (`clear_at: "next_user_message"`), so per-turn reminders do not pile up in the history | 2026-09-01 | SAME | harness/context.py:100-104 (step notes are added at build time and never stored) | NO | |
| LOG-03-003 | Instructions, tools and effort can change mid-conversation through system messages while the prompt cache is kept | 2026-05-28; 2026-07-24; 2026-09-01; 2026-09-22 | SAME | harness/llm.py:50-65 (later system notes sent as tagged user turns); harness/orchestrator.py:666-677 (effort per request) | NO | |
| LOG-03-004 | Compaction is available server-side (compaction API, compaction on demand returning a signed block) and client-side in the SDK tool runner | 2025-11-24; 2026-02-05; 2026-09-14 | SAME | harness/context.py:347-405 | NO | Own compaction |
| LOG-03-005 | Context editing clears older tool results / calls near the limit (`clear_tool_uses`) and old thinking blocks (`clear_thinking`) | 2025-09-29; 2025-10-28 | SAME | harness/context.py:199-244; config.ui.yaml:68 | NO | |
| LOG-03-006 | Task budgets: the model sees a running countdown of an advisory token budget for the whole agent loop and uses it to prioritise and finish gracefully | 2026-04-16; 2026-05-28 | SAME | harness/config.py:67-72; harness/prompts.py:127-133 | NO | Owner 600K per message |
| LOG-03-007 | The code-execution tool description states the per-cell time limit (90 s) so the model can budget long cells | 2026-06-11 | SAME | harness/tools/shell.py:42-44 (120 s default, 600 s max, background at timeout) | NO | |
| LOG-03-008 | Web search / fetch results can be filtered by code before they reach the context, and consumed result blocks dropped (`response_inclusion`) | 2026-02-17; 2026-06-11 | SAME | harness/tools/web.py:10, 420-428 (a separate extraction call returns only what the prompt asks) | NO | |
| LOG-03-009 | Effort is the main thinking control on new models (low / medium / high / xhigh / max; replaces `budget_tokens`); adaptive thinking reasons only when a turn needs it; Opus 4.8 defaults to high | 2025-11-24; 2026-02-05; 2026-04-16; 2026-05-28; 2026-07-24 | DIFFERENT | harness/config.py:33-36, 120-125 | OWNER | Owner thinking budgets 6K/12K/24K |
| LOG-03-010 | Forced tool use (`tool_choice` any / tool) is refused on the newest models; use strict tool use or structured outputs for schema-conformant tool inputs | 2025-11-14; 2026-09-01; 2026-09-28 | PARTIAL | harness/llm.py:100-118 (lenient parse, no schema enforcement) | CHECK | vLLM can constrain tool arguments to the schema; see LOG-01-443 |
| LOG-03-011 | Limits for media: up to 600 images or PDF pages per request with the 1M window (was 100); images up to 2576 px on the long edge | 2026-03-13; 2026-04-16; 2026-05-28 | SAME | harness/config.py:178-180 (2000 px, 20 pages per call, last 40 images kept) | NO | Within the limits |
| LOG-03-012 | Thinking tokens are reported separately in usage | 2026-05-27 | SAME | harness/orchestrator.py:752-761 | NO | |
| LOG-03-013 | Agent Skills are folders of instructions, scripts and resources that load on demand (they need code execution) | 2025-10-16; 2026-08-19 GA | SAME | harness/skills.py:1-9; harness/tools/skill.py:1-5 | NO | |
| LOG-03-014 | The text editor tool takes `max_characters` to control truncation when viewing a large file | 2025-07-28 | SAME | harness/tools/fs.py:175-191 (token cap, offset / limit) | NO | |
| LOG-03-015 | Tools can return search-result blocks with sources so the model cites them like web search | 2025-07-03; 2025-01-23 citations | SAME | harness/prompts.py:62-67 (cite [file p.N]) | NO | |
| LOG-03-016 | Consecutive same-role turns are merged instead of rejected; parallel tool use can be limited to one call | 2024-10-03; 2024-10-08 | SAME | harness/llm.py:72-85; harness/config.py:73 | NO | |
| LOG-03-017 | Memory tool: the model stores and consults information across conversations in a file store it manages | 2025-09-29; 2026-02-17 GA | DIFFERENT | harness/memory.py:1-9 | CHECK | Same decision as LOG-01-410 |
| LOG-03-018 | Refusals come back as `stop_reason: "refusal"` with `stop_details.category`; fallback models by refusal category | 2026-05-28; 2026-06-09; 2026-07-24 | N/A | - | NO | Local model |
| LOG-03-019 | Advisor tool: a faster executor consults a stronger advisor model mid-task (`max_tokens` cap per call) | 2026-04-09; 2026-06-02; 2026-08-07 | N/A | - | NO | One model |

## Top gaps (ADOPT with MISSING / PARTIAL first, then the main CHECK items), most important first
1. LOG-01-430: a reply that is only thinking (empty final text, or no result) ends the run with an empty answer; re-prompt once (orchestrator.py:519-534, 736-737).
2. LOG-01-140 / LOG-01-501 / LOG-01-242: a run stopped mid-tool leaves tool calls without results in the saved state; add "interrupted" results on cancel and repair orphans on load.
3. LOG-01-443: tool arguments sent as JSON strings for arrays / objects / booleans are passed through unparsed (todo_write gets a string); coerce by schema in ToolRegistry.call.
4. LOG-01-206: `file_path` / `file_text` style aliases fail with "bad arguments"; add an alias map.
5. LOG-01-238: the agent is never told today's date; add it as a per-message note (Claude moved it out of the system prompt for caching, 2.1.42).
6. LOG-01-003: an empty summariser reply still replaces the history with "(summary unavailable)"; ask once more first.
7. LOG-01-323: nothing stops a write into /work/.git, where the rewind checkpoints live; refuse protected paths.
8. LOG-01-047 / LOG-01-511: a subagent that errors returns only "[error] run_subagent failed"; return its partial work and a resume handle.
9. LOG-01-040: subagent results are pasted raw into the parent's context; frame them as the subagent's report (data, not instructions).
10. LOG-01-305: hook stdout / stderr goes into context uncapped; pass it through cap_output.
11. LOG-01-207: rewind keeps files_read / read_stamps from the removed turns.
12. LOG-01-057 / LOG-01-325: add `git checkout -- .`, `git clean -fd`, `git stash drop`, `commit --amend`, `--force`, `--no-verify`, `terraform/pulumi/cdk destroy` to the approval patterns.
13. LOG-01-322: no rule to respect the user's stated boundaries ("don't push", "wait for X").
14. LOG-01-411: memory text (which holds task and answer text from session notes) is injected without the injection scan.
15. LOG-01-201: binary files outside the extension list are read as text with replacement characters; sniff for NUL bytes.
16. LOG-01-024: web_fetch of a PDF / binary returns an error instead of saving the file for the docs tools.
17. LOG-01-102, LOG-01-124, LOG-01-131, LOG-01-025, LOG-01-056, LOG-01-213, LOG-01-311, LOG-01-312, LOG-01-330, LOG-02-003: small description / parser fixes (Bash output not shown to the user; benign exit in poll; grep -l / -c; skill description cap; Stop additionalContext; memory truncation note; comma matchers; tool_use_id in hook input; "(Recommended)" option; subagent kind normalising).
18. CHECK items worth a test first: LOG-01-004 (kept tail counted in messages, not tokens), LOG-01-005 (a huge first user message is never compacted), LOG-01-055 (subagent tokens are not counted in the parent's 600K budget), LOG-01-204 (cat / sed -n views count as a read), LOG-01-200 (`allow_large`), LOG-03-001 (web_fetch only of URLs already seen in the session), LOG-01-045 / LOG-01-048 (background and fork subagents), LOG-01-441 / LOG-01-442 (stream idle watchdog, keep partial output), LOG-01-014 (cache-friendly compaction).

## Linked sources not assigned
- https://www.anthropic.com/research/end-subset-conversations (changelog 2.1.214, EndConversation tool)
- https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md (source of the changelog page; same content)
- https://code.claude.com/docs/en/ultraplan, https://code.claude.com/docs/en/plugins/dependencies, https://code.claude.com/docs/en/plugins/manifest-reference, https://code.claude.com/docs/en/plugins/marketplace-reference, https://code.claude.com/docs/en/desktop-ios-simulator, https://code.claude.com/docs/en/claude-security (linked from the weekly pages; product / UI, not read)
- https://platform.claude.com/docs/en/agents-and-tools/tool-use/browser-use-tool, .../browser-use-sdk, .../advisor-tool, https://platform.claude.com/docs/en/build-with-claude/compaction-on-demand, .../compaction-threshold (linked from the release notes; likely inside the TOOLS and BUILD clusters, listed in case they are not)
- Everything else the pages link to (sub-agents, hooks, settings-reference, permissions, sandboxing, skills, tools-reference, context-editing, effort, task budgets, mid-conversation system messages, prompt caching, web-fetch-tool, memory-tool, strict-tool-use) is assigned to CC1, CC2, TOOLS or BUILD.

## Doubts
- Coverage is not line by line. About 3,000 of 8,323 changelog bullets were read in full (the `compact` bucket, the newer agent half, and the filtered topic buckets); 3,954 bullets (`inv/buckets/ex.txt`, `inv/buckets/none.txt`) were only swept by pattern, and about 2,100 topic-bucket bullets were dropped by the UI / IDE / cloud / crash filter (`inv/tight/` vs `inv/buckets/`). The weekly pages were read by script extraction (titles, headings, full "Other wins" text), not their feature bodies. The platform notes were read for 123 of 346 bullets. The buckets are saved, so a second pass can read the rest; most of what was skipped is UI, IDE, cloud and crash fixes, but behaviour lines can hide there.
- Helper agents could not be launched (concurrent subagent limit 20 reached by the parallel clusters); no helper output is included.
- Not verified in code: LOG-01-202 (image byte sniffing and the 128 MB cap in tools/docs.py), LOG-01-241 (rewind behaviour with missing backups / symlinks), LOG-01-105 (that RLIMIT_FSIZE also applies to background jobs started through Sandbox.popen; sandbox.py:248 suggests yes), LOG-01-141 (UI queue when a run ends by budget).
- A few rows merge behaviour from several entries whose wording differs; the version history column lists each entry so the original lines can be checked in inv/raw/LOG/changelog.txt.
- Version dates in the ledger are as printed on the page (October 27, 2026 for 2.1.312). Some early versions have no date ("-").
