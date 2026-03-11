import argparse
import itertools
import shutil
import subprocess
import time
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
README_PATH = SCRIPT_DIR / "README.md"
AGENTS_PATH = SCRIPT_DIR / "AGENTS.md"

PROMPT_BASE = (
    f"Read {AGENTS_PATH} and {README_PATH}. Use the README as the source of high-level objectives. Follow the "
)

# --- Runbook mapping ---
RUNBOOKS = {
    "execute": "EXECUTION RUNBOOK",
    "controlled-burn": "CONTROLLED BURN RUNBOOK",
    "code-cleanup": "CODE CLEANUP RUNBOOK",
}

# --- Rotating schedule (names must exist in TASKS) ---
DEFAULT_SCHEDULE = [
    "execute", "execute", "execute", "execute",
    "controlled-burn", "execute", "execute", "execute",
    "code-cleanup", "execute", "execute", "execute",
]


def get_schedule_cycle(schedule: list[str]) -> itertools.cycle:
    return itertools.cycle(schedule if schedule else ["execute"])


def build_prompt(task_name: str) -> str:
    runbook = RUNBOOKS.get(task_name, RUNBOOKS["execute"])
    return f"{PROMPT_BASE}{runbook} in {AGENTS_PATH}."


def resolve_codex_launcher() -> str:
    for candidate in ("codex.cmd", "codex.exe", "codex"):
        resolved = shutil.which(candidate)
        if resolved:
            return resolved
    raise RuntimeError(
        "Unable to find Codex CLI executable. Ensure `codex` is installed and available on PATH."
    )


def run_task(task_name: str, dry_run: bool = False) -> int:
    prompt = build_prompt(task_name)
    codex = resolve_codex_launcher()
    cmd = [codex, "exec", "--yolo", prompt]
    print(f"\n==> Running task: {task_name}\nPrompt: {prompt}\n")
    if dry_run:
        return 0
    result = subprocess.run(cmd, cwd=SCRIPT_DIR)
    return result.returncode


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run Codex through runbooks on a repeating schedule."
    )
    parser.add_argument(
        "--schedule",
        default=",".join(DEFAULT_SCHEDULE),
        help="Comma-separated task schedule. Defaults to the built-in rotation.",
    )
    parser.add_argument(
        "--sleep-seconds",
        type=int,
        default=5,
        help="Pause between runs (seconds).",
    )
    parser.add_argument(
        "--max-runs",
        type=int,
        default=0,
        help="Stop after N runs. 0 means run forever.",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print prompts without executing `codex exec`.",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    schedule = [task.strip() for task in args.schedule.split(",") if task.strip()]
    schedule_cycle = get_schedule_cycle(schedule)
    run_count = 0

    while True:
        task_name = next(schedule_cycle)
        rc = run_task(task_name, dry_run=args.dry_run)
        if rc != 0:
            print(f"Task '{task_name}' failed with rc={rc}.")

        run_count += 1
        if args.max_runs > 0 and run_count >= args.max_runs:
            return

        if args.sleep_seconds > 0:
            time.sleep(args.sleep_seconds)


if __name__ == "__main__":
    main()
