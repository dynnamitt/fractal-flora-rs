#!/usr/bin/env bash
# PreToolUse(Bash): a commit lands green, and a docs-only commit says [skip ci].
#   Rust touched  -> cargo fmt --check, clippy -D warnings, cargo test
#   client/ touched -> zig build test
#   docs only (book/, docs/, *.md) -> the message must carry [skip ci]
# Exit 2 blocks the commit; stderr goes back to Claude.
set -uo pipefail

input=$(cat)
command=$(jq -r '.tool_input.command // ""' <<<"$input")
cwd=$(jq -r '.cwd // empty' <<<"$input")

grep -qE '(^|[;&|({[:space:]])git([[:space:]]+-C[[:space:]]+[^[:space:]]+)?[[:space:]]+commit([[:space:]]|$)' <<<"$command" || exit 0

root=$(git -C "${cwd:-.}" rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0

# Files the commit will hold. `git add … && git commit` or `commit -a` stages them only after
# this hook runs, so then count every change in the tree.
if grep -qE 'git[[:space:]]+add|commit([[:space:]]+[^[:space:];&|]+)*[[:space:]]+(-a|--all|-[a-zA-Z]*a[a-zA-Z]*)([[:space:]]|$)' <<<"$command"; then
  files=$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u)
else
  files=$(git diff --cached --name-only)
fi
[ -n "$files" ] || exit 0

touches() { grep -qE "$1" <<<"$files"; }

if ! grep -qvE '^(book|docs)/|\.md$' <<<"$files"; then
  grep -qF '[skip ci]' <<<"$command" && exit 0
  echo "Docs-only commit: put [skip ci] at the end of the subject (CLAUDE.md, Git / PRs)." >&2
  exit 2
fi

fail() {
  echo "Commit blocked: \`$1\` failed. Fix it, then commit again." >&2
  tail -n 60 <<<"$2" >&2
  exit 2
}

if touches '\.rs$|(^|/)Cargo\.(toml|lock)$|^clippy\.toml$|^rustfmt\.toml$|^crates/|^include/|^examples/'; then
  out=$(cargo fmt --all --check 2>&1) || fail "cargo fmt --all --check" "$out"
  out=$(cargo clippy --all-targets --quiet -- -D warnings 2>&1) || fail "cargo clippy --all-targets -- -D warnings" "$out"
  out=$(cargo test --quiet 2>&1) || fail "cargo test" "$out"
fi

if touches '^client/'; then
  out=$(cd client && zig build test 2>&1) || fail "zig build test (in client/)" "$out"
fi

exit 0
