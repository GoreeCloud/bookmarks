# Bookmarks — Roadmap

| Document control | Value |
| --- | --- |
| Status | Planning; no software released |
| Internal document revision | rev.2 |
| Last edited | 2026-12-09T01:41:26-06:00 |
| External document version | 0.1 |
| Repository path | docs/ROADMAP.md |

I execute in dependency-aware stages. Security, privacy and MIPS boundaries begin at foundation; no calendar commitment or completion is implied.
| Stage | Deliverable and exit criterion | Reference |
|---|---|---|
| 1 Foundation | Original architecture, threat model, licensing, upstream pinned audits, database/API contracts and CI | GC-BOOKMARKS-001 |
| 2 Service and web | Durable bookmark CRUD, collections, tags, filters, responsive React PWA, self-hosted deployment, auth, import/export | 002, 003, 006 |
| 3 Preservation and reader | Isolated capture workers, archive verification, notes, highlights, local search, offline reader and recovery | 004, 005 |
| 4 Browser | Firefox and Chromium capture, permission review, offline queue and Session Vault | 007 |
| 5 Mobile | Kotlin/Compose Android APK, tablets/foldables, then iOS/iPadOS qualification | 008 |
| 6 Desktop | Qt Quick Linux first, then Windows, macOS; real native runtime acceptance | 009 |
| 7 Intelligence | Atlas, TimeCapsule, SmartFlow, Visual Spaces, LinkPulse, optional AI | 010 |
| 8 Ecosystem | All six MIPS contracts and verified behavior, CLI/API/MCP, Notify and interoperability | 011 |
| 9 Release | Performance, security, accessibility, professional visual audit, recovery, packaging and evidence-based release gates | 012 |
TV/watch clients last only when justified. Each feature remains planned until implementation, testing, packaging and release evidence are recorded separately.

Foundation slice: synthetic local domain implemented and locally tested on development branch; storage, upstream dependency qualification, and hosted checks remain open. See [CORE.md](CORE.md).
