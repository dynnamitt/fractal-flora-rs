"""PreToolUse(Bash): the book links tags, so they never move or go away. Only real commands count,
never words inside quotes or heredocs. (Blesses run freely: commit-gate.py reads what they changed.)

    deny: git tag -f/-d; a forced, pruning, mirroring or deleting push that reaches tags; a fetch
          or pull that forces or prunes them; git update-ref on refs/tags/; a gh api write to
          git/refs/tags/; gh release delete --cleanup-tag
    ask:  a new tag outside part<N>[-impl|-simplify|-review], ch<NN>[-<suffix>] and
          book-<edition>-rev<N> (book-1stEd-rev0); git update-ref --stdin, which can't be read here
"""

import json
import re
import sys

from shell import commands, git, option_value, options_and_operands

TAG_NAME = re.compile(r"part[0-9]+(-impl|-simplify|-review)?"
                      r"|ch[0-9]{2}(-[A-Za-z0-9][A-Za-z0-9._-]*)?"
                      r"|book-(1st|2nd|3rd|[0-9]+th)Ed-rev[0-9]+")
# `git tag` options that take a value, and the ones that list or check rather than create.
TAG_VALUE_OPTIONS = {"-m", "--message", "-F", "--file", "-u", "--local-user", "--cleanup", "--sort",
                     "--format", "--contains", "--no-contains", "--points-at", "--merged", "--no-merged"}
TAG_READ_OPTIONS = {"-l", "--list", "-v", "--verify", "-n", "--contains", "--no-contains",
                    "--points-at", "--merged", "--no-merged", "--column", "--sort", "--format"}
PUSH_VALUE_OPTIONS = {"--repo", "--receive-pack", "--exec", "-o", "--push-option", "--recurse-submodules"}
# `git push` options that overwrite or delete what the refspecs name on the remote.
PUSH_REWRITE_OPTIONS = {"-f", "--force", "--force-with-lease", "--force-if-includes",
                        "-d", "--delete", "--prune"}
FETCH_VALUE_OPTIONS = {"--depth", "--deepen", "--shallow-since", "--shallow-exclude", "-j", "--jobs",
                       "-o", "--server-option", "--upload-pack", "--refmap", "--negotiation-tip",
                       "--filter", "-s", "--strategy", "-X", "--strategy-option", "--cleanup"}
# `gh api` options that take a value (and -R, for `gh release`), and the ones that carry a body:
# with one of those and no method, gh sends a POST.
GH_BODY_OPTIONS = {"-f", "--raw-field", "-F", "--field", "--input"}
GH_VALUE_OPTIONS = GH_BODY_OPTIONS | {"-X", "--method", "-H", "--header", "-q", "--jq", "-t", "--template",
                                      "-p", "--preview", "--hostname", "--cache", "-R", "--repo"}
GH_TAG_ENDPOINT = re.compile(r"git/refs?/tags(/|$)")
NEVER_MOVE = "Tags never move or go away, because the book links them (book/CLAUDE.md)."


def decide(decision, reason):
    print(json.dumps({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": decision,
        "permissionDecisionReason": reason,
    }}))
    sys.exit(0)


def name_of(option):
    return option.split("=", 1)[0]


def reaches_tags(ref):
    return ref.startswith(("refs/tags/", "tags/", "refs/*")) or TAG_NAME.fullmatch(ref) is not None


def refspecs_of(operands):
    """The refspecs after the remote, with the pair `tag <name>` written out as `refs/tags/<name>`."""

    def walk(words):
        match words:
            case ["tag", name, *rest]:
                return [f"refs/tags/{name}", *walk(rest)]
            case [word, *rest]:
                return [word, *walk(rest)]
            case _:
                return []

    return walk(operands[1:])


def rewrites_tags(rewrites_all, names_every_tag, refspecs):
    """Whether tags are overwritten or deleted: by an option that holds for every ref, or by a
    tag's own `+` or `:` refspec."""
    tag_refspecs = [r for r in refspecs if reaches_tags(r.lstrip("+").split(":")[-1])]
    return bool(rewrites_all and (names_every_tag or tag_refspecs)
                or any(refspec.startswith(("+", ":")) for refspec in tag_refspecs))


def tag_verdict(args):
    options, operands = options_and_operands(args, TAG_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    if names & {"-f", "--force", "-d", "--delete"}:
        return "deny", f"{NEVER_MOVE} Fix forward in a new commit and give it a new tag."
    creating = operands and not names & TAG_READ_OPTIONS
    if creating and not TAG_NAME.fullmatch(operands[0]):
        return "ask", (f"Tag {operands[0]} isn't one of part<N>[-impl|-simplify|-review], "
                       "ch<NN>[-<suffix>] or book-<edition>-rev<N> (book/CLAUDE.md).")
    return None


def push_verdict(args):
    options, operands = options_and_operands(args, PUSH_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    if "--mirror" in names or rewrites_tags(
            names & PUSH_REWRITE_OPTIONS, names & {"--tags", "--follow-tags"}, refspecs_of(operands)):
        return "deny", f"This push could move or delete tags on the remote. {NEVER_MOVE}"
    return None


def fetch_verdict(args):
    options, operands = options_and_operands(args, FETCH_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    refspecs = refspecs_of(operands)
    if (names & {"-P", "--prune-tags"}
            or rewrites_tags(names & {"-f", "--force"}, names & {"-t", "--tags"}, refspecs)
            or rewrites_tags(names & {"-p", "--prune"}, False, refspecs)):
        return "deny", f"This fetch could move or delete local tags. {NEVER_MOVE}"
    return None


def update_ref_verdict(args):
    options, operands = options_and_operands(args, {"-m"})
    if operands and reaches_tags(operands[0]):
        return "deny", f"This writes or deletes a tag directly. {NEVER_MOVE}"
    if "--stdin" in options:
        return "ask", f"The refs that git update-ref reads from stdin can't be checked here. {NEVER_MOVE}"
    return None


def gh_verdict(args):
    options, operands = options_and_operands(args, GH_VALUE_OPTIONS)
    names = {name_of(option) for option in options}
    implied = "POST" if names & GH_BODY_OPTIONS else "GET"
    # `-X=DELETE` keeps its `=` in the parser; gh drops it.
    method = [implied, *option_value(options, "-X", "--method")][-1].lstrip("=").upper()
    match operands:
        case ["api", endpoint, *_] if GH_TAG_ENDPOINT.search(endpoint) and method not in {"GET", "HEAD"}:
            return "deny", f"This {method} would change a tag on GitHub. {NEVER_MOVE}"
        case ["release", "delete", *_] if "--cleanup-tag" in names:
            return "deny", f"--cleanup-tag deletes the release's tag. {NEVER_MOVE}"
        case _:
            return None


GIT_VERDICTS = {"tag": tag_verdict, "push": push_verdict, "fetch": fetch_verdict,
                "pull": fetch_verdict, "update-ref": update_ref_verdict}


def verdict(command):
    if command.words[:1] == ("gh",):
        return gh_verdict(command.words[1:])
    parsed = git(command)
    return GIT_VERDICTS[parsed[1]](parsed[2]) if parsed and parsed[1] in GIT_VERDICTS else None


def main():
    payload = json.load(sys.stdin)
    text = payload.get("tool_input", {}).get("command", "")
    verdicts = [v for v in map(verdict, commands(text, payload.get("cwd", "."))) if v]
    chosen = next((v for kind in ("deny", "ask") for v in verdicts if v[0] == kind), None)
    if chosen:
        decide(*chosen)


if __name__ == "__main__":
    main()
