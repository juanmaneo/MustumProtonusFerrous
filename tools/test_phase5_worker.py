import importlib.util
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("phase5_worker.py")
SPEC = importlib.util.spec_from_file_location("phase5_worker", SCRIPT)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("cannot load worker module")
worker = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(worker)


class WorkerPathTests(unittest.TestCase):
    def test_wine_oracle_is_readable_but_never_writable(self):
        oracle = worker._path("target/wine/dlls/version/version.c")
        self.assertTrue(oracle.is_file())
        with self.assertRaisesRegex(ValueError, "writes are limited|target is reserved"):
            worker._path("target/wine/dlls/version/version.c", writing=True)

    def test_rejects_symlinks_that_could_alias_the_oracle(self):
        with tempfile.TemporaryDirectory(dir=worker.ROOT / "tools") as directory:
            link = Path(directory) / "oracle"
            link.symlink_to(worker.ROOT / "target/wine", target_is_directory=True)
            relative = link.relative_to(worker.ROOT).as_posix() + "/dlls/version/version.c"
            with self.assertRaisesRegex(ValueError, "symlink"):
                worker._path(relative, writing=True)

    def test_rejects_absolute_traversal_and_protected_paths(self):
        for path in ("/etc/passwd", "../outside", "crates/../../outside", ".wtest", ".git/config", ".env.local"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                worker._path(path)

    def test_writes_only_project_source_areas(self):
        self.assertEqual(worker._path("crates/mpf-version/src/lib.rs", writing=True).name, "lib.rs")
        for path in ("target/phase5-agent/state.json", "Cargo.toml", ".venv/bin/python", "tools/phase5_worker.py"):
            with self.subTest(path=path), self.assertRaises(ValueError):
                worker._path(path, writing=True)

    def test_edit_requires_one_exact_match(self):
        with tempfile.TemporaryDirectory(dir=worker.ROOT / "tools") as directory:
            path = Path(directory) / "sample.txt"
            path.write_text("alpha\nbeta\n", encoding="utf-8")
            relative = path.relative_to(worker.ROOT).as_posix()
            result = worker._repo_edit({
                "path": relative,
                "edits": [{"old_text": "beta", "new_text": "gamma"}],
            }, set())
            self.assertIn("Updated", result)
            self.assertEqual(path.read_text(encoding="utf-8"), "alpha\ngamma\n")
            with self.assertRaisesRegex(ValueError, "found 0"):
                worker._repo_edit({
                    "path": relative,
                    "edits": [{"old_text": "missing", "new_text": "x"}],
                }, set())

    def test_worker_refuses_to_modify_or_commit_preexisting_user_changes(self):
        with tempfile.TemporaryDirectory(dir=worker.ROOT / "tools") as directory:
            existing = Path(directory) / "existing.txt"
            existing.write_text("user work", encoding="utf-8")
            existing_relative = existing.relative_to(worker.ROOT).as_posix()
            with self.assertRaisesRegex(ValueError, "dirty at worker start"):
                worker._repo_edit({
                    "path": existing_relative,
                    "edits": [{"old_text": "user work", "new_text": "agent work"}],
                }, {existing_relative})
            self.assertEqual(existing.read_text(encoding="utf-8"), "user work")

            new_file = Path(directory) / "planned.txt"
            new_relative = new_file.relative_to(worker.ROOT).as_posix()
            with self.assertRaisesRegex(ValueError, "dirty at worker start"):
                worker._repo_create({"path": new_relative, "content": "agent work"}, {new_relative})
            self.assertFalse(new_file.exists())

            with self.assertRaisesRegex(ValueError, "already dirty at worker start"):
                worker._commit_files(
                    {"paths": [existing_relative], "message": "must not commit user work"},
                    {existing_relative},
                )

    def test_context_trimming_preserves_system_and_initial_task(self):
        messages = [
            {"role": "system", "content": "system"},
            {"role": "user", "content": "initial"},
        ]
        for i in range(130):
            messages.extend([
                {"role": "assistant", "content": f"step-{i}" + "x" * 1000},
                {"role": "user", "content": "continue"},
            ])
        trimmed = worker._trim_context(messages)
        self.assertEqual(trimmed[:2], messages[:2])
        self.assertLess(len(trimmed), len(messages))
        self.assertEqual(trimmed[-1], messages[-1])


if __name__ == "__main__":
    unittest.main()
