# ARM7TDMI Block Prefix Metadata Plan

Status: retired.

This was a reasonable supporting idea when the hot path still looked like "make active-tail cursor execution ask fewer questions." The latest profile says that shape is itself the problem.

Do not resume this as an independent plan.

Prefix metadata is useful only when it feeds one of these active goals:

- Building a PC-keyed prepared block/tape.
- Proving a static exit or first runtime fence for a prepared block.
- Summarizing a non-preparable range so future analysis stops retrying it.

Do not add prefix facts just to make the active-tail cursor loop slightly smarter. That keeps execution instruction-shaped and does not aim at the 10x target.

Current active direction: `docs/architecture/plans/gba-performance-next-architecture-wins.md`.
