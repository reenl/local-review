# Local Review

A local, offline code review tool. `review` opens a browser UI over the diff between a **Base**
and a **Head**, a human leaves comments line by line, and the finished review is written to
stdout for an agent to act on — without pushing a branch or opening a pull request first.

Use the vocabulary in `GLOSSARY.md`. **Review**, **Review session**, **Base**, **Head**,
**Outcome**, **Judgment**, **Approve**, **Fix review comments**, **Review comment**,
**Line comment**, **File comment**, **Generic comment**, **Anchor**, **Side**, **Diff version**
and **Outdated** are the names of things in this codebase, not descriptions of them. Bare
**Comment** is avoided: it reads as a source comment, which ADR-0010 bans.

## Code standards

`docs/standards.md` is the authority, and the linters are the enforcement: no source comments of any
kind (ADR-0010), Rust for the application and Vue/TypeScript for the client, no domain logic in any
other language, `mise run check` green before merge. Read it before writing code. Where this summary
and a failing check disagree, the check is right.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `reenl/local-review`, driven with the `gh` CLI. See
`docs/agents/issue-tracker.md`.

### Triage labels

The five canonical role labels are used as-is: `needs-triage`, `needs-info`, `ready-for-agent`,
`ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` at the repo root, ADRs in `docs/adr/`. See `docs/agents/domain.md`.
