# Architecture Plans

This directory is for living plans only. Session history and finished checkpoints belong in `session_logs/`; durable rules belong one directory up in `docs/architecture/`.

## Active Plan

- `prepared-execution.md`: the only active plan. Start here for ARM7TDMI/effect-block work.

The current priority is not more prepared-entry broadening or lookup-cache polish. The current priority is replacing hot prepared span-member/effect-block dispatch and active-tail/direct-safe poll-loop spillover with fused prepared execution blocks that own successors, leases, timing, and backend payloads.

## Plan Policy

Do not add parked, historical, or maybe-later plan files. If a note is durable architecture, put it in `docs/architecture/`. If it is a completed checkpoint or branch-specific handoff, put it in `session_logs/`. If it competes with prepared execution as the active work plan, it does not belong here.

## Hot-Path Plan Rules

For CPU execution work, any plan that conflicts with these rules is stale:

- foreground execution may check for a prepared execution block and run it, or fall back.
- foreground execution must not import prepared entries.
- foreground execution must not analyze, lower, sort, dedup, allocate, grow arenas, clone `Arc` tables, or mutate shared prepared state.
- arenas are coarse prepared-image storage and should grow rarely, at staging/import boundaries.
- ZII handles remain the default: zero returns a default dummy instance that is safe to touch and does nothing.
- no new probe lane without deleting or demoting the old lane it replaces.

When plans conflict, prefer measured runtime movement and owner-visible capability over checklist completion.
