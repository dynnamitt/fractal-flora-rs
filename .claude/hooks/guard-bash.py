"""PreToolUse(Bash): the book links tags, so they never move; and a bless rewrites a source of
truth, so you confirm each one. Only real commands count, never words inside quotes or heredocs.

    deny: git tag -f/-d, and a forced or deleting push that names tags
    ask:  a new tag outside part<N>[-impl|-simplify|-review] and ch<NN>
    ask:  FLORA_BLESS=…, INSTA_UPDATE=always|unseen|new, cargo insta accept
"""

import json
import re
import sys

from shell import commands, git, options_and_operands

TAG_NAME = re.compile(r"part[0-9]+(-impl|-simplify|-review)?|ch[0-9]{2}")
# `git tag` options that take a value, and the ones that list or check rather than create.
TAG_VALUE_OPTIONS = {"-m", "--message", "-F", "--file", "-u", "--local-user", "--cleanup", "--sort",
                     "--format", "--contains", "--no-contains", "--points-at", "--merged", "--no-merged"}
TAG_READ_OPTIONS = {"-l", "--list", "-v", "--verify", "-n", "--contains", "--no-contains",
                    "--points-at", "--merged", "--no-merged", "--column", "--sort", "--format"}
PUSH_VALUE_OPTIONS = {"--repo", "--receive-pack", "--exec", "-o", "--push-option", "--signed"}
BLESSES = {"FLORA_BLESS": None, "INSTA_UPDATE": {"always", "unseen", "new"}}


def decide(decision, reason):
    print(json.dumps({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": decision,
        "permissionDecisionReason": reason,
    }}))
    sys.exit(0)


def name_of(option):
    return option.split("=", 1)[0]


def tag_verdict(args):
    options, operands = options_and_operands(args, TAG_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    if names & {"-f", "--force", "-d", "--delete"}:
        return "deny", ("Tags never move or go away: the book links them (CLAUDE.md, Workflow 4). "
                        "Fix forward in a new commit; the next part's tags carry it.")
    creating = operands and not names & TAG_READ_OPTIONS
    if creating and not TAG_NAME.fullmatch(operands[0]):
        return "ask", (f"Tag {operands[0]} isn't one of part<N>, part<N>-impl, part<N>-simplify, "
                       "part<N>-review or ch<NN> (CLAUDE.md, Workflow 4).")
    return None


def push_verdict(args):
    options, operands = options_and_operands(args, PUSH_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    refspecs = operands[1:]
    rewrites = (
        names & {"-f", "--force", "-d", "--delete", "--force-with-lease", "--force-if-includes"}
        or any(refspec.startswith(("+", ":")) for refspec in refspecs)
    )
    destinations = [refspec.lstrip("+").split(":")[-1] for refspec in refspecs]
    names_tags = (
        names & {"--tags", "--follow-tags"}
        or any(d.startswith("refs/tags/") or TAG_NAME.fullmatch(d) for d in destinations)
    )
    if rewrites and names_tags:
        return "deny", ("A forced or deleting push of tags: the book links them, so they never move "
                        "(CLAUDE.md, Workflow 4).")
    return None


def bless_verdict(command):
    blessed = any(
        name in command.env and (values is None or command.env[name] in values)
        for name, values in BLESSES.items()
    )
    if blessed or command.words[:3] == ("cargo", "insta", "accept"):
        return "ask", ("This rewrites a source of truth (include/flora.h or an insta snapshot). The "
                       "header only grows and the portable fixture is written once: confirm the "
                       "change is deliberate.")
    return None


def verdict(command):
    parsed = git(command)
    by_git = {"tag": tag_verdict, "push": push_verdict}
    from_git = by_git[parsed[1]](parsed[2]) if parsed and parsed[1] in by_git else None
    return from_git or bless_verdict(command)


def main():
    payload = json.load(sys.stdin)
    text = payload.get("tool_input", {}).get("command", "")
    verdicts = [v for v in map(verdict, commands(text, payload.get("cwd", "."))) if v]
    chosen = next((v for kind in ("deny", "ask") for v in verdicts if v[0] == kind), None)
    if chosen:
        decide(*chosen)


if __name__ == "__main__":
    main()
