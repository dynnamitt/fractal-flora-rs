"""The hooks, run the way Claude Code runs them: every command in `.claude/settings.json` whose
matcher fits the tool, fed the hook's JSON on stdin.

    python3 -m unittest discover -s .claude/hooks
"""

import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# A header as cbindgen writes it, for the gate's throwaway repos.
HEADER = "crates/flora-ffi/include/flora.h"
HEADER_TEXT = "// A field.\n#define FloraField_A 0\n#define FloraField_B 1\n"
SETTINGS = json.loads((ROOT / ".claude" / "settings.json").read_text())


def run_hooks(event, tool_name, tool_input, cwd):
    """What the hooks decide for one tool call: ("deny" | "ask" | "allow", their messages)."""
    payload = json.dumps({"tool_name": tool_name, "tool_input": tool_input, "cwd": str(cwd)})
    results = [
        subprocess.run(
            ["bash", "-c", hook["command"]],
            input=payload,
            capture_output=True,
            text=True,
            cwd=cwd,
            env={**os.environ, "CLAUDE_PROJECT_DIR": str(ROOT)},
        )
        for group in SETTINGS["hooks"][event]
        if re.fullmatch(group["matcher"], tool_name)
        for hook in group["hooks"]
    ]
    decisions = [
        "deny" if result.returncode == 2 else
        json.loads(result.stdout)["hookSpecificOutput"]["permissionDecision"] if result.stdout.strip() else
        "allow"
        for result in results
    ]
    messages = "\n".join(result.stderr + result.stdout for result in results)
    decision = next((d for d in ("deny", "ask") if d in decisions), "allow")
    return decision, messages


def git(repo, *args):
    subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True)


class Repo:
    """A throwaway repo with one book file and one Rust file committed. It has no Cargo.toml, so
    when the gate reaches cargo, cargo fails: a block that names cargo means the gate ran."""

    def __enter__(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = Path(self.temp.name)
        git(self.path, "init", "-q", "-b", "main")
        git(self.path, "config", "user.email", "test@example.com")
        git(self.path, "config", "user.name", "Test")
        self.write("book/a.md", "# A\n")
        self.write("crates/x/src/lib.rs", "pub fn x() {}\n")
        git(self.path, "add", "-A")
        git(self.path, "commit", "-q", "-m", "start")
        return self

    def __exit__(self, *_):
        self.temp.cleanup()

    def write(self, name, text):
        path = self.path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def bash(self, command, cwd=None):
        return run_hooks("PreToolUse", "Bash", {"command": command}, cwd or self.path)


class BashGuard(unittest.TestCase):
    def check(self, expected, commands):
        with Repo() as repo:
            for command in commands:
                with self.subTest(command=command):
                    decision, messages = repo.bash(command)
                    self.assertEqual(decision, expected, messages)

    def test_tags_never_move_or_go_away(self):
        self.check("deny", [
            "git tag -f part4 HEAD",
            "git tag -d ch21",
            "git tag -fa part4 -m 'again'",
            "git tag --delete ch21",
            "cd /tmp && git tag -d ch21",
            "git push origin --delete ch21",
            "git push origin :refs/tags/ch21",
            "git push origin :ch21",
            "git push origin +ch21",
            "git push --force origin part4",
            "git push -f --tags",
            "git push --force-with-lease origin --follow-tags",
        ])

    def test_off_pattern_tags_ask_first(self):
        self.check("ask", [
            "git tag -a part5-final abc123 -m 'x'",
            "git tag v1.0",
        ])

    def test_ordinary_commands_pass(self):
        self.check("allow", [
            "git tag -a part5-impl abc123 -m 'Part V impl'",
            "git tag -a ch24 abc -m x && git tag -a ch25 abc -m y && git push origin part5 ch24 ch25",
            "git tag",
            "git tag -l 'part4*' && git branch -d old-branch",
            "git push --force-with-lease origin my-branch",
            "git push origin --delete old-branch",
            "cargo test",
            "FLORA_BLESS=1 cargo test -p flora-ffi --test header",
            "INSTA_UPDATE=always cargo test -p flora-core --test portable",
            "cargo insta accept",
        ])

    def test_words_inside_quotes_and_heredocs_are_not_commands(self):
        self.check("allow", [
            'git commit --allow-empty -m "hooks: refuse git tag -d and git tag -f outright"',
            "git commit --allow-empty -F - <<'EOF'\nhooks: guard tags\n\ngit push --force origin part4 is refused.\nEOF",
            'grep -n "git tag -d" CLAUDE.md',
            'gh pr create --title t --body "git push origin :ch21 deletes a tag"',
        ])


class CommitGate(unittest.TestCase):
    def test_staged_rust_runs_cargo(self):
        with Repo() as repo:
            repo.write("crates/x/src/lib.rs", "pub fn y() {}\n")
            git(repo.path, "add", "-A")
            decision, messages = repo.bash("git commit -m 'maths: y'")
            self.assertEqual(decision, "deny")
            self.assertIn("cargo fmt", messages)

    def test_a_commit_that_names_its_paths_runs_cargo(self):
        with Repo() as repo:
            repo.write("crates/x/src/lib.rs", "pub fn y() {}\n")
            for command, cwd in [
                ("git commit -m 'maths: y' crates/x/src/lib.rs", repo.path),
                ("git commit -o -m 'maths: y' -- crates/x/src/lib.rs", repo.path),
                ("git commit -m 'maths: y' crates/", repo.path),
                ("git commit -m 'maths: y' src/lib.rs", repo.path / "crates" / "x"),
                (f"git -C {repo.path} commit -m 'maths: y' crates/x/src/lib.rs", "/"),
            ]:
                with self.subTest(command=command, cwd=cwd):
                    decision, messages = repo.bash(command, cwd=cwd)
                    self.assertEqual(decision, "deny", messages)
                    self.assertIn("cargo fmt", messages)

    def test_cd_then_commit_gates_the_repo_it_moved_to(self):
        with Repo() as repo:
            repo.write("crates/x/src/lib.rs", "pub fn y() {}\n")
            decision, messages = repo.bash(f"cd {repo.path} && git commit -am 'maths: y'", cwd="/")
            self.assertEqual(decision, "deny", messages)
            self.assertIn("cargo fmt", messages)

    def test_include_with_staged_docs_still_runs_cargo(self):
        with Repo() as repo:
            repo.write("book/a.md", "# B\n")
            git(repo.path, "add", "book/a.md")
            repo.write("crates/x/src/lib.rs", "pub fn y() {}\n")
            decision, messages = repo.bash("git commit -i -m 'both [skip ci]' crates/x/src/lib.rs")
            self.assertEqual(decision, "deny", messages)
            self.assertIn("cargo fmt", messages)

    def test_docs_only_commits_need_skip_ci(self):
        with Repo() as repo:
            repo.write("book/a.md", "# B\n")
            for command in [
                "git commit -m 'book: b' book/a.md",
                "git add -A && git commit -m 'book: b'",
                "git add -A && git commit -F - <<'EOF'\nbook: b\n\nA [skip ci] in the body doesn't count.\nEOF",
            ]:
                with self.subTest(command=command):
                    decision, messages = repo.bash(command)
                    self.assertEqual(decision, "deny", messages)
                    self.assertIn("[skip ci]", messages)

    def test_docs_only_commits_with_skip_ci_pass(self):
        with Repo() as repo:
            repo.write("book/a.md", "# B\n")
            for command in [
                "git commit -m 'book: b [skip ci]' book/a.md",
                "git add -A && git commit -m 'book: b [skip ci]'",
                "git add -A && git commit -F - <<'EOF'\nbook: b [skip ci]\n\nBody.\nEOF",
            ]:
                with self.subTest(command=command):
                    decision, messages = repo.bash(command)
                    self.assertEqual(decision, "allow", messages)

    def test_a_commit_mentioned_in_text_is_not_a_commit(self):
        with Repo() as repo:
            repo.write("book/a.md", "# B\n")
            for command in [
                'gh pr create --title t --body "staged by git add … && git commit or commit -a"',
                "echo 'git commit -m x' > notes.txt",
                "cat <<'EOF'\ngit add -A && git commit -m y\nEOF",
            ]:
                with self.subTest(command=command):
                    decision, messages = repo.bash(command)
                    self.assertEqual(decision, "allow", messages)

    def test_a_header_that_lost_or_changed_a_line_is_refused(self):
        for after in [
            "// A field.\n#define FloraField_A 0\n",
            "// A field.\n#define FloraField_A 0\n#define FloraField_B 2\n",
            "#define FloraField_B 1\n#define FloraField_A 0\n",
            None,
        ]:
            with self.subTest(after=after), Repo() as repo:
                repo.write(HEADER, HEADER_TEXT)
                git(repo.path, "add", "-A")
                git(repo.path, "commit", "-q", "-m", "header")
                (repo.path / HEADER).unlink() if after is None else repo.write(HEADER, after)
                decision, messages = repo.bash("git add -A && git commit -m 'ffi: header'")
                self.assertEqual(decision, "deny", messages)
                self.assertIn("only grows", messages)

    def test_a_refused_header_names_the_line_it_lost_and_no_other(self):
        with Repo() as repo:
            repo.write(HEADER, HEADER_TEXT)
            git(repo.path, "add", "-A")
            git(repo.path, "commit", "-q", "-m", "header")
            repo.write(HEADER, HEADER_TEXT.replace("#define FloraField_A 0\n", ""))
            _, messages = repo.bash("git commit -am 'ffi: header'")
            self.assertIn("#define FloraField_A 0", messages)
            self.assertNotIn("FloraField_B", messages)

    def test_a_header_that_grew_or_was_reworded_goes_on_to_cargo(self):
        for after in [
            HEADER_TEXT + "#define FloraField_C 2\n",
            HEADER_TEXT.replace("// A field.", "// A field of a species."),
        ]:
            with self.subTest(after=after), Repo() as repo:
                repo.write(HEADER, HEADER_TEXT)
                git(repo.path, "add", "-A")
                git(repo.path, "commit", "-q", "-m", "header")
                repo.write(HEADER, after)
                _, messages = repo.bash("git commit -am 'ffi: header'")
                self.assertNotIn("only grows", messages)
                self.assertIn("cargo fmt", messages)

    def test_a_new_header_is_not_compared_with_anything(self):
        with Repo() as repo:
            repo.write(HEADER, HEADER_TEXT)
            _, messages = repo.bash("git add -A && git commit -m 'ffi: header'")
            self.assertNotIn("only grows", messages)

    def test_a_commit_that_changes_a_snapshot_asks_and_names_it(self):
        with Repo() as repo:
            repo.write("snapshots/old.snap", "1\n")
            git(repo.path, "add", "-A")
            git(repo.path, "commit", "-q", "-m", "snapshot")
            repo.write("snapshots/old.snap", "2\n")
            repo.write("snapshots/new.snap", "1\n")
            decision, messages = repo.bash("git add -A && git commit -m 'mesh: wider'")
            self.assertEqual(decision, "ask", messages)
            self.assertIn("snapshots/old.snap", messages)
            self.assertNotIn("snapshots/new.snap", messages)

    def test_a_snapshot_that_changes_in_the_first_of_two_commits_still_gates_the_second(self):
        with Repo() as repo:
            repo.write("snapshots/old.snap", "1\n")
            git(repo.path, "add", "-A")
            git(repo.path, "commit", "-q", "-m", "snapshot")
            repo.write("snapshots/old.snap", "2\n")
            repo.write("crates/x/src/lib.rs", "pub fn y() {}\n")
            decision, messages = repo.bash(
                "git commit -m 'mesh: wider' snapshots/old.snap && git commit -m 'maths: y' crates/")
            self.assertEqual(decision, "deny", messages)
            self.assertIn("cargo fmt", messages)

    def test_added_and_deleted_snapshots_pass(self):
        with Repo() as repo:
            repo.write("snapshots/old.snap", "1\n")
            git(repo.path, "add", "-A")
            git(repo.path, "commit", "-q", "-m", "snapshot")
            (repo.path / "snapshots/old.snap").unlink()
            repo.write("snapshots/new.snap", "entirely different\n")
            decision, messages = repo.bash("git add -A && git commit -m 'mesh: another'")
            self.assertEqual(decision, "allow", messages)

    def test_nothing_to_commit_passes(self):
        with Repo() as repo:
            decision, messages = repo.bash("git commit -m 'empty'")
            self.assertEqual(decision, "allow", messages)


class FileGuard(unittest.TestCase):
    def test_generated_files_and_the_reference_are_refused(self):
        for path in [
            ROOT / "include" / "flora.h",
            ROOT / "crates/flora-core/tests/snapshots/portable__portable.snap",
            Path.home() / "code/fractal_flora-js/src/core/schema.js",
        ]:
            with self.subTest(path=path):
                decision, messages = run_hooks("PreToolUse", "Edit", {"file_path": str(path)}, ROOT)
                self.assertEqual(decision, "deny", messages)

    def test_source_files_pass(self):
        decision, messages = run_hooks(
            "PreToolUse", "Write", {"file_path": str(ROOT / "crates/flora-core/src/lib.rs")}, ROOT)
        self.assertEqual(decision, "allow", messages)


class Rustfmt(unittest.TestCase):
    def test_a_written_rust_file_is_formatted_and_a_broken_one_left_alone(self):
        with tempfile.TemporaryDirectory() as temp:
            good, broken = Path(temp) / "good.rs", Path(temp) / "broken.rs"
            good.write_text("pub fn probe()->i32{1}\n")
            broken.write_text("pub fn broken( {\n")
            for path in (good, broken):
                run_hooks("PostToolUse", "Write", {"file_path": str(path)}, temp)
            self.assertEqual(good.read_text(), "pub fn probe() -> i32 {\n    1\n}\n")
            self.assertEqual(broken.read_text(), "pub fn broken( {\n")


if __name__ == "__main__":
    unittest.main()
