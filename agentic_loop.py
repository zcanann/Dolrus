import argparse
import itertools
import shutil
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent
README_RELATIVE_PATH = Path("README.md")
AGENTS_RELATIVE_PATH = Path("AGENTS.md")
DEPENDENCY_RULES_RELATIVE_PATH = Path("docs") / "architecture" / "dependency-rules.md"
GBA_PORTING_ORDER_RELATIVE_PATH = Path("docs") / "architecture" / "gba-porting-order.md"
WORKSPACE_RELATIVE_PATH = Path("dolrus")
WORKSPACE_CARGO_TOML_RELATIVE_PATH = WORKSPACE_RELATIVE_PATH / "Cargo.toml"
SESSION_LOGS_RELATIVE_PATH = Path("session_logs")
DEFAULT_VERIFICATION_COMMAND = "cargo test --workspace"
DEFAULT_WORKTREES_ROOT = SCRIPT_DIR / ".agent_worktrees"
DEFAULT_WORKTREE_BRANCH_PREFIX = "agent-loop"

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


@dataclass(frozen=True)
class LaneConfig:
    name: str
    repo_root: Path
    session_logs_dir: Path
    branch_name: str | None = None


def get_schedule_cycle(schedule: list[str]) -> itertools.cycle:
    return itertools.cycle(schedule if schedule else ["execute"])


def validate_schedule(schedule: list[str]) -> list[str]:
    unknown_task_names = [task_name for task_name in schedule if task_name not in RUNBOOKS]
    if unknown_task_names:
        unknown_task_names_text = ", ".join(sorted(set(unknown_task_names)))
        raise ValueError(f"Unknown task name(s) in schedule: {unknown_task_names_text}")
    return schedule


def build_lane_focus_instruction(lane_name: str) -> str:
    normalized_lane_name = lane_name.lower()
    if normalized_lane_name == "main":
        return (
            "Lane focus: prioritize the current main milestone end to end. That includes GBA "
            "bring-up, visible output, launchability, browse/open usability, multi-device or "
            "cross-device orchestration, session plumbing, apps, and any shared infrastructure that is "
            "the smallest real unblocker for owner-visible progress. Another agent may be working on GC/Wii "
            "simultaneously, so avoid touching those specific internals unless blocked, and instead work on milestones."
        )

    if "gba" in normalized_lane_name:
        return (
            "Lane focus: prioritize GBA and shared plumbing that directly unblocks GBA "
            "bring-up, bootability, visible output, input, link behavior, or owner-visible "
            "launchability. Avoid opening work outside GBA unless the smallest real "
            "shared infrastructure. Otherwise, assume that it will be picked up by the agent working on milestones."
        )

    if any(keyword in normalized_lane_name for keyword in ("gc", "wii", "gekko", "broadway")):
        return (
            "Lane focus: prioritize GameCube/Wii and shared PowerPC/session/plumbing work that "
            "directly unblocks GameCube or Wii bring-up. This lane is intentionally reserved for "
            "GameCube/Wii-side progress even while other lanes continue the main milestones. "
            "Avoid opening work outside GC/Wii unless the smallest real unblocker clearly lives in "
            "shared infrastructure. Otherwise, assume that it will be picked up by the agent working on milestones."
        )

    return (
        f"Lane focus: stay coherent with the `{lane_name}` lane name, prefer owner-visible "
        "progress inside that lane, and avoid duplicating work from other active lanes unless "
        "the work is clearly shared infrastructure."
    )


def build_lane_branch_name(lane_name: str, branch_prefix: str) -> str:
    sanitized_lane_name = lane_name.strip().replace("\\", "-").replace("/", "-").replace(" ", "-")
    if not sanitized_lane_name:
        raise ValueError("Lane names may not be empty.")
    return f"{branch_prefix}/{sanitized_lane_name}"


def resolve_repo_path(repo_root: Path, relative_path: Path) -> Path:
    return repo_root / relative_path


def collect_recent_session_logs(session_logs_dir: Path, limit: int = 2) -> list[Path]:
    if not session_logs_dir.exists():
        return []
    session_log_paths = sorted(
        session_logs_dir.glob("*.txt.txt"),
        key=lambda session_log_path: session_log_path.stat().st_mtime,
        reverse=True,
    )
    return session_log_paths[:limit]


def validate_required_paths(repo_root: Path) -> None:
    required_paths = [
        resolve_repo_path(repo_root, README_RELATIVE_PATH),
        resolve_repo_path(repo_root, AGENTS_RELATIVE_PATH),
        resolve_repo_path(repo_root, DEPENDENCY_RULES_RELATIVE_PATH),
        resolve_repo_path(repo_root, GBA_PORTING_ORDER_RELATIVE_PATH),
        resolve_repo_path(repo_root, WORKSPACE_CARGO_TOML_RELATIVE_PATH),
    ]
    missing_paths = [path for path in required_paths if not path.exists()]
    if missing_paths:
        missing_paths_text = ", ".join(str(path) for path in missing_paths)
        raise FileNotFoundError(f"Missing required path(s): {missing_paths_text}")


def git_local_branch_exists(branch_name: str) -> bool:
    result = subprocess.run(
        ["git", "show-ref", "--verify", "--quiet", f"refs/heads/{branch_name}"],
        cwd=SCRIPT_DIR,
        capture_output=True,
        check=False,
        text=True,
    )
    return result.returncode == 0


def ensure_worktree(lane: LaneConfig, base_branch: str) -> None:
    if lane.repo_root == SCRIPT_DIR:
        lane.session_logs_dir.mkdir(parents=True, exist_ok=True)
        validate_required_paths(lane.repo_root)
        return

    if lane.repo_root.exists():
        validate_required_paths(lane.repo_root)
        lane.session_logs_dir.mkdir(parents=True, exist_ok=True)
        return

    lane.repo_root.parent.mkdir(parents=True, exist_ok=True)

    if lane.branch_name is None:
        raise ValueError(f"Dedicated worktree lane `{lane.name}` is missing a branch name.")

    if git_local_branch_exists(lane.branch_name):
        worktree_command = ["git", "worktree", "add", str(lane.repo_root), lane.branch_name]
    else:
        worktree_command = [
            "git",
            "worktree",
            "add",
            "-b",
            lane.branch_name,
            str(lane.repo_root),
            base_branch,
        ]

    subprocess.run(worktree_command, cwd=SCRIPT_DIR, check=True)
    lane.session_logs_dir.mkdir(parents=True, exist_ok=True)
    validate_required_paths(lane.repo_root)


def build_prompt(lane: LaneConfig, task_name: str, verification_command: str) -> str:
    runbook = RUNBOOKS[task_name]
    readme_path = resolve_repo_path(lane.repo_root, README_RELATIVE_PATH)
    agents_path = resolve_repo_path(lane.repo_root, AGENTS_RELATIVE_PATH)
    dependency_rules_path = resolve_repo_path(lane.repo_root, DEPENDENCY_RULES_RELATIVE_PATH)
    gba_porting_order_path = resolve_repo_path(lane.repo_root, GBA_PORTING_ORDER_RELATIVE_PATH)
    workspace_path = resolve_repo_path(lane.repo_root, WORKSPACE_RELATIVE_PATH)
    normalized_lane_name = lane.name.lower()
    should_read_gba_porting_order = (
        normalized_lane_name == "main"
        or "gba" in normalized_lane_name
        or lane.branch_name is None
    )
    prompt_read_paths = [
        str(agents_path),
        str(readme_path),
        str(dependency_rules_path),
    ]
    if should_read_gba_porting_order:
        prompt_read_paths.append(str(gba_porting_order_path))
    recent_session_logs = collect_recent_session_logs(lane.session_logs_dir, limit=2)
    session_log_instructions = (
        ", ".join(str(session_log_path) for session_log_path in recent_session_logs)
        if recent_session_logs
        else f"no prior session logs exist yet in {lane.session_logs_dir}"
    )
    lane_focus_instruction = build_lane_focus_instruction(lane.name)
    lane_git_instruction = (
        f"You are operating from the dedicated `{lane.branch_name}` worktree lane at "
        f"{lane.repo_root}. Assume other lanes may land changes in parallel. Before pushing, "
        "pull the latest `master`, integrate it cleanly without force-pushing, and then push your "
        "current lane tip back to `master`."
        if lane.branch_name
        else (
            "You are operating in the primary repo checkout. Keep coherent carry-forward work when "
            "it matches the recent logs, and do not overwrite unrelated changes."
        )
    )
    return (
        f"Read {', '.join(prompt_read_paths)}. "
        f"Use the README as the source of high-level objectives and dependency-rules.md as the placement "
        f"guardrail. Review up to the two most recent lane session logs: {session_log_instructions}. "
        f"Follow the {runbook} in {agents_path}. {lane_focus_instruction} {lane_git_instruction} "
        f"Determine the highest-leverage next concrete task yourself from repo state, the current milestone, "
        f"the architecture docs, and the recent logs. Prefer implementation, tests, or decision-record work "
        f"that unblocks future porting over meta-work. If the most obvious task is blocked, choose the next "
        f"smallest enabling task instead of stopping, unless doing so would require inventing architecture "
        f"that conflicts with the docs. If you modify Rust code, verify from {workspace_path} with "
        f"`{verification_command}` and report the result. Stop after one coherent unit of work and write a "
        f"session log to {lane.session_logs_dir}/yyyy-mm-dd-HH-MM-SS.txt.txt."
    )


def resolve_codex_launcher() -> str:
    for candidate in ("codex.cmd", "codex.exe", "codex"):
        resolved = shutil.which(candidate)
        if resolved:
            return resolved
    raise RuntimeError(
        "Unable to find Codex CLI executable. Ensure `codex` is installed and available on PATH."
    )


def parse_worktree_arg(
    raw_worktree_arg: str,
    worktrees_root: Path,
    branch_prefix: str,
) -> LaneConfig:
    lane_name, separator, raw_path = raw_worktree_arg.partition("=")
    normalized_lane_name = lane_name.strip()
    if not normalized_lane_name:
        raise ValueError(f"Invalid --worktree value `{raw_worktree_arg}`.")

    repo_root = (
        Path(raw_path).expanduser()
        if separator
        else worktrees_root / normalized_lane_name
    )
    if not repo_root.is_absolute():
        repo_root = (SCRIPT_DIR / repo_root).resolve()

    return LaneConfig(
        name=normalized_lane_name,
        repo_root=repo_root,
        session_logs_dir=repo_root / SESSION_LOGS_RELATIVE_PATH / normalized_lane_name,
        branch_name=build_lane_branch_name(normalized_lane_name, branch_prefix),
    )


def build_lane_configs(args: argparse.Namespace) -> list[LaneConfig]:
    main_lane = LaneConfig(
        name="main",
        repo_root=SCRIPT_DIR,
        session_logs_dir=SCRIPT_DIR / SESSION_LOGS_RELATIVE_PATH,
        branch_name=None,
    )
    if not args.worktree:
        return [main_lane]

    lane_configs = [
        parse_worktree_arg(
            raw_worktree_arg=raw_worktree_arg,
            worktrees_root=args.worktrees_root,
            branch_prefix=args.worktree_branch_prefix,
        )
        for raw_worktree_arg in args.worktree
    ]
    if all(lane.name.lower() != "main" for lane in lane_configs):
        lane_configs.insert(0, main_lane)

    lane_names = [lane.name for lane in lane_configs]
    if len(set(lane_names)) != len(lane_names):
        raise ValueError(f"Duplicate lane names are not allowed: {', '.join(lane_names)}")

    lane_paths = [lane.repo_root for lane in lane_configs]
    if len(set(lane_paths)) != len(lane_paths):
        lane_paths_text = ", ".join(str(lane_path) for lane_path in lane_paths)
        raise ValueError(f"Duplicate worktree paths are not allowed: {lane_paths_text}")

    return lane_configs


def launch_task_batch(
    lanes: list[LaneConfig],
    schedule_cycles: dict[str, itertools.cycle],
    verification_command: str,
    codex: str,
    dry_run: bool = False,
) -> list[tuple[LaneConfig, str, int]]:
    launched_processes: list[tuple[LaneConfig, str, subprocess.Popen[str]]] = []
    dry_run_results: list[tuple[LaneConfig, str, int]] = []

    for lane in lanes:
        task_name = next(schedule_cycles[lane.name])
        prompt = build_prompt(lane, task_name, verification_command=verification_command)
        command = [codex, "exec", "--yolo", "-C", str(lane.repo_root), prompt]
        print(
            f"\n==> Running lane: {lane.name}\n"
            f"Repo: {lane.repo_root}\n"
            f"Task: {task_name}\n"
            f"Prompt: {prompt}\n"
        )
        if dry_run:
            dry_run_results.append((lane, task_name, 0))
            continue

        launched_processes.append(
            (
                lane,
                task_name,
                subprocess.Popen(command, cwd=SCRIPT_DIR, text=True),
            )
        )

    if dry_run:
        return dry_run_results

    completed_results: list[tuple[LaneConfig, str, int]] = []
    for lane, task_name, process in launched_processes:
        completed_results.append((lane, task_name, process.wait()))
    return completed_results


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
        "--worktree",
        action="append",
        default=[],
        help=(
            "Add a named dedicated git worktree lane alongside the default `main` lane. Pass NAME "
            f"to use `{DEFAULT_WORKTREES_ROOT}\\NAME`, or NAME=PATH to set an explicit path. "
            "Repeat to launch multiple side lanes in parallel."
        ),
    )
    parser.add_argument(
        "--worktrees-root",
        type=Path,
        default=DEFAULT_WORKTREES_ROOT,
        help="Parent directory used when --worktree is passed without an explicit path.",
    )
    parser.add_argument(
        "--worktree-base-branch",
        default="master",
        help="Base branch used when creating a dedicated worktree lane.",
    )
    parser.add_argument(
        "--worktree-branch-prefix",
        default=DEFAULT_WORKTREE_BRANCH_PREFIX,
        help="Prefix used when creating lane branches for dedicated worktrees.",
    )
    parser.add_argument(
        "--sleep-seconds",
        type=int,
        default=5,
        help="Pause between schedule rounds (seconds).",
    )
    parser.add_argument(
        "--max-runs",
        type=int,
        default=0,
        help="Stop after N schedule rounds. 0 means run forever.",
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
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    args.worktrees_root = args.worktrees_root.expanduser()
    if not args.worktrees_root.is_absolute():
        args.worktrees_root = (SCRIPT_DIR / args.worktrees_root).resolve()

    schedule = validate_schedule(
        [task.strip() for task in args.schedule.split(",") if task.strip()]
    )
    lanes = build_lane_configs(args)
    schedule_cycles = {lane.name: get_schedule_cycle(schedule) for lane in lanes}

    for lane in lanes:
        ensure_worktree(lane, base_branch=args.worktree_base_branch)

    codex = resolve_codex_launcher()
    run_count = 0

    while True:
        batch_results = launch_task_batch(
            lanes=lanes,
            schedule_cycles=schedule_cycles,
            verification_command=args.verification_command,
            codex=codex,
            dry_run=args.dry_run,
        )

        for lane, task_name, rc in batch_results:
            if rc != 0:
                print(f"Lane '{lane.name}' task '{task_name}' failed with rc={rc}.")
                if not args.continue_on_error:
                    raise SystemExit(rc)

        run_count += 1
        if args.max_runs > 0 and run_count >= args.max_runs:
            return

        if args.sleep_seconds > 0:
            time.sleep(args.sleep_seconds)


if __name__ == "__main__":
    main()
