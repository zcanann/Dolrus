# AGENTS
This document outlines specific information for AI agents.

## [READONLY] Runbooks
These are runbooks that an agent can be directed to work on for a specific run.

### EXECUTION RUNBOOK
- Read `README.md`, `docs/architecture/dependency-rules.md`, and the two most recent session logs that actually exist to decide where to continue.
- Determine the next concrete task yourself from repo state and the README delivery priorities. Do not treat priorities as a strict gate ladder.
- Continue porting Dolphin or mGBA behavior into Rust where it fits our architecture, bearing in mind that this is not a 1:1 port but instead porting to our architecture.
- If the obvious porting task is blocked, choose the next smallest enabling task that unblocks future porting rather than stopping immediately.
- Prefer work that improves real browse/open usability, launchability, visible output, bootability, input, timing, hardware behavior, or other owner-meaningful capability over low-value polish.
- Do not spend repeated sessions polishing the same narrow UX area unless it is clearly unlocking a new owner-visible capability or removing substantial friction.
- When doing desktop/frontend work, treat `squalr_workspace` as the default reference app. Reuse its docking system, theming direction, panel patterns, and overall shell model unless there is a documented reason not to.
- Do not invent ad-hoc desktop shells or isolated viewer windows when the same feature can be added to the reference-style docked workspace.
- If you intentionally diverge from the `squalr_workspace` reference for frontend work, explain the reason clearly in the session log.
- When changing Rust code, verify from `dolrus/` with `cargo test --workspace`.
- At the end of a session, write to `session_logs/yyyy-mm-dd-HH-MM-SS.txt.txt` by default. If the agent is running in a dedicated lane worktree, write to `session_logs/<lane>/yyyy-mm-dd-HH-MM-SS.txt.txt` instead.
- Commit all workspace changes and push to `master`. If operating from a dedicated lane worktree branch, pull the latest `master` before pushing your lane tip back to `master`, and do not force-push. Note: if prior changes exist from a previous iteration, consider whether you should keep them. Do not ask the user, decide for yourself.

### CONTROLLED BURN RUNBOOK
- Inspect recent touched areas, recent session logs, and architecture docs to find unnecessary code or tests that are actively getting in the way.
- Remove code/tests that block current architecture and speed.
- Remove code/tests that supports unecessary features.
- Delete unused functions.
- Delete things that are "too Dolphin" -- clearly not meeting the aspirations of our project.
- If removal reveals an architecture gap, document it in the session log and add an ADR only if the choice needs to be locked in.

### CODE CLEANUP RUNBOOK
- Start from recent touched areas and the two most recent session logs.
- Read `docs/architecture/dependency-rules.md` before moving code between crates or layers.
- Split monolithic files/modules, improve folder responsibility boundaries, and open follow-up tasks when needed.
- Ensure no implementations in mod.rs or lib.rs files as these filenames bear no indication as to what the code inside does.
- Ensure any libraries intended to be consumed expose more information than necessary.
- When changing Rust code, verify from `dolrus/` with `cargo test --workspace`.


## [WRITABLE] REQUESTS FROM REPO OWNER:
- 
