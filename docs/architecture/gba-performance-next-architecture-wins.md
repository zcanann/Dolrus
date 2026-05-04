# GBA Performance Architecture Wins

This is the active performance and simplification plan. The last few hundred commits have not moved the owner-visible desktop profile enough. Treat that as a signal: the code is optimizing symptoms instead of changing the hot-path shape.

The goal is not more caches, more counters, more clever bypasses, or more one-off fast paths. The goal is to reduce GBA execution to the few representations that let the emulator skip whole ranges of work. The focused design for the new CPU path lives in `docs/architecture/gba-effect-execution-architecture.md`.

## Current Read

Latest desktop profile: `app-desktop`, PID 24744, supplied 2026-05-03. Treat this as the current four-GBA production baseline.

The profile is still dominated by live GBA CPU execution:

- Machine stepping: `GbaMachine::step_into_with_collection` ~96.9%, `execute_arm7tdmi_instruction_budget` ~96.7%, `run_machine_step_worker` ~73.8%.
- Cached ARM7TDMI dispatch: standard/cached execution source path ~39%, cached decoded instruction path ~39%, inner cached-dispatch closure ~28.6%.
- Runtime-boundary tax: proven runtime service ~16.5%, runtime-safe active-tail loop ~13.9%, instruction runtime boundaries ~11.3%, exact-boundary service ~8.4% and ~7.8%, quiet-window lookup ~5.5%, next scheduler boundary ~4.9%.
- Generic opcode work: Thumb opcode execution ~9.4%, register-only active-tail run ~8.6%, Thumb block-transfer execution ~5.6%.
- PPU/capture: PPU step/capture ~6.8%, visible scanline capture ~6.5%, bitmap scanline output/prep ~5.4% and ~5.2%.
- Unattributed native/copy cost: `vcruntime140.dll` buckets ~7.1%, ~3.2%, ~2.0%, and more ~1%; `memcpy` ~1.6%.

Do not celebrate counters that do not remove these buckets or improve four-GBA wall-clock behavior.

## The Four Things That Matter

### 1. Shared Effect Graphs / Routine Summaries

The north-star representation is not a tape. A tape is linear and executable; it is a lowering target. The reasoning layer should be an effect graph:

```text
instruction facts -> block graph -> routine candidates -> loop/effect summaries -> executable lowering
```

This graph must be reusable infrastructure, not a GBA-only subsystem. GBA supplies ARM7TDMI facts. GameCube/Wii should later supply PowerPC facts. The shared layer belongs under `emulation/emulation-common`, with console-specific adapters at the edges.

The first useful graph does not need a heroic decompiler. It needs to be stupidly fast:

- linearly scan immutable code-like regions and record cheap instruction facts.
- seed targets from branches/calls as routine candidates.
- split basic blocks on known targets, fallthroughs, terminals, indirects, and unknowns.
- count loops with backedges/SCCs before trying to solve them.
- classify effects into register-only, memory read/write, block memory, branch/call/return, system, and unknown.
- treat indirects and code/data confusion as conservative exits.

The graph model should be region-first and Squalr-simple:

```text
NormalizedRegion -> ExecutableRegion view -> ExecutionSnapshot -> BlockSummary -> FunctionSummary -> SummaryBundle
```

Runtime summaries should not own copies of ROM/RAM bytes. They should point at canonical executable regions and store ranges, ids, generations, and arena offsets. Fixed shards may exist inside an executable region for poisoning, but "chunk id" should not be the public mental model.

Done when we can audit Mario & Luigi and other ROMs for a credible upper-bound estimate: how many blocks, loops, routine candidates, block-memory spans, copy/fill/poll shapes, and unknown exits are even worth optimizing.

### 2. Effect Tapes / Executable Spans

Hot execution must become "enter prepared effect tape, run until proof breaks" instead of "decode/dispatch/service one instruction at a time."

An effect tape is the GBA equivalent of Squalr's compact scan filter: one executable representation that covers a range by describing state effects under proof. It is not where we should do most global reasoning. It should be emitted from graph summaries and contain:

- compact effect ops.
- fetch/timing facts.
- memory-region proof requirements.
- stop reasons: event boundary, cycle budget, DMA, IRQ, low-power, PC load, stale proof, self-modifying write, unsupported side effect.

The first useful lowering can still be direct-safe memory-plan spans/effect tapes. A 2026-05-03 Mario & Luigi diagnostics probe saw `direct_safe_run_candidates=67713/186370/max15`, so there is real runway. The missing conceptual win is pushing those local facts up into graph/routine/loop summaries instead of repeatedly discovering one instruction at a time.

Executable lowering may be partial:

```text
basic instruction IR -> basic instruction IR -> fat memcpy/fill/poll IR -> basic instruction IR -> exit
```

Fat IR ops must be worth their dynamic guards. Tiny loops should stay interpreted or use boring basic-instruction IR.

Done when `execute_next_arm7tdmi_instruction_with_*` and the cached-dispatch closure shrink materially.

### 3. Runtime Windows

Runtime-boundary work must become a span/window cost, not an instruction tax.

A runtime window is the GBA equivalent of Squalr's merged snapshot region: one range where the emulator can safely advance without rediscovering the same boundaries every instruction. It should represent:

- safe cycle budget.
- exact next eventful boundary.
- proof of which subsystems are quiet.
- focused re-entry state after DMA/event service.

Done when proven runtime service, instruction-boundary service, exact-boundary service, quiet-window lookup, and scheduler-boundary lookup fall together.

### 4. Shared ROM Facts

Four same-ROM machines must not discover the same immutable execution shape four times.

Shared ROM facts are the only multithreaded/off-CPU cache work that currently makes architectural sense. They may include:

- hot ROM PCs and span boundaries.
- decoded immutable ROM ops.
- graph nodes, block edges, routine candidates, and loop summaries.
- span classifications.
- direct-safe plan requirements.
- immutable fetch/timing facts.
- pre-lowered IR blocks or executable spans.

They must not include mutable machine state: WRAM, MMIO, timers, DMA, PPU, serial/link, IRQ, low-power state, or runtime-boundary service.

Done when repeated-ROM four-GBA sessions show real wall-clock/profile movement from shared preparation/import.

## Foreground, Startup, Background

The foreground emulator must remain simple:

```text
summary ready + not poisoned + cheap dynamic guards pass -> fast path
anything else -> interpreter
```

No foreground path should perform expensive proof construction. The expensive work has two places to live:

- ROM select / before `T=0`: build static graph facts and same-ROM summary bundles while the user is launching a game.
- Background workers: refine hot execution-seeded graphs, summarize loops/routines, lower profitable IR, and publish immutable bundles while normal interpretation continues.

Publication should be lock-free for readers: foreground machines see no bundle, an old bundle, or a new bundle. They do not wait. Same-ROM sharing is the first sharing target. Cross-ROM/global sharing is deferred until measurements prove it pays for its complexity.

## Simplicity Plan

Refactor around the four shapes above. Delete or isolate machinery that only exists because execution is still per-instruction.

### Keep

- `EffectGraph`: the shared fact/block/routine/loop reasoning layer.
- `ExecutableSpan`: the prepared range of decoded CPU work.
- `RuntimeWindow`: the proven range of safe runtime cycles.
- `SharedRomFacts`: immutable same-ROM metadata reused across machines.
- `SummaryBundle`: immutable startup/background publication unit consumed without blocking foreground emulation.

### Collapse

- Active-tail, register-only tail, direct-safe instruction, cached decoded instruction, and runtime-safe stitch paths should become entry/fallback details for spans, not separate architectural layers.
- Effect tapes should be lowerings from graph/routine summaries, not the place where routine-level optimization is invented.
- Static proof should become poisonable generations/dependencies. Runtime proof should be tiny dynamic guards only.
- Runtime-boundary service helpers should converge on "open window, consume window, close/service boundary" instead of being called from every local fast path.
- Diagnostics should measure span/window/shared-fact wins, not spawn another permanent counter family for every failed idea.

### Delete Or Quarantine

- Micro-fast-paths that only shave one predicate or one failed probe.
- Duplicate cursor/proof carry paths that do not feed span execution.
- Long-lived diagnostics for experiments that already answered their question.
- Any new branch/control-flow batching attempt that cannot be expressed as a graph summary lowered to an executable span with conservative stop reasons.

### Refactor Order

1. Carve the current giant step logic into clear files by responsibility:
   - instruction budget and machine stepping.
   - runtime window/open/consume/close.
   - active-tail/span execution.
   - runtime-boundary service.
   - diagnostics/counters.
2. Preserve behavior while carving. The first refactor win is readability and removing duplicate decision paths, not speed.
3. Introduce the shared effect graph audit layer in `emulation-common` and feed it from a GBA ROM scanner.
4. Add a region-view execution snapshot model over canonical ROM/RAM bytes; do not copy runtime memory into graph storage.
5. Add startup/background summary publication.
6. Use graph counts and hot PC/mode samples to choose the next lowering target: straight block spans, direct-safe block-memory spans, or loop/routine summaries.
7. Move the active-tail loop toward "try published summary, otherwise one instruction fallback."
8. Only then broaden shared ROM fact publication/import.

If a refactor does not make one of the four shapes easier to express, do not do it.

## Near-Term Execution Order

1. Build the reusable effect graph/audit crate under `emulation-common`.
2. Add a GBA static ROM adapter and audit command for Mario & Luigi style estimates.
3. Add ROM-select startup analysis that can publish same-ROM summary bundles before `T=0`.
4. Add execution-seeded graph facts so static code/data noise can be filtered by real hot PCs.
5. Add background workers that refine and publish bundles without blocking foreground emulation.
6. Lower the first graph-selected target into executable spans/IR blocks: likely counted loops, direct-safe block memory, or straight register/memory blocks.
7. Collapse runtime-boundary service around spans.
8. Attribute CRT/copy buckets after the execution shape is no longer dominated by per-instruction dispatch.
9. Optimize PPU only after CPU-shape work lands or stalls.

## Measurement Rules

- Use the four-GBA desktop profile as the production truth. Use one-GBA only for isolation.
- Use `app-headless gba-boot-smoke --gba-count 4 --step-collection live` for desktop-like wall-clock probes.
- Use diagnostics collection only when counters are needed.
- Compare wall-clock first: load time, first-frame time, visible progress/frame count, and desktop CPU profile movement.
- For graph/span/window/shared-fact work, track instruction facts, basic blocks, routine candidates, loops/backedges/SCCs, indirect exits, unknown/system exits, memory-effect blocks, optimizable block/routine estimates, startup analysis wall time, background queue lag, summary bundle hit/miss, poisoned-summary fallback, dynamic guard failure, span hit/miss, span length, fallback reasons, runtime-window cycles consumed, boundary service count, shared fact publish/import, and foreground wait.
- Do not reprofile after every cleanup. Reprofile after a complete refactor/shape slice.

## Guardrails

- Do not parallelize mutable emulated hardware ordering.
- Shared background/off-CPU work may prepare immutable ROM metadata only. Machine-local RAM summaries are allowed only behind local epochs and must never be published as shared facts.
- Startup analysis may spend real CPU before `T=0`; foreground emulation may not block on background proof work after launch.
- Keep BIOS, MMIO, save/GPIO/RTC/EEPROM, palette, VRAM, OAM, PC loads, DMA, IRQ, serial/link, audio, low-power wake, and uncertain cartridge behavior conservative.
- Do not add more narrow direct-safe opcode variants unless they directly feed span execution.
- Do not spend another session on active-tail/cursor/decode micro-trims unless the change collapses into `EffectGraph`, `ExecutableSpan`, `RuntimeWindow`, or `SharedRomFacts`.
- Do not put shared graph infrastructure in GBA. GBA and GC/Wii should provide adapters into the same common graph/audit model.
- Do not add per-node owned dependency vectors or runtime byte copies to graph summaries. Use region views, arena ranges, and poisonable generations.
- If interpreter spans cannot move the profile, revisit dynarec/JIT explicitly instead of spending another hundred commits on interpreter trivia.

## Recent Checkpoints

- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-live.json`: release live four-GBA smoke, `VisibleProgress`, `load_ms=26`, `first_frame_ms=16`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-runtime-safe-tail-stitch-diagnostics.json`: `runtime_safe_stitches=257976`, split `register_run=83700`, `direct_safe_instruction=174274`, `generic_instruction=2`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-candidates.json`: direct-safe run candidates `67715/186338/max15`.
- `captures/gba-boot-smoke-mario-luigi-2026-05-03-direct-safe-run-skip-register-probe.json`: reduced impossible `register_only_run_unavailable` probes from ~297k to `201695`; useful evidence, not a meaningful win.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-refinement-projection-2026-05-04.json`: refined startup graph projection from hot misses. In a one-second Mario & Luigi diagnostics smoke, seedable ROM miss samples were projected to become summary hits (`351/351` seedable samples, `10` unique seed addresses), while the larger miss mass was BIOS/IWRAM and correctly ignored by shared ROM facts (`2818` ignored samples).
- `captures/gba-boot-smoke-mario-luigi-effect-graph-refinement-publication-2026-05-04.json`: same projection path routed through a session-level `RuntimeGbaEffectGraphStartupSummaryPublication`, proving the baseline/refined summary handoff shape before foreground execution consumes it.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-background-refinement-2026-05-04.json`: diagnostics-gated background refinement publication. The runtime worker can now spawn a one-shot immutable ROM summary refinement from hot misses without blocking foreground stepping; the first trigger remains conservative and should evolve into multi-generation publication.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-background-refinement-diagnostics-2026-05-04.json`: added explicit refinement publication diagnostics. A three-second Mario & Luigi smoke reports `spawned=1`, `completed=1`, `published=true`, `seeds=5`, `seeded_samples=342`, `ignored_samples=3750`, and `build_ns=5672485200`; this proves the handoff is visible, but also shows whole-analysis rebuilds are too expensive for the eventual background loop.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-generational-refinement-seeded-2026-05-04.json`: publication can now append bounded refined generations (`generations=1/8` in this smoke) and readers search newest refined summaries before baseline. The worker also drops no-seed windows instead of spending seconds rebuilding analyses for BIOS/IWRAM-only misses. The remaining problem is still visible: the one useful generation took `build_ns=11204464900`, so the next target is incremental seeded block/bundle construction rather than full startup-analysis rebuild.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-seed-window-refinement-2026-05-04.json`: refined publication now builds bounded seed windows instead of rebuilding full startup analyses. The useful three-second Mario & Luigi generation reports `seeds=7`, `seeded_samples=347`, `ignored_samples=3746`, and `build_ns=71700`; noisy follow-up windows are tracked as `no_seed_windows=8` and `insufficient_seed_windows=14` instead of filling the generation array. This moves refinement build cost into the right order of magnitude, though it still needs better hit attribution and profitability selection.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-refined-hit-attribution-2026-05-04.json`: startup summary probes now distinguish baseline from refined-generation hits. In a three-second Mario & Luigi diagnostics smoke, summary hits were `1249/11274`, with `baseline_hits=1244`, `refined_hits=5`, and one refined generation built from `seeds=8`, `seeded_samples=345`, `ignored_samples=3771`, `build_ns=95300`. The refined path is being consumed, but the useful hit share is still tiny; the next real performance work is lowering refined summaries into executable span/IR fallback paths rather than only counting probes.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-executable-candidate-attribution-2026-05-04.json`: summary records now carry execution-shape metadata (`instruction_count`, memory-effect bit, straight-line optimizable bit), and foreground probes count executable candidates. A three-second Mario & Luigi diagnostics smoke reports `startup_summary=1232/11085`, `baseline_hits=1219`, `refined_hits=13`, `exec_candidates=1183`, `refined_exec_candidates=9`, and `exec_candidate_instructions=19164`. This confirms most summary hits already describe blocks worth lowering; the missing piece is machine-local consumption of graph candidates as spans/IR with conservative fallback.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-refined-candidate-prewarm-2026-05-04.json`: refined graph executable candidates are now consumed by the live machine layer by warming the shared ROM block cache after publication. A three-second Mario & Luigi diagnostics smoke reports `startup_summary=1262/11329`, `refined_hits=12`, `exec_candidates=1210`, `refined_exec_candidates=9`, `build_ns=156700`, and `prewarm=15/15`. This is still a conservative bridge into the existing block/span machinery, not the final effect-IR executor, but the graph facts now affect machine-local caches instead of remaining read-only diagnostics.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-startup-long-rom-block-warmup-2026-05-04.json`: startup and refined graph candidates now carry bounded block length into the machine layer. The shared ROM block cache can replace an old 16-op max-count block with a longer graph-requested block, and live sessions prewarm baseline startup candidates before the first emulated cycle. A three-second Mario & Luigi diagnostics smoke reports `startup_prewarm=55/64`, `startup_prewarm_instructions=4096`, refined `prewarm=14/16`, and `prewarm_instructions=267`. This is still conservative block-cache lowering, but it finally lets graph facts affect span length instead of only hit attribution or early cache fill.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-hot-summary-shapes-2026-05-04.json`: diagnostics now aggregate startup summary hits by summary shape, not only top PCs. A three-second Mario & Luigi smoke reports `startup_summary=1239/11304`, `exec_candidates=1184`, and the top 64 hot shapes cover `1072` hits with `18761` weighted instructions. Those hot shapes are almost entirely Thumb, memory-effect, straight-line candidates (`1037` straight-line hits in the top 64), led by `08017FDC-08018048` (`103` hits, `54` instructions), `081DA828-081DA83E` (`460` hits, `11` instructions), and `081DA72A-081DA770` (`76` hits, `35` instructions). This is the clearest current evidence that the first useful IR lowering should target hot straight-line memory-effect summaries rather than pure register-only summaries.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-parallel-startup-analysis-2026-05-04.json`: startup/refined effect-graph analysis now builds ARM and Thumb audit reports and summary bundles with scoped parallel work over immutable ROM bytes. A three-second Mario & Luigi diagnostics smoke still reaches `VisibleProgress` and reports the same hot shape profile (`startup_summary=1225/11251`, `exec_candidates=1160`, top shapes led by the same three Thumb memory-effect summaries). This is a small upfront-compute win and a stepping stone toward broader rayon-style candidate warming once summary lowering has more independent work items.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-memory-biased-prewarm-2026-05-04.json`: graph prewarm candidate ranking now prefers straight-line memory-effect summaries before static length. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1212/11017`, `exec_candidates=1163`, startup `prewarm=55/64`, and refined `prewarm=17/17` with the same hot summary shape leaders. This is still block-cache warming rather than final IR, but candidate selection is now pointed at the summary class the audit says matters.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-executable-span-lowering-2026-05-04.json`: common effect-graph bundles now lower straight-line optimizable summaries into `EffectGraphExecutableSpanRecord`s, and GBA startup/refined prewarm consumes those executable span records instead of raw summaries. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1304/12920`, `exec_candidates=1257`, startup `prewarm=55/64`, and refined `prewarm=5/5`; this keeps execution conservative through existing block-cache warming while making executable spans a real shared publication shape.
- `captures/gba-boot-smoke-mario-luigi-delayed-dma-control-fast-path-2026-05-04.json`: Thumb safe-IO active-tail execution now admits delayed DMA control writes when the channel is currently disabled, and forces a runtime-window flush after latching the future HBlank/VBlank/special timing. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`; `no_proof_dma_control` special/no-pending misses drop from `78` to `1`, and DMA store fences drop from `12601` to `12525`. This is a small runtime win, not the main architecture bet, but it removes a real conservative DMA fence without lying about runtime-window validity.
- `captures/gba-boot-smoke-mario-luigi-thumb-dma-block-store-fast-path-2026-05-04.json`: active-tail direct execution now has a conservative safe-IO Thumb store-multiple path for canonical disabled DMA setup blocks that start at a channel source register and write source/destination/count-control words. The smoke reaches `VisibleProgress` with `load_ms=684` and `first_frame_ms=81`. Counter movement is small but real: `direct_safe_memory_plan_missing` moved from `36817` to `36727`, `thumb_block_data_transfer` misses from `8046` to `7984`, and `dma_post_instruction` store fences from `12613` to `12600`. Treat this as an MMIO block executor/fence-shape checkpoint, not the missing IR-level runtime win.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-memory-tail-prewarm-2026-05-04.json`: executable spans now carry `first_memory_effect_address`, and GBA prewarm emits memory-tail candidates in addition to span-entry candidates. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1320/12885`, `exec_candidates=1264`, startup `prewarm=56/64`, and refined `prewarm=21/21`. This is a small but useful bridge toward direct memory-effect IR/span execution because graph-selected spans now preserve the address where the first memory effect begins.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-memory-tail-priority-2026-05-04.json`: graph prewarm candidates now have a named runtime shape and prefer memory-tail candidates over longer span-entry candidates when the bounded prewarm set is full. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1327/12936`, `exec_candidates=1270`, startup `prewarm=58/64`, and refined `prewarm=14/14`. This keeps the foreground path conservative while pointing the warmed machine-local block/span cache at the addresses most likely to enter direct memory-effect execution.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-memory-tail-warmup-attribution-2026-05-04.json`: ROM block warmup candidates now preserve memory-tail provenance into the machine/orchestrator layer, and diagnostics report memory-tail warmup success separately from generic block warmup. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1326/12964`, `exec_candidates=1272`, startup `prewarm=58/64`, `memory_tail_prewarm=58/64`, and refined `prewarm=5/5`, `memory_tail_prewarm=0/0`. The graph-selected memory-tail shape is now measurable at the consumption boundary, which gives the next direct-safe/effect-IR lowering pass a concrete success signal.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-memory-tail-direct-safe-readiness-2026-05-04.json`: memory-tail warmup attribution now records the contiguous direct-safe memory-plan run available at each warmed block entry. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `startup_summary=1335/12964`, `exec_candidates=1275`, startup `prewarm=58/64`, `memory_tail_prewarm=58/64`, and `memory_tail_direct_safe=58/58/max64` with `333` direct-safe entry instructions. This proves the graph-selected memory-tail set is not just warming arbitrary ROM blocks; every successful startup tail is already shaped for the current direct-safe span executor.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-before-register-probe-2026-05-04.json`: active-tail execution now observes multi-op direct-safe memory cursors before attempting the register-only run path, using the same direct-safe proof as before but entering the span path earlier. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports startup `memory_tail_direct_safe=58/58/max64`, `direct_safe_span_runs=330773/462907/max15`, and reduces `register_only_run_unavailable` to `269260` from the prior ~375k range. The tradeoff is visible too: direct-safe missing probes rose (`direct_safe_memory_plan_missing=131923`) because unsupported memory-region cursors are now asked for direct-safe proof before falling back; the next refinement should bias this early observation toward graph-selected or proven-supported memory tails instead of every multi-op memory-plan cursor.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-gated-direct-safe-entry-2026-05-04.json`: graph memory-tail warmups now mark cached block entries with their direct-safe run length, and the pre-register-probe direct-safe observation is gated to those graph-marked entries. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, keeps startup `memory_tail_direct_safe=58/58/max64`, and returns `direct_safe_memory_plan_missing` to `102018` instead of the broad-probe `131923`. `register_only_run_unavailable=374056`, so this is a corrective boundary rather than a performance win by itself: graph-selected tails need to be consumed as durable span/IR entry points, not inferred opportunistically from arbitrary active cursors.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-run-marking-2026-05-04.json`: graph memory-tail provenance is now marked across the whole contiguous direct-safe run with a decreasing remaining-op count instead of only at the entry op. The three-second Mario & Luigi diagnostics smoke still reaches `VisibleProgress`, reports startup `memory_tail_direct_safe=58/58/max64`, and stays bounded (`direct_safe_memory_plan_missing=102034`, `register_only_run_unavailable=374390`). This makes the metadata model less lossy, but the negligible counter movement confirms that cursor-side inference is exhausted; the next lowering needs an explicit graph-tail span/IR entry point.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-explicit-memory-tail-spans-2026-05-04.json`: `EffectGraphExecutableSpanRecord` now has an entry kind, and summary bundles publish first-memory-effect tail records alongside summary-entry span records. GBA prewarm consumes these published tail spans directly instead of synthesizing memory-tail candidates in the runtime layer. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, preserves startup `memory_tail_direct_safe=58/58/max64`, and reports refined `memory_tail_direct_safe=4/4/max2`; the foreground execution path is still conservative, but the graph-tail handoff is now a durable shared publication shape.
- `captures/gba-boot-smoke-mario-luigi-quiet-direct-safe-preprobe-2026-05-04.json`: the pre-register-probe direct-safe observation now uses the trusted quiet proof path, preserving diagnostics-mode behavior while avoiding fallback-counter pollution from failed eligibility probes. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, restores the broad register-probe reduction (`register_only_run_unavailable=269291`) while keeping `direct_safe_memory_plan_missing=102321` near the pre-broad-probe baseline instead of the prior `131923` spike. This is the current best direct-safe span executor win: broad enough to matter, quiet enough to keep diagnostics honest.
- `captures/gba-boot-smoke-mario-luigi-single-op-quiet-direct-safe-preprobe-2026-05-04.json`: quiet pre-register-probe direct-safe observation now also covers single-op direct-safe cursors, not only multi-op runs. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and cuts `register_only_run_unavailable` again to `44417` while keeping `direct_safe_memory_plan_missing=102318`. Most remaining register-only miss probes are now genuinely unsupported or non-memory cases instead of direct-safe memory instructions waiting behind an avoidable register-only failure.
- `captures/gba-boot-smoke-mario-luigi-skip-ineligible-direct-safe-register-probe-2026-05-04.json`: when the quiet direct-safe eligibility probe rejects a memory-plan cursor, the active-tail loop now skips the guaranteed-failing register-only run probe and falls through to the existing direct-safe/generic single-step path. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reduces `register_only_run_unavailable` to `2046`, and keeps `direct_safe_memory_plan_missing=102422` as the honest unsupported-memory fallback signal. The remaining register-only misses are no longer dominated by Thumb load/store shapes.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-miss-io-buckets-2026-05-04.json`: direct-safe memory-plan miss diagnostics now include IO-address buckets for Thumb load/store shapes. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and shows the unsupported MMIO tail is not a single vague IO bucket: leading Thumb load/store miss buckets are `immediate_store_word:dma=18801`, `immediate_load_halfword:display=14384`, `immediate_store_halfword:interrupt=9290`, and `immediate_load_halfword:interrupt=6170`. This keeps IO out of the direct-safe surface while giving the next runtime-window/MMIO lowering pass concrete hardware families to target.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-miss-aggregate-io-buckets-2026-05-04.json`: direct-safe memory-plan miss diagnostics now also report aggregate IO-address buckets for miss paths that already compute effective addresses, initially Thumb load/store and Thumb block-transfer diagnostics rather than only the shape-specific Thumb load/store view. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and reports `direct_safe_miss_io=[dma=24478, display=24382, interrupt=15465, waitcnt=6148]`. That keeps the concrete target order visible for the next conservative runtime-window/MMIO lowering pass: start with DMA and display/interrupt register traffic, with WAITCNT kept explicit because it can change following fetch timing.
- `captures/gba-boot-smoke-mario-luigi-arm-inclusive-direct-safe-miss-io-buckets-2026-05-04.json`: ARM single-data-transfer and ARM halfword/signed-transfer direct-safe miss diagnostics now compute effective addresses and feed the same aggregate IO bucket counters. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and reports `direct_safe_missing_handlers=[thumb_load_store=68863, arm_single_data_transfer=23420, thumb_block_data_transfer=8088, arm_halfword_signed_data_transfer=1538]`, `direct_safe_miss_reasons=[unsupported_region=78489, unsupported_operation=23420]`, and `direct_safe_miss_io=[display=24694, dma=24476, unknown=18176, interrupt=16694]`. The concrete MMIO leaders are still display, DMA, and interrupt traffic, while ARM attribution exposes a large unsupported-operation/unknown class that should stay outside a first MMIO executor target.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-miss-io-offsets-2026-05-04.json`: direct-safe memory-plan miss diagnostics now also report aggregate IO halfword-offset counters, keeping the broad IO-family buckets while exposing exact register targets. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and reports `direct_safe_miss_io_offsets=[0x208=16671, 0x006=14404, 0x0D8=6890, 0x0D4=6752, 0x204=6151, 0x0DC=5573]`. The next narrow runtime-window/MMIO candidate is no longer an abstract display/DMA/interrupt bucket: it is IME, VCOUNT, DMA3 destination/source low, WAITCNT, and DMA3 count low traffic.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-vcount-load-flush-2026-05-04.json`: VCOUNT halfword reads at `0x04000006` are now a narrowly direct-safe MMIO load surface, but the direct-safe active-tail executor forces a runtime flush immediately after those reads so polling loops cannot observe stale scanline state inside a batched span. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes `0x006` from the leading direct-safe miss IO offsets, and reports `direct_safe_tls_io=[immediate_store_word:dma=18830, immediate_store_halfword:interrupt=9301, immediate_load_halfword:interrupt=6170, immediate_load_halfword:waitcnt=6149]` with `direct_safe_miss_io_offsets=[0x208=16669, 0x0D8=6892, 0x0D4=6754, 0x204=6151, 0x0DC=5570, 0x0DE=4111]`. A first attempt without the flush boundary ended on a solid white frame, which is useful evidence that volatile MMIO reads need a runtime-window contract rather than only a side-effect-free load proof.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-waitcnt-load-2026-05-04.json`: WAITCNT halfword reads at `0x04000204` are now a narrowly direct-safe MMIO load surface without a forced runtime flush. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes `0x204` from the leading direct-safe miss IO offsets, and drops the prior `immediate_load_halfword:waitcnt` TLS bucket; the remaining leaders are `direct_safe_miss_io_offsets=[0x208=16671, 0x0D8=6892, 0x0D4=6753, 0x0DC=5565, 0x0DE=4111, 0x004=780]` and `direct_safe_tls_io=[immediate_store_word:dma=18828, immediate_store_halfword:interrupt=9303, immediate_load_halfword:interrupt=6170, immediate_load_halfword:non_io=5628]`. WAITCNT writes remain conservative because they change following fetch timing, but side-effect-free reads can now stay in direct-safe spans.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-ime-load-2026-05-04.json`: IME halfword reads at `0x04000208` are now a narrowly direct-safe MMIO load surface without a forced runtime flush. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and reduces the leading `0x208` direct-safe miss offset from the prior `16671` to `10515`, matching the expected split where reads leave the unsupported path and IME/interrupt writes remain conservative. The remaining leaders are `direct_safe_tls_io=[immediate_store_word:dma=18830, immediate_store_halfword:interrupt=9303, immediate_load_halfword:non_io=5624, immediate_load_halfword:dma=4128]` and `direct_safe_miss_io_offsets=[0x208=10515, 0x0D8=6892, 0x0D4=6754, 0x0DC=5570, 0x0DE=4111, 0x004=784]`.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-rayon-startup-warm-2026-05-04.json`: startup effect-graph analysis now uses rayon for large immutable ARM/Thumb ROM fact scans, and the common graph builder no longer constructs a per-address `HashMap` or `BTreeSet` for block/routine starts. Instead it treats the sorted instruction facts as the owned arena and uses sorted address lists plus binary search for membership. A warm four-GBA live Mario & Luigi smoke still reaches `VisibleProgress` (`load_ms=628`, `first_frame_ms=49`, `frames=169`); the first compile-adjacent sanity run was similar at `load_ms=635`. This removes the profile-visible eq/hash/tree tax from graph construction, while the larger foreground profile still depends on lowering and consuming published spans/IR instead of per-instruction execution.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-direct-safe-runtime-entry-2026-05-04.json`: active-tail execution now has an explicit graph-memory-tail direct-safe span source and diagnostics distinguish graph-backed direct-safe candidates/runs from ordinary cursor-discovered spans. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, but reports `graph_direct_safe_candidates=0/0/max0` and `graph_direct_safe_span_runs=0/0/max0` while startup prewarm still reports `memory_tail_direct_safe=58/58/max64`. This is a useful null result: graph-selected tail metadata is making it into warmup, but not surfacing as runtime active-tail cursor consumption yet. The next task is to trace the shared/prewarmed ROM block metadata import path and make graph-tail span records durable foreground entries rather than relying on cursor-side inference.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-shared-metadata-import-2026-05-04.json`: graph memory-tail direct-safe run markers are now preserved in shared ROM block prepared metadata and imported into later machine-local block commits. A regression test proves a second machine can import the marker from the shared ROM block cache. The three-second Mario & Luigi diagnostics smoke still reaches `VisibleProgress` and still reports `graph_direct_safe_candidates=0/0/max0`, so shared metadata evaporation was a real hole but not the whole foreground-consumption problem. The likely remaining issue is overlap: graph-tail prewarm marks a block starting at the memory-effect address, while normal execution often enters an earlier block and reaches that address as an interior active-tail cursor. The next slice should use address-keyed graph-tail span entries or another durable lookup independent of the current block's start address.
- `captures/gba-boot-smoke-mario-luigi-effect-graph-prewarm-dedup-2026-05-04.json`: graph prewarm candidate dedup now keeps the highest-ranked candidate per `(address, length, shape)` even when duplicates are not adjacent, without the accidental insertion-loop startup cost. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` with `load_ms=659`, `first_frame_ms=96`, startup `prewarm=58/64`, and `memory_tail_direct_safe=58/58/max64`. This is a correctness and startup-scaling repair, not a foreground runtime win; graph-selected tails still need a durable address-keyed runtime entry.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-address-keyed-probe-diagnostics-2026-05-04.json`: graph memory-tail direct-safe runs are now also recorded in a sorted machine-local address table keyed by `(execution_mode, instruction_address)`, and runtime diagnostics distinguish graph-tail cursor hits from proof misses. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, but reports `graph_direct_safe_cursors=0/0/max0`, `proof_miss=0`, and `graph_direct_safe_candidates=0/0/max0`. That rules out proof rejection and shows the active-tail loop never lands on a graph-published tail address in this workload. The next real IR/runtime win should consume graph executable spans at block/span formation or runtime-window planning time, not only as an opportunistic active-tail cursor probe.
- `captures/gba-boot-smoke-mario-luigi-graph-tail-address-keyed-full-run-2026-05-04.json`: graph-tail warmup now records every op in a marked direct-safe run into the address-keyed graph-tail table, not only the first memory-tail address. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and records `graph_direct_safe_span_runs=208/208/max1`, proving graph-tail metadata can now reach foreground span execution. The useful result is still negative for performance: `graph_direct_safe_cursors=0/0/max0` and `graph_direct_safe_candidates=0/0/max0` because all observed graph-tail runs are single-op and filtered out of the multi-op counters. This confirms the current active-tail bridge is exhausted; the next runtime slice should lower hot graph executable spans into durable block/span entries with their own entry points instead of waiting for opportunistic cursor overlap.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-dma-loads-2026-05-04.json`: DMA register halfword reads are now a narrowly direct-safe MMIO load surface. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes the prior `immediate_load_halfword:dma=4128` TLS miss bucket, and shifts the remaining direct-safe TLS IO leaders to stores and non-IO reads: `direct_safe_tls_io=[immediate_store_word:dma=18786, immediate_store_halfword:interrupt=9279, immediate_load_halfword:non_io=5628, immediate_store_halfword:display=1907]`. The top miss offsets are now `0x208`, `0x0D8`, `0x0D4`, and `0x0DC`, which says DMA/interrupt write semantics and runtime fences are the next MMIO problem; the read-only side is mostly no longer the easy win.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-dispstat-load-flush-2026-05-04.json`: DISPSTAT halfword reads at `0x04000004` are now a narrowly direct-safe MMIO load surface with the same forced post-read runtime flush as VCOUNT. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes `0x004` from the leading direct-safe miss offsets, and leaves `direct_safe_miss_io_offsets=[0x208=10496, 0x0D8=6882, 0x0D4=6747, 0x0DC=5552, 0x0C6=640, 0x130=553]`. This is small but confirms the conservative volatile-read pattern is repeatable; the remaining display count is store-side and should wait for a real MMIO write/fence contract.
- `captures/gba-boot-smoke-mario-luigi-condition-failed-direct-safe-miss-2026-05-04.json`: direct-safe ARM memory-plan miss diagnostics now split condition-code failures out from unsupported operations. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and reports `direct_safe_miss_reasons=[unsupported_region=46394, condition_failed=18176]`, with `unsupported_operation` no longer present in the top reason list. This means the remaining large ARM single-data-transfer miss bucket is mostly skipped conditional instructions rather than an obvious memory-surface gap; a future runtime win here should be a condition-failed/no-op tail fast path or block-shape filter, not broader direct-safe load/store proof.
- `captures/gba-boot-smoke-mario-luigi-condition-failed-fast-path-2026-05-04.json`: condition-failed ARM memory-plan cursors now execute as fast skipped instructions in the active-tail path instead of falling through to missing-plan diagnostics and generic execution. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes `condition_failed` from `direct_safe_miss_reasons`, and drops `direct_safe_memory_plan_missing` from the prior `64578` to `46361`. Generic ARM7TDMI execution falls from `661476` to `650322`, while direct-safe instructions rise to `481669`; this is a narrow runtime win that confirms some IR benefits are still blocked by skipped-instruction handling, not only by memory-surface coverage.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-miss-offset-load-store-split-2026-05-04.json`: direct-safe miss diagnostics now split exact IO halfword offsets by load vs store. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress` and confirms the top remaining offsets are overwhelmingly store-side: store `0x208=10480`, `0x0D8=6885`, `0x0D4=6743`, `0x0DC=5141`, `0x0C6=640`, `0x004=487`, versus load `0x130=549`, `0x0DC=418`, and small stragglers. This rules out more read surfaces as the main runtime win; the next MMIO/runtime slice needs a conservative write/fence contract for IME, DMA, display, and post-instruction DMA service, or it should move back to durable graph-span/IR lowering.
- `captures/gba-boot-smoke-mario-luigi-direct-safe-keyinput-load-2026-05-04.json`: KEYINPUT halfword reads at `0x04000130` are now a narrowly direct-safe MMIO load surface. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, removes `0x130` from the leading load-side miss offsets, and leaves `direct_safe_miss_io_offsets_load=[0x0DC=412, 0x200=12, 0x102=7, 0x080=6, 0x082=6, 0x140=5]` while store-side remains dominant (`0x208=10477`, `0x0D8=6879`, `0x0D4=6735`, `0x0DC=5131`). This clears the last obvious read-only MMIO bucket; further runtime movement needs store fences/DMA service or mixed graph-span IR rather than more read-surface widening.
- `captures/gba-boot-smoke-mario-luigi-safe-ime-store-fast-path-2026-05-04.json`: Thumb halfword stores to interrupt-control MMIO now have a narrow active-tail fast path when the write is proven not to leave a serviceable pending IRQ. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, drops `direct_safe_memory_plan_missing` from `46361` to `41841`, cuts the IME store miss offset `0x208` from about `10480` to `5944`, and reduces the `interrupt_irq_delay` store fence bucket from `10509` to `5964`. This is a useful store-side win, but the remaining unsupported-region pressure is still mostly DMA setup/control stores and display-fenced stores, so broader MMIO writes still need a proper fence contract rather than a general IO store surface.
- `captures/gba-boot-smoke-mario-luigi-active-tail-dma-store-fast-path-2026-05-04.json`: active-tail direct execution now has an explicit post-instruction DMA service contract, allowing narrowly proven DMA control/count-control Thumb stores to execute through the active-tail path and then service immediate DMA before batching can continue. A focused regression proves the direct path performs the DMA transfer and matches generic runtime-visible state. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, but the current workload only reports `post_dma_proof=with:2419`, `post_dma_dma_effective=[dma1_count=1,dma2_control=1]`, and still has large DMA store miss pressure (`direct_safe_miss_io=[dma=17284,...]`, `direct_safe_miss_io_offsets_store=[0x0D8=6870,0x0D4=6732,0x0DC=2706,...]`). Treat this as the necessary fence/sequencing contract for future MMIO write lowering, not a meaningful foreground runtime win by itself.
- `captures/gba-boot-smoke-mario-luigi-disabled-dma-setup-store-fast-path-2026-05-04.json`: DMA source/destination/count setup stores now have a narrow active-tail fast path only while the target channel is currently disabled; event-timed enabled channels and broad control writes remain generic. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, raises direct-safe instructions to `490884`, drops generic ARM7TDMI execution to `634904`, cuts `direct_safe_memory_plan_missing` to `36817`, and reduces DMA store fence pressure from the prior `17284` to `12613`. The top DMA setup offsets move too (`0x0D8` from `6870` to `4467`, `0x0D4` from `6732` to `4392`). This is a real but bounded MMIO write win; remaining DMA misses are mostly enabled/event-sensitive setup/control traffic and still need a richer fence/runtime-window model before widening.
- `captures/gba-boot-smoke-mario-luigi-thumb-irq-store-fast-path-2026-05-04.json`: interrupt-control halfword stores now use the safe-IO Thumb active-tail path even when the write arms a serviceable pending IRQ. This relies on the same `memory_view.store` MMIO path as generic execution, which refreshes IRQ entry delay before cycle consumption. A focused regression now proves an IME write that enables a pending IRQ matches generic runtime-visible state while taking the direct path. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, with modest movement from the previous checkpoint: `direct_safe_memory_plan_missing=36510`, `interrupt_irq_delay=5894`, and store offset `0x208=5874`. This removes an over-conservative IRQ gate, but it is not a large runtime win by itself; the remaining store-side pressure is still DMA/display fences and durable span/IR consumption.
- `captures/gba-boot-smoke-mario-luigi-ppu-store-flush-fast-path-2026-05-04.json`: PPU-owned Thumb halfword MMIO stores can now use the safe-IO active-tail path, but they force a runtime flush after the store so display side effects are not carried across a stale runtime window. The actual write still runs through the generic `memory_view.store` / PPU MMIO dispatcher. A focused DISPSTAT regression proves direct/generic state parity and verifies the flush. The three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reduces the display store fence bucket from the prior `1872` to `1254`, and shifts leading display store misses away from `0x000/0x004` toward background/DMA-adjacent offsets. This is another bounded MMIO contract win; bigger runtime gains still need span/IR consumption rather than one register family at a time.
- `captures/gba-boot-smoke-mario-luigi-ppu-block-store-fast-path-2026-05-04.json`: Thumb `STMIA` safe-IO block stores now use the same per-transfer MMIO contract as single safe-IO stores. Each word transfer must be individually admissible as either a DMA safe store or a PPU/raw-register-bank word store, and any PPU-touched block forces a runtime flush after the instruction. A focused PPU `STMIA` regression proves direct/generic state parity and verifies the flush; adjacent disabled/enabled DMA block-store tests still keep their old split. The Mario & Luigi diagnostics smoke reaches `VisibleProgress` and drops `store_multiple_no_pc:io` misses from `7937` to `5174`, with direct-safe execution rising to `492638`. The display fence bucket stays essentially flat (`1262`), so this is a real path-coverage win but not the larger runtime unlock; the next meaningful jump still needs DMA/event-sensitive store handling or durable graph/span IR consumption.
- `captures/gba-boot-smoke-mario-luigi-hot-summary-shape-prewarm-2026-05-04.json`: refinement prewarm now includes the hottest runtime-observed effect-graph summary shapes, not only newly seeded miss windows. For each hot straight-line summary it warms both the summary entry and the first-memory-effect tail when present. A three-second Mario & Luigi diagnostics smoke reaches `VisibleProgress`, reports `hot_summary_shapes` dominated by memory-effect Thumb spans, and moves foreground graph contact from the previous null result to `graph_direct_safe_cursors=1527/4450/max3`, `graph_direct_safe_candidates=1527/4450/max3`, and `graph_direct_safe_span_runs=2693/5510/max3`. This is the first meaningful bridge from the published graph summaries into active-tail runtime execution; the remaining problem is that max graph run length is still tiny, so the next IR win should lower longer hot summary regions or mixed direct-safe/generic graph spans rather than only tail-overlap spans.
