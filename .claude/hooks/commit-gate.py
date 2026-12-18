"""PreToolUse(Bash): a commit lands green, and a docs-only commit says [skip ci] in its subject.

    Rust touched        -> cargo fmt --check, clippy -D warnings, cargo test
    client/ touched     -> zig build test
    .claude/hooks/ touched -> these tests
    docs only (book/, docs/, *.md) -> the subject must end in [skip ci]
    flora.h touched     -> every line of code it had is still there, in order: it only grows
    a .snap changed     -> you confirm it; added and deleted ones pass

Only a real `git commit` counts, never one named inside quotes or a heredoc. Exit 2 blocks the
commit; stderr goes back to Claude.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

from shell import commands, git, option_value, options_and_operands

# `git commit` options that take a value.
COMMIT_VALUE_OPTIONS = {
    "-m", "--message", "-F", "--file", "-C", "--reuse-message", "-c", "--reedit-message",
    "--author", "--date", "-t", "--template", "--cleanup", "--fixup", "--squash",
    "--trailer", "--pathspec-from-file", "-S", "--gpg-sign", "--untracked-files", "-u",
}
DOCS = re.compile(r"^(book|docs)/|\.md$")
HEADER = re.compile(r"(^|/)include/flora\.h$")
CHECKS = [
    (re.compile(r"\.rs$|(^|/)Cargo\.(toml|lock)$|^clippy\.toml$|^rustfmt\.toml$|^crates/|^include/|^examples/"), [
        (["cargo", "fmt", "--all", "--check"], "."),
        (["cargo", "clippy", "--all-targets", "--quiet", "--", "-D", "warnings"], "."),
        (["cargo", "test", "--quiet"], "."),
    ]),
    (re.compile(r"^client/"), [(["zig", "build", "test"], "client")]),
    (re.compile(r"^\.claude/hooks/"), [
        ([sys.executable, "-m", "unittest", "discover", "-s", ".claude/hooks", "-q"], "."),
    ]),
]


def lines_of(root, *args):
    result = subprocess.run(["git", "-C", root, *args], capture_output=True, text=True)
    return [line for line in result.stdout.splitlines() if line]


def block(text):
    print(text, file=sys.stderr)
    sys.exit(2)


def files_of(root, directory, args, staged_by_earlier_add):
    """The files this commit will hold. A file staged by an earlier `git add` in the same call,
    or by `-a`, isn't staged yet when this hook runs, so then count every change in the tree;
    named paths (relative to where the command runs) count their changes in the tree too."""
    options, paths = options_and_operands(args, COMMIT_VALUE_OPTIONS)
    names = {option.split("=", 1)[0] for option in options}
    staged = lines_of(root, "diff", "--cached", "--name-only")
    whole_tree = (
        lines_of(root, "diff", "--name-only", "HEAD") + lines_of(root, "ls-files", "--others", "--exclude-standard")
        if staged_by_earlier_add or names & {"-a", "--all"} else []
    )
    named = lines_of(directory, "diff", "--name-only", "HEAD", "--", *paths) if paths else []
    return sorted(set(staged + whole_tree + named))


def message_of(root, args, stdin):
    """The commit message, from `-m`, or from `-F` (a file, or `-` for the heredoc)."""
    options, _ = options_and_operands(args, COMMIT_VALUE_OPTIONS)
    inline = option_value(options, "-m", "--message")
    files = option_value(options, "-F", "--file")
    from_files = [stdin if name == "-" else read(Path(root) / name) for name in files]
    return "\n\n".join(inline + from_files)


def read(path):
    try:
        return path.read_text()
    except OSError:
        return ""


def code_lines(text):
    """A header's lines without the blank ones and the comments, which may be reworded."""
    return [line for line in text.splitlines() if line.strip() and not line.lstrip().startswith("//")]


def lost_line(root, name):
    """The first line of code in the last commit's header that the one in the tree lost or moved."""
    old = code_lines("\n".join(lines_of(root, "show", f"HEAD:{name}")))
    new = iter(code_lines(read(Path(root) / name)))
    # `in` walks the iterator on, so each old line is looked for after the one before it.
    return next((line for line in old if line not in new), None)


def changed_snapshots(root, files):
    """The snapshots in this commit that the last one already had, with other contents now."""
    modified = lines_of(root, "diff", "--name-only", "--no-renames", "--diff-filter=M", "HEAD")
    return [name for name in files if name.endswith(".snap") and name in modified]


def gate(root, directory, args, staged_by_earlier_add, stdin):
    """Blocks a commit that breaks a rule. Returns the changed snapshots in one that doesn't."""
    files = files_of(root, directory, args, staged_by_earlier_add)
    if not files:
        return []
    for name in filter(HEADER.search, files):
        lost = lost_line(root, name)
        if lost:
            block(f"Commit blocked: {name} only grows (CLAUDE.md, Decided), and it lost or moved "
                  f"this line, perhaps others after it:\n{lost}")
    if all(DOCS.search(name) for name in files):
        subject = message_of(root, args, stdin).strip().split("\n", 1)[0]
        if not subject.rstrip().endswith("[skip ci]"):
            block("Docs-only commit: put [skip ci] at the end of the subject (CLAUDE.md, Git / PRs).")
        return []
    for pattern, steps in CHECKS:
        if any(pattern.search(name) for name in files):
            for step, directory in steps:
                result = subprocess.run(step, cwd=Path(root) / directory, capture_output=True, text=True)
                if result.returncode != 0:
                    output = (result.stdout + result.stderr).splitlines()[-60:]
                    where = "" if directory == "." else f" in {directory}/"
                    block(f"Commit blocked: `{' '.join(step)}` failed{where}. Fix it, then commit "
                          "again.\n" + "\n".join(output))
    return changed_snapshots(root, files)


def ask_about(snapshots):
    print(json.dumps({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "ask",
        "permissionDecisionReason": "This commit changes what these snapshots pin; confirm it's "
                                    "deliberate:\n" + "\n".join(snapshots),
    }}))


def main():
    payload = json.load(sys.stdin)
    text = payload.get("tool_input", {}).get("command", "")
    parsed = [(command, git(command)) for command in commands(text, payload.get("cwd", "."))]
    snapshots = []
    for index, (command, found) in enumerate(parsed):
        if found and found[1] == "commit":
            directory, _, args = found
            root = lines_of(directory, "rev-parse", "--show-toplevel")
            if root:
                added = any(earlier and earlier[1] == "add" for _, earlier in parsed[:index])
                snapshots += gate(root[0], directory, args, added, command.stdin)
    # Asked last: a question about the first commit must not let a second one past its checks.
    if snapshots:
        ask_about(snapshots)


if __name__ == "__main__":
    main()
