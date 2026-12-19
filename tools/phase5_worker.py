
"""Repo-confined OpenRouter worker for gradual Wine DLL porting."""

from __future__ import annotations

import fcntl
import json
import os
import re
import shutil
import subprocess
import sys
import time
import uuid
from pathlib import Path, PurePosixPath
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
STATE_DIR = ROOT / "target/phase5-agent"
TMP_DIR = STATE_DIR / "tmp"
STATE_FILE = STATE_DIR / "state.json"
LOG_FILE = STATE_DIR / "worker.log"
LOCK_FILE = STATE_DIR / "worker.lock"
MODEL = "deepseek/deepseek-v4.1-flash"
ENDPOINT = "https://openrouter.ai/api/v1/chat/completions"
MAX_REQUESTS = 1200
MAX_COST_USD = 10.0
MAX_RUNTIME_SECONDS = 14 * 24 * 60 * 60
MAX_TOKENS = 5000
MAX_CONTEXT_CHARS = 100_000

SYSTEM = """You are an autonomous implementation agent continuing Phase 5 of this repository, a Wine-to-Rust port. Work on exactly one DLL at a time, starting with the existing partial `version.dll` crate (`crates/mpf-version`); finish its missing behavior against the original Wine source and tests in `target/wine/dlls/version` and relevant `target/wine/dlls/kernelbase` code before moving to the next DLL. The source under `target/wine` is the read-only runtime/behavior oracle; do not modify it. Consult `ROADMAP.md`, `coverage/mapping.txt`, existing crate conventions, and upstream tests. Port behavior, add source-seeded conformance tests, and add/run live Wine oracle cases where feasible. Do not claim parity without evidence. Commit each coherent completed step, and commit only your own explicitly named files. Never push. Do not alter `.wtest`, `.git`, `.venv`, or unrelated user files. All newly generated/oracle artifacts belong under `target/`; never write outside this repository. Keep changes small and run the narrowest relevant formatting, test, and live-oracle checks before commits. Continue working in focused steps; if a local blocker cannot be resolved with repository evidence, stop and record a concise blocking reason in the worker log. The available tools are the only permitted execution surface: no arbitrary shell, network, package install, or external write operations."""

TOOLS: list[dict[str, Any]] = [
    {"type": "function", "function": {"name": "repo_list", "description": "List files and directories under a repository-relative path.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "repo_read", "description": "Read a UTF-8 repository file, optionally by 1-based line range. The original Wine sources under target/wine are readable as oracle inputs.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "start_line": {"type": "integer", "minimum": 1}, "end_line": {"type": "integer", "minimum": 1}}, "required": ["path"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "repo_search", "description": "Regex-search repository files, optionally restricting to a repository-relative subtree. Wine source under target/wine is searchable read-only.", "parameters": {"type": "object", "properties": {"pattern": {"type": "string"}, "path": {"type": "string"}}, "required": ["pattern"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "repo_edit", "description": "Apply exact unique text replacements to an existing UTF-8 file. Writes are limited to tracked project areas; target/wine and target artifacts cannot be edited.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "edits": {"type": "array", "items": {"type": "object", "properties": {"old_text": {"type": "string"}, "new_text": {"type": "string"}}, "required": ["old_text", "new_text"], "additionalProperties": False}, "minItems": 1}}, "required": ["path", "edits"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "repo_create", "description": "Create a new UTF-8 source, test, or documentation file. Never overwrites an existing file.", "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "content": {"type": "string"}}, "required": ["path", "content"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "run_check", "description": "Run a fixed Cargo check/test/format/clippy command inside bwrap with networking disabled, repository sources read-only, target writable, and target/wine read-only. For an upstream Wine oracle, select ignored=true on a test target that invokes installed Wine.", "parameters": {"type": "object", "properties": {"kind": {"type": "string", "enum": ["test", "live_test", "check", "clippy", "fmt"]}, "package": {"type": "string"}, "test_target": {"type": "string"}}, "required": ["kind"], "additionalProperties": False}}},
    {"type": "function", "function": {"name": "git_status", "description": "Show current worktree and staged status; does not change Git state.", "parameters": {"type": "object", "properties": {}, "additionalProperties": False}}},
    {"type": "function", "function": {"name": "git_diff", "description": "Show unstaged and staged diffs; does not change Git state.", "parameters": {"type": "object", "properties": {}, "additionalProperties": False}}},
    {"type": "function", "function": {"name": "git_log", "description": "Show the latest repository commits; does not change Git state.", "parameters": {"type": "object", "properties": {}, "additionalProperties": False}}},
    {"type": "function", "function": {"name": "commit_files", "description": "Commit only the explicitly named safe project files, after verifying there are no other worktree changes beyond the launch-time protected user files. Push is not available.", "parameters": {"type": "object", "properties": {"paths": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 16}, "message": {"type": "string", "minLength": 5, "maxLength": 120}}, "required": ["paths", "message"], "additionalProperties": False}}},
]


def _log(message: str) -> None:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    clean = str(message).replace(os.environ.get("OPENROUTER_API_KEY", "\0"), "[REDACTED]")
    with LOG_FILE.open("a", encoding="utf-8") as stream:
        stream.write(f"{time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())} {clean[:2000]}\n")


def _safe_env() -> dict[str, str]:
    keep = {"PATH", "HOME", "USER", "LOGNAME", "LANG", "LC_ALL", "LC_CTYPE", "TERM", "TMPDIR"}
    env = {key: value for key, value in os.environ.items() if key in keep or key.startswith("LC_")}
    env["CARGO_TARGET_DIR"] = "target/phase5-agent/test-target"
    env["CARGO_NET_OFFLINE"] = "true"
    env["CARGO_INCREMENTAL"] = "0"
    env["WINEDEBUG"] = "-all"
    env["WINEPREFIX"] = str(STATE_DIR / "wine-prefix")
    env["WINEARCH"] = "win64"
    return env


def _path(raw: str, *, writing: bool = False) -> Path:
    if not isinstance(raw, str) or not raw or "\x00" in raw:
        raise ValueError("path must be a non-empty repository-relative string")
    posix = PurePosixPath(raw)
    if posix.is_absolute() or any(part in (".", "..") for part in posix.parts):
        raise ValueError("absolute and traversal paths are not allowed")
    path = ROOT.joinpath(*posix.parts)
    resolved = path.resolve(strict=False)
    if not resolved.is_relative_to(ROOT):
        raise ValueError("path escapes repository root")
    cursor = ROOT
    for part in posix.parts:
        cursor = cursor / part
        if cursor.is_symlink():
            raise ValueError("symlink paths are not allowed")
    parts = posix.parts
    sensitive_names = {".git", ".venv", ".wtest", ".netrc", "id_rsa", "id_ed25519"}
    if any(part in sensitive_names or part.startswith((".env", "secret", "credential")) or part.endswith((".pem", ".key")) for part in parts):
        raise ValueError("protected path")
    if writing and raw in {"tools/phase5_worker.py", "tools/test_phase5_worker.py"}:
        raise ValueError("the worker safety boundary cannot modify its own code")
    if writing:
        if not parts or parts[0] not in {"crates", "coverage", "tools", "xtask"} and raw not in {"ROADMAP.md", "README.md", "ARCHITECTURE.md", "COMPARE.md"}:
            raise ValueError("writes are limited to source, coverage, tools, and project docs")
        if parts[0] == "target":
            raise ValueError("target is reserved for the Wine oracle and generated artifacts")
    return path


def _read_text(path: Path) -> str:
    if not path.is_file() or path.stat().st_size > 2_000_000:
        raise ValueError("file is missing or exceeds the 2 MiB read limit")
    return path.read_text(encoding="utf-8")


def _repo_list(args: dict[str, Any]) -> str:
    path = _path(args.get("path", "."))
    if not path.is_dir():
        raise ValueError("not a directory")
    entries = []
    for item in sorted(path.iterdir(), key=lambda p: (not p.is_dir(), p.name.lower()))[:150]:
        rel = item.relative_to(ROOT).as_posix()
        if rel in {".git", ".venv"} or rel.startswith(("target/debug", "target/phase5-agent/test-target")):
            continue
        entries.append(("dir  " if item.is_dir() else "file ") + rel)
    return "\n".join(entries) or "(empty)"


def _repo_read(args: dict[str, Any]) -> str:
    path = _path(args["path"])
    content = _read_text(path)
    lines = content.splitlines()
    start = args.get("start_line", 1)
    end = args.get("end_line", len(lines))
    if start > end:
        raise ValueError("start_line must not exceed end_line")
    selected = lines[start - 1 : end]
    result = "\n".join(f"{i + start:6}\t{line}" for i, line in enumerate(selected))
    return result[:30_000] + ("\n[truncated]" if len(result) > 30_000 else "")


def _repo_search(args: dict[str, Any]) -> str:
    pattern = args["pattern"]
    if len(pattern) > 300:
        raise ValueError("search pattern exceeds 300 characters")
    regex = re.compile(pattern, re.IGNORECASE)
    base = _path(args.get("path", "."))
    if not base.exists():
        raise ValueError("search path does not exist")
    files = [base] if base.is_file() else base.rglob("*")
    matches: list[str] = []
    examined = 0
    for file in files:
        if len(matches) >= 100 or examined >= 5000:
            break
        if not file.is_file() or file.is_symlink():
            continue
        rel = file.relative_to(ROOT).as_posix()
        parts = PurePosixPath(rel).parts
        if any(part in {".git", ".venv", ".wtest", ".netrc", "id_rsa", "id_ed25519"} or part.startswith((".env", "secret", "credential")) or part.endswith((".pem", ".key")) for part in parts):
            continue
        if rel.startswith(("target/debug/", "target/phase5-agent/", "target/test-artifacts/")):
            continue
        if file.stat().st_size > 1_000_000:
            continue
        examined += 1
        try:
            for line_no, line in enumerate(file.read_text(encoding="utf-8").splitlines(), 1):
                if regex.search(line):
                    matches.append(f"{rel}:{line_no}:{line[:500]}")
                    if len(matches) >= 100:
                        break
        except (UnicodeDecodeError, OSError):
            continue
    return "\n".join(matches) or f"No matches (searched {examined} files)."


def _repo_edit(args: dict[str, Any], protected: set[str]) -> str:
    path = _path(args["path"], writing=True)
    relative = path.relative_to(ROOT).as_posix()
    if relative in protected:
        raise ValueError(f"refusing to edit a path already dirty at worker start: {relative}")
    text = _read_text(path)
    for edit in args["edits"]:
        old = edit["old_text"]
        if not old:
            raise ValueError("old_text cannot be empty")
        count = text.count(old)
        if count != 1:
            raise ValueError(f"expected exactly one match for edit, found {count}")
        text = text.replace(old, edit["new_text"], 1)
    path.write_text(text, encoding="utf-8", newline="")
    return f"Updated {path.relative_to(ROOT).as_posix()} ({len(args['edits'])} replacement(s))."


def _repo_create(args: dict[str, Any], protected: set[str]) -> str:
    path = _path(args["path"], writing=True)
    relative = path.relative_to(ROOT).as_posix()
    if relative in protected:
        raise ValueError(f"refusing to create over a path dirty at worker start: {relative}")
    if path.exists():
        raise ValueError("file already exists; use repo_edit instead")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(args["content"], encoding="utf-8", newline="")
    return f"Created {path.relative_to(ROOT).as_posix()}."


def _run_git(arguments: list[str], timeout: int = 30) -> str:
    result = subprocess.run(
        ["git", "--no-optional-locks", *arguments], cwd=ROOT, env=_safe_env(),
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, timeout=timeout, check=False,
    )
    output = result.stdout[-25_000:]
    if result.returncode:
        raise RuntimeError(f"git exited {result.returncode}: {output}")
    return output.strip()


def _status_paths() -> set[str]:
    result = subprocess.run(
        ["git", "--no-optional-locks", "status", "--porcelain=v1", "--untracked-files=all", "-z"], cwd=ROOT,
        env=_safe_env(), capture_output=True, check=True,
    )
    fields = result.stdout.decode("utf-8", "surrogateescape").split("\0")
    paths: set[str] = set()
    i = 0
    while i < len(fields) and fields[i]:
        item = fields[i]
        name = item[3:]
        paths.add(name)
        if item[:2].strip() in {"R", "C"}:
            i += 1
            if i < len(fields):
                paths.add(fields[i])
        i += 1
    return paths


def _commit_files(args: dict[str, Any], protected: set[str]) -> str:
    raw_paths = args["paths"]
    if len(set(raw_paths)) != len(raw_paths):
        raise ValueError("duplicate paths in commit request")
    paths = [_path(raw, writing=True) for raw in raw_paths]
    relative = [path.relative_to(ROOT).as_posix() for path in paths]
    if any(not path.is_file() for path in paths):
        raise ValueError("all commit paths must be existing files")
    existing_user_changes = set(relative) & protected
    if existing_user_changes:
        raise ValueError(f"refusing to commit paths already dirty at worker start: {sorted(existing_user_changes)}")
    current = _status_paths()
    unexpected = current - set(relative) - protected
    if unexpected:
        raise ValueError(f"refusing commit; unapproved worktree paths exist: {sorted(unexpected)}")
    staged = _run_git(["diff", "--cached", "--name-only"])
    if staged:
        staged_paths = set(staged.splitlines())
        if not staged_paths.issubset(set(relative)):
            raise ValueError(f"refusing commit; pre-existing staged files: {sorted(staged_paths - set(relative))}")
    _run_git(["add", "--", *relative])
    staged_now = _run_git(["diff", "--cached", "--name-only"])
    staged_paths = set(staged_now.splitlines()) if staged_now else set()
    if not staged_paths or not staged_paths.issubset(set(relative)):
        raise ValueError("refusing commit; staged paths are empty or include unrequested files")
    msg = args["message"].strip()
    result = subprocess.run(
        ["git", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", "commit", "--only", "-m", msg, "--", *relative], cwd=ROOT,
        env={**_safe_env(), "GIT_EDITOR": "true"}, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=90, check=False,
    )
    if result.returncode:
        raise RuntimeError(f"git commit exited {result.returncode}: {result.stdout[-8000:]}")
    return result.stdout.strip()


def _run_check(args: dict[str, Any]) -> str:
    kind = args["kind"]
    package = args.get("package", "mpf-version")
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,80}", package):
        raise ValueError("invalid Cargo package name")
    if kind == "fmt":
        command = ["cargo", "fmt", "--all", "--", "--check"]
    elif kind in {"test", "live_test"}:
        if kind == "test":
            command = ["cargo", "test", "-p", package, "--locked", "--offline"]
        else:
            test_target = args.get("test_target", "")
            if not re.fullmatch(r"[A-Za-z0-9_-]{1,100}", test_target):
                raise ValueError("live_test requires a valid Rust test target name")
            crate_dir = ROOT / "crates" / package
            test_file = crate_dir / "tests" / f"{test_target}.rs"
            if not test_file.is_file() or "#[ignore" not in test_file.read_text(encoding="utf-8"):
                raise ValueError("live_test target must be an existing ignored integration test")
            command = ["cargo", "test", "-p", package, "--test", test_target, "--locked", "--offline", "--", "--ignored", "--nocapture"]
    elif kind == "check":
        command = ["cargo", "check", "-p", package, "--locked", "--offline"]
    elif kind == "clippy":
        command = ["cargo", "clippy", "-p", package, "--all-targets", "--locked", "--offline", "--", "-D", "warnings"]
    else:
        raise ValueError("unknown check kind")

    bwrap = shutil.which("bwrap")
    if not bwrap:
        raise RuntimeError("bwrap is required for sandboxed builds/tests")
    wine = ROOT / "target/wine"
    if not wine.is_dir():
        raise RuntimeError("target/wine oracle source is missing")
    sandbox = [
        bwrap, "--ro-bind", "/", "/", "--bind", str(ROOT / "target"), str(ROOT / "target"),
        "--ro-bind", str(wine), str(wine), "--unshare-net", "--proc", "/proc", "--dev", "/dev",
        "--die-with-parent", "--chdir", str(ROOT), "--", *command,
    ]
    try:
        result = subprocess.run(
            sandbox, cwd=ROOT, env=_safe_env(), stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
            timeout=900 if kind == "live_test" else 600, check=False,
        )
    except subprocess.TimeoutExpired as exc:
        partial = exc.stdout or ""
        if isinstance(partial, bytes):
            partial = partial.decode("utf-8", "replace")
        raise RuntimeError(f"check timed out; partial output:\n{partial[-12000:]}") from None
    output = result.stdout[-24_000:]
    if result.returncode:
        raise RuntimeError(f"command exited {result.returncode}: {' '.join(command)}\n{output}")
    return f"PASS: {' '.join(command)}\n{output}"


def _tool(name: str, arguments: str, protected: set[str]) -> str:
    args = json.loads(arguments or "{}")
    handlers = {
        "repo_list": _repo_list,
        "repo_read": _repo_read,
        "repo_search": _repo_search,
        "repo_edit": lambda a: _repo_edit(a, protected),
        "repo_create": lambda a: _repo_create(a, protected),
        "run_check": _run_check,
        "git_status": lambda _: _run_git(["status", "--short", "--branch"]),
        "git_diff": lambda _: _run_git(["diff", "--"])+"\n--- staged ---\n"+_run_git(["diff", "--cached", "--"]),
        "git_log": lambda _: _run_git(["--no-pager", "log", "-8", "--oneline"]),
        "commit_files": lambda a: _commit_files(a, protected),
    }
    if name not in handlers:
        raise ValueError(f"unsupported tool: {name}")
    output = handlers[name](args)
    return str(output)[:30_000]


def _curl_request(payload: dict[str, Any], api_key: str) -> dict[str, Any]:
    TMP_DIR.mkdir(parents=True, exist_ok=True)
    request_file = TMP_DIR / f"request-{uuid.uuid4().hex}.json"
    request_file.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
    request_file.chmod(0o600)
    escaped = api_key.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "")
    config = f'header = "Authorization: Bearer {escaped}"\n'
    env = _safe_env()
    try:
        result = subprocess.run(
            ["curl", "--disable", "--silent", "--show-error", "--fail-with-body", "--max-time", "120", "--max-redirs", "0", "--proto", "=https", "--config", "-", "--header", "Content-Type: application/json", "--data-binary", f"@{request_file}", ENDPOINT],
            cwd=ROOT, env=env, input=config, capture_output=True,
            text=True, timeout=130, check=False,
        )
        if result.returncode:
            detail = result.stderr[-1200:] or result.stdout[-1200:]
            raise RuntimeError(f"OpenRouter curl failed ({result.returncode}): {detail}")
        response = json.loads(result.stdout)
        if not isinstance(response, dict):
            raise TypeError("OpenRouter returned a non-object response")
        return response
    finally:
        try:
            request_file.unlink()
        except FileNotFoundError:
            pass


def _load_state() -> dict[str, Any]:
    if STATE_FILE.exists():
        state = json.loads(STATE_FILE.read_text(encoding="utf-8"))
        if state.get("model") != MODEL:
            raise RuntimeError("stored worker state uses a different model")
        return state
    protected = sorted(_status_paths())
    return {
        "model": MODEL,
        "created_at": time.time(),
        "requests": 0,
        "cost_usd": 0.0,
        "protected_paths": protected,
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": "Continue Phase 5 now. Begin by inspecting the current `version.dll` work and upstream oracle, then make and commit one evidence-backed improvement at a time. Keep going into the next easiest DLL only when the current DLL's exported behavior has meaningful conformance and live-Wine proof. Do not stop after a status summary."},
        ],
    }


def _save_state(state: dict[str, Any]) -> None:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    temporary = STATE_FILE.with_suffix(".tmp")
    temporary.write_text(json.dumps(state, ensure_ascii=False), encoding="utf-8")
    temporary.chmod(0o600)
    temporary.replace(STATE_FILE)


def _trim_context(messages: list[dict[str, Any]]) -> list[dict[str, Any]]:
    if sum(len(json.dumps(message, ensure_ascii=False)) for message in messages) <= MAX_CONTEXT_CHARS:
        return messages
    prefix = messages[:2]
    rest = messages[2:]
    groups: list[list[dict[str, Any]]] = []
    index = 0
    while index < len(rest):
        group = [rest[index]]
        item = rest[index]
        index += 1
        calls = item.get("tool_calls") if item.get("role") == "assistant" else None
        if calls:
            pending = {call["id"] for call in calls}
            while index < len(rest) and pending:
                tool_message = rest[index]
                if tool_message.get("role") != "tool":
                    break
                pending.discard(tool_message.get("tool_call_id"))
                group.append(tool_message)
                index += 1
        groups.append(group)
    while len(groups) > 1 and sum(len(json.dumps(m, ensure_ascii=False)) for group in groups for m in group) > MAX_CONTEXT_CHARS - 10_000:
        groups.pop(0)
    return prefix + [message for group in groups for message in group]


def run() -> int:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    TMP_DIR.mkdir(parents=True, exist_ok=True)
    with LOCK_FILE.open("a", encoding="utf-8") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("Phase 5 worker is already running.", file=sys.stderr)
            return 2
        api_key = os.environ.get("OPENROUTER_API_KEY")
        if not api_key:
            _log("STOP: OPENROUTER_API_KEY is missing from the worker environment")
            return 2
        state = _load_state()
        started = time.time()
        _log(f"Started model={MODEL} request_limit={MAX_REQUESTS} cost_limit_usd={MAX_COST_USD:.2f}")
        while True:

            if state["requests"] >= MAX_REQUESTS:
                _log("STOP: request cap reached")
                return 0
            if state["cost_usd"] >= MAX_COST_USD:
                _log(f"STOP: cost cap reached ({state['cost_usd']:.4f} USD)")
                return 0
            if time.time() - started >= MAX_RUNTIME_SECONDS:
                _log("STOP: runtime cap reached")
                return 0

            state["messages"] = _trim_context(state["messages"])
            payload = {
                "model": MODEL,
                "messages": state["messages"],
                "tools": TOOLS,
                "tool_choice": "auto",
                "parallel_tool_calls": False,
                "max_tokens": MAX_TOKENS,
                "temperature": 0.1,
            }
            try:
                response = _curl_request(payload, api_key)
                state["requests"] += 1
                usage = response.get("usage") or {}
                cost = usage.get("cost")
                if cost is not None:
                    state["cost_usd"] += float(cost)
                choices = response.get("choices") or []
                if not choices:
                    raise RuntimeError(f"OpenRouter response missing choices: {json.dumps(response)[:1500]}")
                message = choices[0].get("message") or {}
                state["messages"].append(message)
                calls = message.get("tool_calls") or []
                if calls:
                    protected = set(state.get("protected_paths", []))
                    for call in calls:
                        function = call.get("function") or {}
                        name = function.get("name", "")
                        try:
                            content = _tool(name, function.get("arguments", "{}"), protected)
                            result = {"ok": True, "result": content}
                        except (OSError, ValueError, TypeError, KeyError, RuntimeError, subprocess.SubprocessError, re.error) as exc:
                            result = {"ok": False, "error": f"{type(exc).__name__}: {exc}"}
                        state["messages"].append({
                            "role": "tool", "tool_call_id": call.get("id", ""),
                            "content": json.dumps(result, ensure_ascii=False)[:30_000],
                        })
                        _log(f"tool={name} ok={result['ok']}")
                else:
                    summary = (message.get("content") or "").strip().replace("\n", " ")
                    _log(f"agent update: {summary[:700] or '[no text]'}")
                    state["messages"].append({
                        "role": "user",
                        "content": "Continue Phase 5. Inspect the current state and take the next concrete porting action; do not merely summarize or stop unless a repository-evidence blocker prevents progress.",
                    })
                state["last_activity"] = time.time()
                _save_state(state)
                time.sleep(1)
            except KeyboardInterrupt:
                _save_state(state)
                _log("STOP: graceful interrupt; state saved")
                return 0
            except (OSError, ValueError, TypeError, KeyError, RuntimeError, subprocess.SubprocessError, re.error) as exc:
                _save_state(state)
                _log(f"STOP: {type(exc).__name__}: {str(exc)[:1000]}")
                return 1


if __name__ == "__main__":
    raise SystemExit(run())
