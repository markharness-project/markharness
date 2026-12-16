# Issue tracker: GitHub issues and local Markdown

The engineering skills' issue tracker is local markdown under `.scratch/`: the working notes of work in progress (a feature's spec and tickets, or a `/wayfinder` map) live there. Work found for later becomes a GitHub issue only after asking the user (see "Work found during the work"). In this file, "ticket" means a `.scratch/` file and "issue" means a GitHub issue; the `issues/` directory keeps its name because the skills write there.

## Conventions

- One feature per directory: `.scratch/<feature-slug>/`
- The spec is `.scratch/<feature-slug>/spec.md`
- Implementation tickets are one file per ticket at `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, numbered from `01`, never a single combined tickets file
- Triage state is recorded as a `Status:` line near the top of each ticket file (`ready-for-agent` for a ticket ready to implement; `claimed` and `resolved` while and after it is worked)
- Comments and conversation history append to the bottom of the file under a `## Comments` heading

## When a skill says "publish to the issue tracker"

When the skill writes the working notes of work in progress (`/to-spec`, `/to-tickets`, `/wayfinder`), create a new file under `.scratch/<feature-slug>/` (creating the directory if needed). For anything else, follow "Work found during the work" below: ask the user before creating a GitHub issue.

## When a skill says "fetch the relevant ticket"

Read the file at the referenced path. The user will normally pass the path or the ticket number directly.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a file with one **child** file per ticket.

- **Map**: `.scratch/<effort>/map.md` (the Notes / Decisions-so-far / Fog body).
- **Child ticket**: `.scratch/<effort>/issues/NN-<slug>.md`, numbered from `01`, with the question in the body. A `Type:` line records the ticket type (`research`/`prototype`/`grilling`/`task`); a `Status:` line records `claimed`/`resolved`.
- **Blocking**: a `Blocked by: NN, NN` line near the top. A ticket is unblocked when every file it lists is `resolved`.
- **Frontier**: scan `.scratch/<effort>/issues/` for files that are open, unblocked, and unclaimed; first by number wins.
- **Claim**: set `Status: claimed` and save before any work.
- **Resolve**: append the answer under an `## Answer` heading, set `Status: resolved`, then append a context pointer (gist + link) to the map's Decisions-so-far in `map.md`.

## This repo's conventions

- "Issue", without a qualifier, means a GitHub issue. A GitHub issue can be the `origin` of a requirement; a `.scratch/` file cannot.
- `.scratch/` is a working area, not a record. It is ignored by git. Delete `.scratch/<feature-slug>/` when the feature is done.
- The primary source is the requirements documents (`MH-L1`, `MH-L2`, `MH-L3`) and the Scenarios under `.markharness/`. Do not restate them in a spec or ticket. A spec points to requirement UIDs. A ticket writes its acceptance criteria as Scenario display IDs.
- If a ticket needs a condition that has no Scenario, write the Scenario with `apply` first (the user reviews it), then reference it.
- If implementation finds a gap in the requirements, fix the requirements documents first. Do not patch the gap in a ticket.
- Pushing and opening pull requests follow the Developer Guide (`MH-DG`): only within the scope the user states.

## Work found during the work

- When you find work that is not needed now but should be fixed later, or that can be fixed on its own, ask the user whether to record it as a GitHub issue or include it in the current work. Give the reason for each option. Do not decide alone.
- If the user chooses a GitHub issue, create one. If the user chooses the current work, do it on the current branch. When the current work has working notes in `.scratch/<feature-slug>/`, add a ticket to its `issues/` first.
- Exception: a gap in the primary sources found during implementation is not a candidate. The Developer Guide (`MH-DG`) already decides it: fix the primary sources in the same PR.

## Flow with the skills

The flow itself is in the Developer Guide (`MH-DG`, section "開発の流れ"). The skills map onto it like this:

1. Decide the specification: `/grill-with-docs`. Record the result in the primary sources.
2. Make the working notes: `/to-spec`, then `/to-tickets`. The user approves the test seam and the ticket breakdown before anything is written.
3. Implement each ticket: `/implement` (one ticket) or `/implement-spec` (the whole graph), using `/tdd`.
4. Review: `/code-review`. Commit fixes on top.
