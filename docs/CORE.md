# Bookmarks — Local domain foundation

| Document control | Value |
| --- | --- |
| Status | Synthetic development evidence; not release qualification |
| Internal document revision | rev.1 |
| Last edited | 2026-12-09T01:41:26-06:00 |
| External document version | 0.1 |
| Repository path | docs/CORE.md |

I implement a single-owner in-process Rust reference domain. It stores the original web URL and a conservative candidate key: scheme/host/default port normalized using rust-url; path/query/fragment spelling preserved, no tracking removal or arbitrary query sorting. Reject credentials, ambiguous scheme syntax, whitespace/control/backslash and oversized inputs. This is not fetch authorization. Private IPs may be stored but must never be fetched without separate network policy.

The local library returns Created or Existing without replacing saved state; rename checks revision and treats unchanged values as a no-op. A capture request adds independent format records (HTML/PDF/image/WARC). Per-format reported outcomes distinguish queued, running, failed and reported complete. Aggregate partial is explicit; no artifact bytes, integrity manifest or verified-preserved state exists. At most three attempts per format; old, repeated or foreign-library attempt completions are rejected. No worker, clock, actual retries, durability or network is present.

Local limits: URL 8192 bytes, title 512 bytes, 100,000 records, up to four capture formats. IDs are process-local handles and may coincide in separate libraries; they are not identity/authz or distributed IDs. Attempt scope is in-process Arc identity, not a security credential. No real user data, API, auth, storage, sync, UI or release. All operations require trusted synthetic callers. Next: qualified storage/transaction and ACL boundaries; no production use.

## Upstream inspection
- Linkwarden a244b74bc31e9fdba3ec5c9c760d7fb05d732292, apps/worker/lib/preservationScheme/handleScreenshotAndPdf.ts: screenshot/PDF branches, buffer sizes and bounded scroll timeout observed. Independent outcomes and bounded resource handling inform our design; no code copied.
- Karakeep 7e5d87b0fb374492f11983385f5d2826f45cbf48, apps/workers/workers/crawlerWorker.ts: typed job schema, retries, failure reporting and downstream jobs observed. No code copied. These are narrow source inspections, not comprehensive audits.
- Open Sync README observed: experimental synthetic gateway/SQLite reference; no production identity, encryption or SDK. Keep sync outside this slice.
- rust-url 2.5.9 from crates.io, MIT OR Apache-2.0; selected for standard URL parsing rather than hand-rolled host parser. 2.5.8 offline resolution failed on yanked serde; refreshed registry, locked 2.5.9 and serde 1.0.230. Lock checksums recorded. Dependency metadata inventory is not an advisory or full source audit.

## Evidence
Rust 1.99.1 local: 14 distinct synthetic regression tests passed, fmt and Clippy all-targets warnings denied passed. Workflow core.yml uses pinned checkout and exact toolchain; hosted result separately verified when available. No performance or security certification.
