# ARM7TDMI Block Prefix Metadata Plan

Status: retired.

Prefix metadata is not an active plan. It is useful only if it feeds immutable prepared execution image construction.

Allowed uses:

- proving a prepared block contract before publication.
- computing a prepared block first fence or exit contract.
- summarizing a non-preparable range so analysis stops retrying it.

Disallowed uses:

- making active-tail cursor execution ask slightly fewer questions.
- adding foreground probes.
- importing or mutating prepared entries during instruction stepping.

Active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
