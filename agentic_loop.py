import argparse
import itertools
import shutil
import subprocess
import time
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
README_PATH = SCRIPT_DIR / "README.md"
AGENTS_PATH = SCRIPT_DIR / "AGENTS.md"
DEPENDENCY_RULES_PATH = SCRIPT_DIR / "docs" / "architecture" / "dependency-rules.md"
GBA_PORTING_ORDER_PATH = SCRIPT_DIR / "docs" / "architecture" / "gba-porting-order.md"
SESSION_LOGS_DIR = SCRIPT_DIR / "session_logs"
WORKSPACE_PATH = SCRIPT_DIR / "dolrus"
WORKSPACE_CARGO_TOML_PATH = WORKSPACE_PATH / "Cargo.toml"
DEFAULT_VERIFICATION_COMMAND = "cargo test --workspace"

RUNBOOKS = {
    "execute": "EXECUTION RUNBOOK",
    "controlled-burn": "CONTROLLED BURN RUNBOOK",
    "code-cleanup": "CODE CLEANUP RUNBOOK",
}

DEFAULT_SCHEDULE = [
    "execute", "execute", "execute", "execute",
    "controlled-burn", "execute", "execute", "execute",
    "code-cleanup", "execute", "execute", "execute",
]


def get_schedule_cycle(schedule: list[str]) -> itertools.cycle:
    return itertools.cycle(schedule if schedule else ["execute"])


def validate_schedule(schedule: list[str]) -> list[str]:
    unknown_task_names = [task_name for task_name in schedule if task_name not in RUNBOOKS]
    if unknown_task_names:
        unknown_task_names_text = ", ".join(sorted(set(unknown_task_names)))
        raise ValueError(f"Unknown task name(s) in schedule: {unknown_task_names_text}")
    return schedule


def collect_recent_session_logs(limit: int = 2) -> list[Path]:
    if not SESSION_LOGS_DIR.exists():
        return []
    session_log_paths = sorted(
        SESSION_LOGS_DIR.glob("*.txt.txt"),
        key=lambda session_log_path: session_log_path.stat().st_mtime,
        reverse=True,
    )
    return session_log_paths[:limit]


def validate_required_paths() -> None:
    required_paths = [
        README_PATH,
        AGENTS_PATH,
        DEPENDENCY_RULES_PATH,
        GBA_PORTING_ORDER_PATH,
        WORKSPACE_CARGO_TOML_PATH,
    ]
    missing_paths = [path for path in required_paths if not path.exists()]
    if missing_paths:
        missing_paths_text = ", ".join(str(path) for path in missing_paths)
        raise FileNotFoundError(f"Missing required path(s): {missing_paths_text}")


def git_worktree_is_dirty() -> bool | None:
    try:
        result = subprocess.run(
            ["git", "status", "--short"],
            cwd=SCRIPT_DIR,
            capture_output=True,
            check=False,
            text=True,
        )
    except FileNotFoundError:
        return None

    if result.returncode != 0:
        return None
    return bool(result.stdout.strip())


def build_prompt(task_name: str, verification_command: str) -> str:
    runbook = RUNBOOKS[task_name]
    recent_session_logs = collect_recent_session_logs(limit=2)
    session_log_instructions = (
        ", ".join(str(session_log_path) for session_log_path in recent_session_logs)
        if recent_session_logs
        else "no prior session logs exist yet"
    )
    return (
        f"Read {AGENTS_PATH}, {README_PATH}, {DEPENDENCY_RULES_PATH}, and {GBA_PORTING_ORDER_PATH}. "
        f"Use the README as the source of high-level objectives and dependency-rules.md as the placement "
        f"guardrail. Review up to the two most recent session logs: {session_log_instructions}. Follow the "
        f"{runbook} in {AGENTS_PATH}. Determine the highest-leverage next concrete task yourself from repo "
        f"state, the current milestone, the architecture docs, and the recent logs. Prefer implementation, tests, "
        f"or decision-record work that unblocks future porting over meta-work. If the most obvious task is blocked, "
        f"choose the next smallest enabling task instead of stopping, unless doing so would require inventing "
        f"architecture that conflicts with the docs. If you modify Rust code, verify from {WORKSPACE_PATH} "
        f"with `{verification_command}` and report the result. Stop after one coherent unit of work and write a "
        f"session log to {SESSION_LOGS_DIR}/yyyy-mm-dd-HH-MM-SS.txt.txt."
    )


def resolve_codex_launcher() -> str:
    for candidate in ("codex.cmd", "codex.exe", "codex"):
        resolved = shutil.which(candidate)
        if resolved:
            return resolved
    raise RuntimeError(
        "Unable to find Codex CLI executable. Ensure `codex` is installed and available on PATH."
    )


def run_task(task_name: str, verification_command: str, dry_run: bool = False) -> int:
    prompt = build_prompt(task_name, verification_command=verification_command)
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
    parser.add_argument(
        "--verification-command",
        default=DEFAULT_VERIFICATION_COMMAND,
        help="Verification command agents should run after Rust code changes.",
    )
    parser.add_argument(
        "--continue-on-error",
        action="store_true",
        help="Keep rotating after a failed run instead of stopping.",
    )
    parser.add_argument(
        "--allow-dirty",
        action="store_true",
        help="Allow the loop to run even if the Git worktree appears dirty.",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    validate_required_paths()
    schedule = validate_schedule(
        [task.strip() for task in args.schedule.split(",") if task.strip()]
    )
    schedule_cycle = get_schedule_cycle(schedule)
    run_count = 0

    worktree_is_dirty = git_worktree_is_dirty()
    if worktree_is_dirty and not args.allow_dirty:
        raise RuntimeError(
            "Git worktree appears dirty. Re-run with --allow-dirty if that is intentional."
        )

    while True:
        task_name = next(schedule_cycle)
        rc = run_task(
            task_name,
            verification_command=args.verification_command,
            dry_run=args.dry_run,
        )
        if rc != 0:
            print(f"Task '{task_name}' failed with rc={rc}.")
            if not args.continue_on_error:
                raise SystemExit(rc)

        run_count += 1
        if args.max_runs > 0 and run_count >= args.max_runs:
            return

        if args.sleep_seconds > 0:
            time.sleep(args.sleep_seconds)


if __name__ == "__main__":
    main()
