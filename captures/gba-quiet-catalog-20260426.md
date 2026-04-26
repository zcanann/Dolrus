# GBA Quiet Visual Catalog - 2026-04-26

Scope:
- Source windows: clean z-start smoke reports for offset 384 after JoyBus service, then offsets 576, 640, 704, 768, 832, 896, 960, 1024, and 1088.
- Total cases reviewed: 640.

Original quiet buckets:
- display-rendered-black-backdrop: 61
- display-forced-blank: 56
- quiet-unknown: 29
- low-power-waiting-for-interrupt: 24
- pending-interrupt-masked: 7

Commonality found:
- Most blank/white reports had already shown multiple distinct nonblank frames before the final frame went quiet.
- With the new `ended-quiet-after-visible-progress` bucket, the same reports project to:
  - ended-quiet-after-visible-progress: 147
  - display-rendered-black-backdrop: 16
  - display-forced-blank: 7
  - quiet-unknown: 4
  - pending-interrupt-masked: 3

Representative 20-second probes:
- Castlevania - Aria of Sorrow (USA): 8s ended black after visible frames; 20s visible-progress.
- Famicom Mini 03 - Ice Climber (Japan): 8s ended black after visible frames; 20s visible-progress.
- Rockman Zero 3 (Japan): 8s ended at PC 0x00000018 after visible frames; 20s visible-progress.
- 2 Games in 1 - SpongeBob SquarePants - Battle for Bikini Bottom + Jimmy Neutron Boy Genius (Europe): 8s ended black after visible frames; 20s visible-progress.
- Super Mario Advance 3 - Yoshi's Island (USA): 8s ended forced white after visible frames; 20s visible-progress.

Actionable survivor:
- Elf - The Movie (Europe) stayed blank for 20 seconds.
- Before the no-BIOS IntrWait rearm fix it ended as `pending-interrupt-masked`, parked in synthetic IntrWait with pending VBlank state.
- After the fix, it runs past that state and now ends as `display-rendered-black-backdrop`.
- This leaves Elf as a real display/boot follow-up rather than an IntrWait wakeup issue.

Artifacts:
- `captures/gba-quiet-catalog-targeted-short-20260426.json`
- `captures/gba-quiet-catalog-targeted-20260426.json`
- `captures/gba-quiet-catalog-actionable-probes-20260426.json`
- `captures/elf-the-movie-z-start-diagnostic-20260426.txt`
- `captures/elf-the-movie-z-start-after-no-bios-rearm-fix-20260426.json`
