# AGENTS
This document outlines specific information for AI agents.

## [READONLY] Runbooks
These are runbooks that an agent can be directed to work on for a specific run.

### EXECUTION RUNBOOK
- Read `README.md`, `docs/architecture/dependency-rules.md`, and the two most recent session logs that actually exist to decide where to continue.
- Determine the next concrete task yourself from repo state and current milestone needs.
- Continue porting Dolphin or mGBA behavior into Rust where it fits our architecture, bearing in mind that this is not a 1:1 port but instead porting to our architecture.
- If the obvious porting task is blocked, choose the next smallest enabling task that unblocks future porting rather than stopping immediately.
- When changing Rust code, verify from `dolrus/` with `cargo test --workspace`.
- At the end of a session, write to session_logs/yyyy-mm-dd-HH-MM-SS.txt.txt
- Commit all workspace changes and push to master. Note: if prior changes exist from a previous iteration, consider whether you should keep them. Do not ask the user, decide for yourself.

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
