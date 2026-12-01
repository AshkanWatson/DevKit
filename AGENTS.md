# AGENTS.md

Instructions for AI coding agents working in this repository live in
[AI_AGENT_PROMPT.md](.note/root/AI_AGENT_PROMPT.md) — read it first, then
[README.md](README.md), [HANDOFF.md](docs/HANDOFF.md) (architecture contract),
[DESIGN.md](docs/DESIGN.md) (UI/UX spec), and [PLAN.md](docs/PLAN.md) (phase sequencing).

Summary of the absolute rules (full detail in the linked documents):

- Flutter = presentation; Rust = installation authority; Django = catalog metadata; SQLite = local state.
- Never execute arbitrary shell commands from catalog data; never download/run artifacts in tests.
- No architecture change without an ADR; no phase skipping; contracts update in the same commit as code.
- Run formatters, analyzers, and tests before claiming any task complete, and report exact commands and results.
