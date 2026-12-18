#!/usr/bin/env bash
# PreToolUse(Bash): the book links tags, so they never move; and a bless rewrites a source of
# truth, so you confirm each one.
#   deny: git tag -f/-d, and a forced or deleting push that names tags
#   ask:  a new tag outside part<N>[-impl|-simplify|-review] and ch<NN>
#   ask:  FLORA_BLESS=… , INSTA_UPDATE=always|unseen|new, cargo insta accept
set -uo pipefail

command=$(jq -r '.tool_input.command // ""')

decide() {
  jq -n --arg decision "$1" --arg reason "$2" '{hookSpecificOutput: {hookEventName: "PreToolUse",
    permissionDecision: $decision, permissionDecisionReason: $reason}}'
  exit 0
}

tag_name='(part[0-9]+(-impl|-simplify|-review)?|ch[0-9]{2})'

if grep -qE 'git[[:space:]]+tag([[:space:]]+[^[:space:];&|]+)*[[:space:]]+(-f|--force|-d|--delete|-[a-zA-Z]*[fd][a-zA-Z]*)([[:space:]]|$)' <<<"$command"; then
  decide deny "Tags never move or go away: the book links them (CLAUDE.md, Workflow 4). Fix forward in a new commit; the next part's tags carry it."
fi

if grep -qE 'git[[:space:]]+push' <<<"$command" &&
   grep -qE '[[:space:]](-f|--force|--force-with-lease[^[:space:]]*|-d|--delete)([[:space:]]|$)|[[:space:]][+:][^[:space:]]' <<<"$command" &&
   grep -qE -- "--tags|--follow-tags|refs/tags|[[:space:]:+]$tag_name([[:space:]]|$)" <<<"$command"; then
  decide deny "A forced or deleting push of tags: the book links them, so they never move (CLAUDE.md, Workflow 4)."
fi

new_tags=$(grep -oE 'git[[:space:]]+tag[[:space:]]+(-a[[:space:]]+|-s[[:space:]]+|--annotate[[:space:]]+)*[^-[:space:]][^[:space:]]*' <<<"$command" |
  awk '{print $NF}' | grep -vxE "$tag_name")
if [ -n "$new_tags" ]; then
  decide ask "Tag $(paste -sd, <<<"$new_tags") isn't one of part<N>, part<N>-impl, part<N>-simplify, part<N>-review or ch<NN> (CLAUDE.md, Workflow 4)."
fi

if grep -qE 'FLORA_BLESS=|INSTA_UPDATE=(always|unseen|new)|cargo[[:space:]]+insta[[:space:]]+accept' <<<"$command"; then
  decide ask "This rewrites a source of truth (include/flora.h or an insta snapshot). The header only grows and the portable fixture is written once: confirm the change is deliberate."
fi
exit 0
