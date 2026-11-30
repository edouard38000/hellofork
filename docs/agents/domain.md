# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- **`GLOSSARY.md`** at the repo root: the words for the app being cloned this episode (its screens, its objects).
- **`docs/DECISIONS.md`**: this repo keeps every ADR in one file. Read the entries that touch the area you're about to
  work in. New ADRs are appended there as `## ADR-NNN <title>` with Status, Decision, Why and Trade-off lines; there is
  no `docs/adr/` folder.

If any of these are still empty, **proceed silently**. Don't flag their absence; don't suggest filling them upfront.
The `/domain-modeling` skill (reached via `/grill-with-docs`) fills them as terms and decisions get resolved.

## File structure

Single-context repo:

```
/
├── GLOSSARY.md
├── docs/DECISIONS.md
└── src/
    ├── contract.ts      ← shared contract, frozen by ticket 1
    ├── screens/
    ├── components/
    └── data/
```

## Use the glossary's vocabulary

When your output names a domain concept (in an issue title, a component name, a test name), use the term as defined
in `GLOSSARY.md`. Don't drift to synonyms the glossary explicitly avoids. The same words appear as type names in
`src/contract.ts`.

If the concept you need isn't in the glossary yet, either you're inventing language the episode doesn't use
(reconsider) or there's a real gap (tell the orchestrator).

## Flag ADR conflicts

If your output contradicts an existing ADR, surface it explicitly rather than silently overriding:

> _Contradicts ADR-002 (swipe deck is the only screen), but worth reopening because…_
