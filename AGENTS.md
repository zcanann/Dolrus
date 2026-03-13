# AGENTS
This document outlines specific information for AI agents.

## [READONLY] Runbooks
These are runbooks that an agent can be directed to work on for a specific run.

### EXECUTION RUNBOOK
- Continue porting the Dolphin C++ code over to Rust, bearing in mind that this is not a 1:1 port but instead porting to our architecture.
- Review the two most recent session logs to get an idea of where we should begin.
- At the end of a session, write to session_logs/yyyy-mm-dd-HH-MM-SS.txt.txt

### CONTROLLED BURN RUNBOOK
- Remove code/tests that block current architecture and speed.
- Remove code/tests that supports unecessary features.
- Delete unused functions.
- Delete things that are "too Dolphin" -- clearly not meeting the aspirations of our project.

### CODE CLEANUP RUNBOOK
- Start from active queue + recent touched areas.
- Split monolithic files/modules, improve folder responsibility boundaries, and open follow-up tasks when needed.
- Ensure no implementations in mod.rs or lib.rs files as these filenames bear no indication as to what the code inside does.
- Ensure any libraries intended to be consumed expose more information than necessary.


## [WRITABLE] REQUESTS FROM REPO OWNER:
- 