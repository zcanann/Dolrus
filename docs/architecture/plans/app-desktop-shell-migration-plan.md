# App Desktop Shell Migration Plan

Status: migration plan.

Purpose: migrate `app-desktop` from the current `eframe`/`egui`/`winit` shell toward a specialized Dolrus desktop shell without burning the bridge back to the current frontend and without forcing a flag day rewrite.

This plan is intentionally dual-path. The goal is not "replace egui immediately." The goal is:

- keep the current egui shell intact and launchable,
- introduce a host/ui seam so a second shell can be built beside it,
- migrate one responsibility at a time,
- support both shells for a meaningful overlap period.

## Non-Negotiable Constraints

- The current egui path must remain runnable until the replacement shell is owner-approved as the default.
- The replacement path must be able to share desktop state, session state, and docking/layout state wherever practical instead of forking application logic.
- The migration should prefer Windows-first host integration if that keeps the experiment small and fast.
- The project should not replace `winit` or `egui` "as libraries." It should build a Dolrus-specific shell that happens to no longer depend on them on the hot path.
- Every stage should be testable in isolation, even if the replacement shell is still incomplete.

## What We Are Actually Replacing

The expensive part of the current path is not just GPU presentation. The current app pays for:

- full native viewport repaint wakeups on every live GBA frame,
- full egui UI tree execution on each repaint,
- docking shell layout and interaction work,
- text tessellation and painter work,
- framework event-loop overhead in the constantly animating desktop path.

So the replacement target is not "a new viewport widget." It is:

- a custom desktop host,
- a custom retained shell,
- direct ownership of presentation timing,
- dirty-driven redraw rather than whole-shell immediate-mode redraw.

## Keep Both Paths Alive

We should support two desktop shells for a while:

- `EguiDesktopShell`.
- `NativeDesktopShell` or similarly named replacement shell.

Both should sit on top of the same core desktop state and session surfaces.

The replacement shell should not require deleting the egui shell first. The egui shell remains:

- the fallback path,
- the correctness oracle for shell behavior,
- the safety valve if the replacement shell hits a dead end.

## Migration Thesis

The migration should start by splitting "desktop logic" from "desktop host/rendering" rather than starting with rendering code alone.

The right dependency direction is:

- desktop state and session logic do not know about egui,
- shell adapters know how to present and drive that logic,
- one adapter is egui-backed today,
- another adapter can be Win32/custom-renderer-backed tomorrow.

## Phase 1. Introduce Host Seams Without Changing Behavior

Goal: make the current shell an adapter instead of the application itself.

- [x] Replace direct egui repaint ownership in the live GBA session path with a host-facing repaint signal.
- [ ] Remove remaining direct `egui::Context` ownership from desktop state where it is only used as a host callback surface.
- [ ] Identify and isolate the minimum host services that desktop logic actually needs.

The initial host service surface should stay tiny:

- repaint request,
- timing/poll hooks if needed,
- clipboard/file-dialog launching only where unavoidable,
- persistent window/layout load/save boundaries.

Phase 1 done means:

- the desktop core can run without being structurally owned by egui.

## Phase 2. Define an Explicit Desktop Shell Interface

Goal: make both frontends implement one conceptual shell contract.

Introduce a shell-facing contract, likely centered around:

- desktop startup/shutdown,
- host event intake,
- input translation,
- viewport presentation,
- dock layout presentation,
- output/log presentation,
- command dispatch back into desktop state.

This should not be a giant "UI framework interface." It should be a narrow app-level interface for Dolrus-specific shell behavior.

Recommended top-level shape:

- `DesktopShellBackend`.
- `DesktopShellHost`.
- `DesktopShellFrame`.
- `DesktopShellCommand`.

Where practical:

- commands should be small and explicit,
- desktop state remains authoritative,
- shell implementations render from snapshots or narrow queries rather than poking state ad hoc.

Phase 2 done means:

- the egui shell is just one backend implementation.

## Phase 3. Add Backend Selection Without Changing the Default

Goal: support both shells at runtime while keeping egui as the default.

Introduce explicit shell selection, for example:

- `--desktop-shell egui`
- `--desktop-shell native`

or an environment/config toggle if command-line churn is undesirable during bring-up.

Important rule:

- the replacement shell should be launchable before it is complete,
- incomplete features should fail soft or show placeholders,
- backend selection should let us benchmark and dogfood the new path early.

Phase 3 done means:

- both shells can boot side by side from the same application entry.

Current status:

- [x] `app-desktop` supports explicit runtime shell selection.
- [x] `--desktop-shell native`
- [x] `--desktop-shell egui`
- [x] Windows currently defaults to the native shell for iteration.
- [x] `egui` remains the supported fallback path.

## Phase 4. Bring Up a Minimal Native Host

Goal: prove the window/event/backbuffer path without rebuilding the whole desktop shell first.

Recommended minimal native host scope:

- Windows-only first.
- Raw Win32 window creation and message pump.
- One software-presented backbuffer.
- Basic mouse and keyboard input.
- Resize/fullscreen handling sufficient for development.

This stage should not try to replicate docking yet.

Instead, it should prove:

- frame timing under our control,
- backbuffer presentation under our control,
- input/event translation under our control,
- repaint cadence independent from egui.

Phase 4 done means:

- we have a viable non-egui desktop host that can present pixels and accept input.

Current status:

- [x] Windows-only native host bootstraps through raw Win32 window creation and message pumping.
- [x] The host accepts the shared desktop launch options and live GBA session state.
- [x] The host presents a software backbuffer with the shared viewport frame conversion path.
- [x] The host routes basic keyboard input into the active GBA session.
- [x] The host now renders the shared dock layout as native panels with tab switching.
- [x] The host now exposes owner-meaningful shell controls through a native toolbar and panel actions.
- [x] The host now supports native game-library selection, directory traversal, launch, output viewing, and a settings summary without falling back to egui.

## Phase 5. Stand Up a Minimal Native Viewport Shell

Goal: get owner-meaningful value early before full desktop migration.

The first custom shell should only do:

- title bar,
- one viewport panel,
- one small status/output area,
- input routing into the active GBA session.

This is the highest-signal experiment because it directly answers:

- does the custom path actually reduce framework tax,
- does software/backbuffer presentation behave the way we expect,
- does the owner prefer the responsiveness and feel.

Phase 5 done means:

- a live GBA can run in the custom shell without egui on the hot path.

## Phase 6. Migrate the Shell as a Retained UI, Not a General UI Toolkit

Goal: avoid re-creating egui in-house.

The native shell should be a Dolrus-specific retained UI, not a general widget framework.

Prioritized retained surfaces:

- dock tree/layout state,
- tab strips,
- viewport panels,
- game library list,
- output log,
- basic buttons/labels/scroll regions.

Explicit non-goals for the initial migration:

- rich text editing,
- general-purpose dynamic widget composition,
- accessibility parity,
- cross-platform completeness,
- an in-house public UI toolkit.

Phase 6 done means:

- the replacement shell owns the core desktop surfaces without trying to be "our own egui."

## Phase 7. Support Both Backends During Incremental Migration

Goal: move features a few windows at a time while keeping both shells alive.

Suggested migration order:

1. Viewport.
2. Output/log panel.
3. Game library.
4. Title bar / toolbar.
5. Dock tabs and panel layout.
6. Remaining utility panels.

Rules during overlap:

- a feature may exist in native shell only as a placeholder at first,
- egui remains the feature-complete fallback,
- app logic changes should continue to benefit both backends when possible,
- avoid duplicating business logic in backend-specific view code.

Phase 7 done means:

- native shell coverage grows while egui remains the fallback.

Current overlap snapshot:

1. [x] Viewport.
2. [x] Output/log panel.
3. [x] Game library.
4. [ ] Title bar / toolbar parity is partial: native toolbar actions exist, but not the full reference styling or menu model.
5. [x] Dock tabs and panel layout at a practical bring-up level.
6. [ ] Remaining utility panels.

## Phase 8. Flip the Default Only After We Can Back Out Safely

Goal: make the replacement shell the default without burning the bridge.

The default should only flip when:

- the viewport/session path is clearly better,
- core owner-visible windows work,
- startup and launch behavior are stable,
- layout persistence is acceptable,
- fallback to egui still exists for at least a transition period.

Even after flipping:

- keep egui backend available behind a flag until the owner is comfortable deleting it.

Owner-requested deviation:

- The owner explicitly asked to make the native shell launch by default early so iteration can happen on the real path instead of a side branch.
- We are accepting that earlier-than-planned default flip on Windows while still keeping `--desktop-shell egui` as the immediate fallback.
- This does not mean the migration is complete; it only means the experimental path is now the primary dogfooding path.

## First Concrete Enabling Tasks

These are the best next tasks from current repo state:

1. Continue removing direct `egui::Context` ownership from desktop/session state.
2. Define a small desktop host service surface instead of ad hoc egui reach-through.
3. Add explicit shell backend selection in `app-desktop`.
4. Stand up a tiny Windows-only native host that can open a window and present a software backbuffer.
5. Plug the live GBA viewport into that host before attempting docking.

Current completion snapshot:

1. [x] Continue removing direct `egui::Context` ownership from desktop/session state.
2. [ ] Define a slightly broader desktop host service surface instead of ad hoc repaint-only adaptation.
3. [x] Add explicit shell backend selection in `app-desktop`.
4. [x] Stand up a tiny Windows-only native host that can open a window and present a software backbuffer.
5. [x] Plug the live GBA viewport into that host before attempting docking.

## Success Criteria

The migration is working if:

- the native shell can run a live GBA viewport with materially lower shell overhead,
- the egui shell still launches and serves as fallback,
- we can migrate windows one at a time,
- and no one is forced into a one-way rewrite until the replacement has earned it.
