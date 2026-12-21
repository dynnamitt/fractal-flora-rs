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
HEADER_TEXT = """// A field.
#define FloraField_A 0
#define FloraField_B 1

// A mesh.
typedef struct {
  const float *positions;
  // Private.
  void *owner;
} FloraMesh;

int flora_set(FloraField field,
              double value);
"""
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

    def commit(self, name, text):
        self.write(name, text)
        git(self.path, "add", "-A")
        git(self.path, "commit", "-q", "-m", name)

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
            "git tag -af part4 -m 'again'",
            "git tag -fd ch21",
            "git push origin :ch05-2ndEd",
            "git push --force origin book-1stEd-rev0",
            "git push -d origin tags/v1.0",
            "git push --force origin tag v1.0",
            "git push --signed --force origin ch21",
        ])

    def test_bulk_pushes_that_reach_tags_are_refused(self):
        self.check("deny", [
            "git push --mirror",
            "git push --mirror backup",
            "git push --prune --tags origin",
            "git push --prune origin 'refs/tags/*'",
            "git push --prune origin 'refs/*:refs/*'",
            "git push origin '+refs/*:refs/*'",
        ])

    def test_update_ref_leaves_tags_alone(self):
        self.check("deny", [
            "git update-ref refs/tags/ch21 HEAD",
            "git update-ref -d refs/tags/ch21",
            "git update-ref -m 'move' --no-deref refs/tags/ch21 HEAD",
        ])
        self.check("ask", ["git update-ref --stdin < changes.txt"])

    def test_fetches_that_force_tags_are_refused(self):
        self.check("deny", [
            "git fetch --force --tags",
            "git fetch -tf origin",
            "git pull -f --tags origin main",
            "git fetch -f origin tag ch21",
            "git fetch --force origin refs/tags/ch21:refs/tags/ch21",
            "git fetch origin '+refs/tags/*:refs/tags/*'",
            "git fetch origin +refs/tags/ch21",
            "git pull origin +main:refs/tags/ch21",
            "git fetch --prune --prune-tags",
            "git fetch -p origin 'refs/tags/*:refs/tags/*'",
        ])

    def test_github_calls_that_rewrite_tags_are_refused(self):
        self.check("deny", [
            "gh api -X DELETE repos/o/r/git/refs/tags/ch21",
            "gh api -XDELETE repos/o/r/git/refs/tags/ch21",
            "gh api -X=DELETE repos/o/r/git/refs/tags/ch21",
            "gh api --method DELETE /repos/o/r/git/refs/tags/ch21",
            "gh api repos/o/r/git/ref/tags/ch21 --method=delete",
            "gh api -X PATCH 'repos/{owner}/{repo}/git/refs/tags/ch21' -f sha=abc -F force=true",
            "gh api --method PUT repos/o/r/git/refs/tags/ch21",
            "gh api repos/o/r/git/refs/tags/ch21 -f sha=abc",
            "gh api repos/o/r/git/refs/tags/ch21 --input body.json",
            "gh release delete ch21 --cleanup-tag --yes",
            "gh release -R o/r delete ch21 -y --cleanup-tag",
        ])

    def test_off_pattern_tags_ask_first(self):
        self.check("ask", [
            "git tag -a part5-final abc123 -m 'x'",
            "git tag v1.0",
            "git tag part5-final",
            "git tag book-1stEd",
            "git tag book-first-rev0",
            "git tag ch05-",
        ])

    def test_later_editions_have_tag_names_of_their_own(self):
        self.check("allow", [
            "git tag -a ch05-2ndEd abc -m x",
            "git tag ch05-3rdEd",
            "git tag ch05-anything",
            "git tag -a book-1stEd-rev0 -m 'The 1st edition'",
            "git tag book-2ndEd-rev12 && git tag book-4thEd-rev0",
            "git push origin book-1stEd-rev0 ch05-2ndEd",
            "git push origin tag book-1stEd-rev0",
        ])

    def test_ordinary_commands_pass(self):
        self.check("allow", [
            "git tag -a part5-impl abc123 -m 'Part V impl'",
            "git tag -a ch24 abc -m x && git tag -a ch25 abc -m y && git push origin part5 ch24 ch25",
            "git tag",
            "git tag -l 'part4*' && git branch -d old-branch",
            "git push --force-with-lease origin my-branch",
            "git push origin --delete old-branch",
            "git push -f origin my-branch +other:refs/heads/other",
            "git push --tags",
            "git push --prune origin",
            "git push --prune origin 'refs/heads/*:refs/heads/*'",
            "git update-ref refs/heads/my-branch HEAD",
            "git update-ref -d refs/heads/old-branch",
            "git fetch --tags --prune",
            "git fetch --force origin main:main",
            "git fetch origin '+refs/heads/*:refs/remotes/origin/*'",
            "git fetch origin tag ch21",
            "git pull --rebase origin main",
            "gh api repos/o/r/git/refs/tags/ch21 --jq .object.sha",
            "gh api repos/o/r/git/ref/tags/ch21",
            "gh api -X GET repos/o/r/git/refs/tags -f per_page=100",
            "gh api -X DELETE repos/o/r/git/refs/heads/old-branch",
            "gh api repos/o/r/issues -f title='git/refs/tags/ch21 moved'",
            "gh release delete v1.0 --yes",
            "gh release view ch21",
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
            'git commit --allow-empty -m "hooks: refuse gh release delete ch21 --cleanup-tag [skip ci]"',
            "cat <<'EOF'\ngit push --mirror\ngit update-ref -d refs/tags/ch21\nEOF",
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

    def test_a_header_that_lost_or_changed_a_declaration_is_refused(self):
        for lost, after in [
            ("#define FloraField_B 1", HEADER_TEXT.replace("#define FloraField_B 1\n", "")),
            ("#define FloraField_B 1", HEADER_TEXT.replace("FloraField_B 1", "FloraField_B 2")),
            ("flora_set", HEADER_TEXT.replace("field,\n", "field,\n              int flags,\n")),
            ("FloraMesh", HEADER_TEXT.replace("  // Private.\n", "  const float *uvs;\n")),
            ("FloraMesh", HEADER_TEXT.replace("  const float *positions;\n", "")),
            ("#define FloraField_A 0", None),
        ]:
            with self.subTest(lost=lost, after=after), Repo() as repo:
                repo.commit(HEADER, HEADER_TEXT)
                (repo.path / HEADER).unlink() if after is None else repo.write(HEADER, after)
                decision, messages = repo.bash("git add -A && git commit -m 'ffi: header'")
                self.assertEqual(decision, "deny", messages)
                self.assertIn("only grows", messages)
                self.assertIn(lost, messages)

    def test_a_refused_header_names_the_declaration_it_lost_and_no_other(self):
        with Repo() as repo:
            repo.commit(HEADER, HEADER_TEXT)
            repo.write(HEADER, HEADER_TEXT.replace("#define FloraField_A 0\n", ""))
            _, messages = repo.bash("git commit -am 'ffi: header'")
            self.assertIn("#define FloraField_A 0", messages)
            self.assertNotIn("FloraField_B", messages)

    def test_a_header_that_grew_or_was_reworded_goes_on_to_cargo(self):
        for after in [
            HEADER_TEXT.replace("FloraField_B 1\n", "FloraField_B 1\n#define FloraField_C 2\n"),
            HEADER_TEXT.replace("// A field.", "// A field of a species; it says which."),
            HEADER_TEXT.replace("  void *owner;\n", "  void *owner;\n  const float *uvs;\n"),
            HEADER_TEXT.replace("field,\n              double", "field, double"),
            HEADER_TEXT + "int flora_set_bool(FloraField field, int value);\n",
        ]:
            with self.subTest(after=after), Repo() as repo:
                repo.commit(HEADER, HEADER_TEXT)
                repo.write(HEADER, after)
                _, messages = repo.bash("git commit -am 'ffi: header'")
                self.assertNotIn("only grows", messages)
                self.assertIn("cargo fmt", messages)

    def test_a_moved_header_is_still_compared(self):
        with Repo() as repo:
            repo.commit(HEADER, HEADER_TEXT)
            (repo.path / "include").mkdir()
            git(repo.path, "mv", HEADER, "include/flora.h")
            _, messages = repo.bash("git commit -m 'ffi: move'")
            self.assertIn("only grows", messages)

    def test_only_what_the_default_branch_has_is_frozen(self):
        with Repo() as repo:
            repo.commit(HEADER, HEADER_TEXT)
            git(repo.path, "update-ref", "refs/remotes/origin/HEAD", "HEAD")
            repo.commit(HEADER, HEADER_TEXT + "#define FloraField_LEAF_SZ 2\n")
            repo.write(HEADER, HEADER_TEXT + "#define FloraField_LEAF_SIZE 2\n")
            for command in ["git commit -am fix", "git commit -a --amend --no-edit"]:
                with self.subTest(command=command):
                    self.assertNotIn("only grows", repo.bash(command)[1])
            repo.write(HEADER, "#define FloraField_LEAF_SIZE 2\n")
            self.assertIn("only grows", repo.bash("git commit -am fix")[1])

    def test_a_plain_commit_is_judged_by_what_is_staged(self):
        lost = HEADER_TEXT.replace("#define FloraField_A 0\n", "")
        for staged, on_disk, refused in [(lost, HEADER_TEXT, True), (HEADER_TEXT + "// More.\n", lost, False)]:
            with self.subTest(refused=refused), Repo() as repo:
                repo.commit(HEADER, HEADER_TEXT)
                repo.write(HEADER, staged)
                git(repo.path, "add", "-A")
                repo.write(HEADER, on_disk)
                self.assertEqual("only grows" in repo.bash("git commit -m x")[1], refused)
        with Repo() as repo:
            repo.commit("snapshots/old.snap", "1\n")
            repo.write("snapshots/old.snap", "2\n")
            git(repo.path, "add", "-A")
            repo.write("snapshots/old.snap", "1\n")
            self.assertEqual(repo.bash("git commit -m x")[0], "ask")

    def test_a_bless_and_a_commit_need_a_call_each(self):
        with Repo() as repo:
            repo.commit("snapshots/old.snap", "1\n")
            for bless in [
                "INSTA_UPDATE=always cargo test",
                "INSTA_UPDATE=force cargo test",
                "INSTA_FORCE_UPDATE=1 cargo test",
                "FLORA_BLESS=1 cargo test -p flora-ffi --test header",
                "export INSTA_UPDATE=always; cargo test",
                "cargo insta accept",
                "cargo insta test --accept",
            ]:
                with self.subTest(bless=bless):
                    decision, messages = repo.bash(f"{bless} && git commit -m x snapshots/old.snap")
                    self.assertEqual(decision, "deny", messages)
                    self.assertIn("call of its own", messages)
            for command in ["INSTA_UPDATE=no cargo test && git commit -m x",
                            "git commit -m x && FLORA_BLESS=1 cargo test"]:
                with self.subTest(command=command):
                    self.assertEqual(repo.bash(command)[0], "allow")

    def test_finishing_a_rebase_or_merge_is_checked_too(self):
        for subcommand in ["rebase", "merge", "cherry-pick", "revert"]:
            with self.subTest(subcommand=subcommand), Repo() as repo:
                repo.commit("snapshots/old.snap", "1\n")
                repo.commit(HEADER, HEADER_TEXT)
                repo.write("snapshots/old.snap", "2\n")
                command = f"git add -A && git {subcommand} --continue"
                self.assertEqual(repo.bash(command)[0], "ask")
                self.assertEqual(repo.bash(f"git {subcommand} --abort")[0], "allow")
                repo.write(HEADER, "")
                self.assertIn("only grows", repo.bash(command)[1])

    def test_a_snapshot_with_a_norwegian_name_asks_too(self):
        with Repo() as repo:
            repo.commit("snapshots/bjørk.snap", "1\n")
            repo.write("snapshots/bjørk.snap", "2\n")
            decision, messages = repo.bash("git commit -am x")
            self.assertEqual(decision, "ask", messages)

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
