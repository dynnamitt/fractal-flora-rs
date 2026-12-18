#!/usr/bin/env bash
# PostToolUse(Edit|Write): format each Rust file as it's written, so the commit gate's
# `cargo fmt --check` never fails on layout alone. A file that doesn't parse yet (mid red
# step) is left as it is.
set -uo pipefail

path=$(jq -r '.tool_input.file_path // .tool_response.filePath // ""')
case "$path" in
  *.rs) [ -f "$path" ] && rustfmt --edition 2024 --quiet "$path" 2>/dev/null ;;
esac
exit 0
