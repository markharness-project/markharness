# Issue tracker: Local Markdown

Issues and specs for this repo live as markdown files in `.scratch/`.

## Conventions

- One feature per directory: `.scratch/<feature-slug>/`
- The spec is `.scratch/<feature-slug>/spec.md`
- Implementation issues are one file per ticket at `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, numbered from `01`, never a single combined tickets file
- Triage state is recorded as a `Status:` line near the top of each issue file (`ready-for-agent` for a ticket ready to implement; `claimed` and `resolved` while and after it is worked)
- Comments and conversation history append to the bottom of the file under a `## Comments` heading

## When a skill says "publish to the issue tracker"

Create a new file under `.scratch/<feature-slug>/` (creating the directory if needed).

## When a skill says "fetch the relevant ticket"

Read the file at the referenced path. The user will normally pass the path or the issue number directly.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a file with one **child** file per ticket.

- **Map**: `.scratch/<effort>/map.md` (the Notes / Decisions-so-far / Fog body).
- **Child ticket**: `.scratch/<effort>/issues/NN-<slug>.md`, numbered from `01`, with the question in the body. A `Type:` line records the ticket type (`research`/`prototype`/`grilling`/`task`); a `Status:` line records `claimed`/`resolved`.
- **Blocking**: a `Blocked by: NN, NN` line near the top. A ticket is unblocked when every file it lists is `resolved`.
- **Frontier**: scan `.scratch/<effort>/issues/` for files that are open, unblocked, and unclaimed; first by number wins.
- **Claim**: set `Status: claimed` and save before any work.
- **Resolve**: append the answer under an `## Answer` heading, set `Status: resolved`, then append a context pointer (gist + link) to the map's Decisions-so-far in `map.md`.

## This repo's conventions

- `.scratch/` is a working area, not a record. It is ignored by git. Delete `.scratch/<feature-slug>/` when the feature is done.
- The primary source is the requirements documents (`MH-L1`, `MH-L2`, `MH-L3`) and `tests/acceptance.md`. Do not restate them in a spec or ticket. A spec points to requirement UIDs. A ticket writes its acceptance criteria as AC numbers from `tests/acceptance.md`.
- If a ticket needs a condition that has no AC, add the AC to `tests/acceptance.md` first, then reference it.
- If implementation finds a gap in the requirements, fix the requirements documents first. Do not patch the gap in a ticket.
- Pushing and opening pull requests follow the Developer Guide (`MH-DG`): only within the scope the user states.

## Flow with the skills

The flow itself is in the Developer Guide (`MH-DG`, section "開発の流れ"). The skills map onto it like this:

1. Decide the specification: `/grill-with-docs`. Record the result in the primary sources.
2. Make the working notes: `/to-spec`, then `/to-tickets`. The user approves the test seam and the ticket breakdown before anything is written.
3. Implement each ticket: `/implement` (one ticket) or `/implement-spec` (the whole graph), using `/tdd`.
4. Review: `/code-review`. Commit fixes on top.
