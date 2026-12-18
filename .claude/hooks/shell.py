"""A Bash tool call, read the way the shell reads it: one `Command` per simple command, its words
unquoted, so a phrase inside a quoted message or a heredoc is never mistaken for a command.

It's a guard's reading, not a shell: no expansion, and `$( … )` is read as commands of its own.
"""

import os
import re
import shlex
from dataclasses import dataclass
from functools import reduce

# Characters that make up operators: a run of them is one token, a separator or a redirection.
OPERATOR_CHARACTERS = ";&|()<>\n"
# `NAME=value` in front of a command.
ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=")
# `<<EOF`, `<<-EOF`, `<<'EOF'`, `<< "EOF"`: a heredoc's marker and its delimiter.
HEREDOC = re.compile(r"<<-?[ \t]*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")
# Options of git itself that take a value, before the subcommand.
GIT_VALUE_OPTIONS = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--exec-path"}


@dataclass(frozen=True)
class Command:
    """One simple command: its words, without redirections or the `NAME=value` in front of
    it; those assignments; the directory it runs in, after any `cd` earlier in the call; and
    its heredoc's body, which is what `-F -` or `cat` reads."""

    words: tuple
    env: dict
    cwd: str
    stdin: str


def is_operator(token):
    return token != "" and all(character in OPERATOR_CHARACTERS for character in token)


def is_redirection(token):
    return is_operator(token) and ("<" in token or ">" in token)


def split_heredocs(text):
    """The text with each heredoc's body taken out, and the bodies in the order they appear."""
    lines = text.split("\n")

    def walk(index, kept, bodies):
        if index >= len(lines):
            return kept, bodies
        delimiters = [match.group(2) for match in HEREDOC.finditer(lines[index])]
        taken, after = take_bodies(lines, index + 1, delimiters, [])
        return walk(after, kept + [lines[index]], bodies + taken)

    kept, bodies = walk(0, [], [])
    return "\n".join(kept), bodies


def take_bodies(lines, index, delimiters, taken):
    """Each heredoc's body in turn, from `index` to its delimiter's line, and where the last ends."""
    if not delimiters:
        return taken, index
    closing = next(
        (end for end in range(index, len(lines)) if lines[end].strip() == delimiters[0]),
        len(lines),
    )
    return take_bodies(lines, closing + 1, delimiters[1:], taken + ["\n".join(lines[index:closing])])


def tokens(text):
    """The shell's words and operators. Unbalanced quotes fall back to splitting on whitespace,
    so a guard still sees something."""
    lexer = shlex.shlex(text, posix=True, punctuation_chars=OPERATOR_CHARACTERS)
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    try:
        return list(lexer)
    except ValueError:
        return text.split()


def simple_commands(all_tokens):
    """The tokens cut at each separator, as (words, whether it reads a heredoc). A redirection
    and its target are dropped: `> notes.txt` and `<<EOF` aren't arguments."""

    def step(state, token):
        found, words, heredoc, skip = state
        if skip:
            return found, words, heredoc, False
        if is_redirection(token):
            return found, words, heredoc or token.startswith("<<"), True
        if is_operator(token):
            return found + ([(words, heredoc)] if words else []), [], False, False
        return found, words + [token], heredoc, False

    found, words, heredoc, _ = reduce(step, all_tokens, ([], [], False, False))
    return found + ([(words, heredoc)] if words else [])


def assignments(words):
    """The `NAME=value` words at the front, as a dict, and how many there were."""
    count = next((index for index, word in enumerate(words) if not ASSIGNMENT.match(word)), len(words))
    return dict(word.split("=", 1) for word in words[:count]), count


def command_of(words, cwd, stdin):
    """One Command, with `NAME=value`, `env NAME=value` and `export NAME=value` read as its env."""
    env, count = assignments(words)
    rest = words[count:]
    if rest[:1] == ["env"]:
        more, more_count = assignments(rest[1:])
        env, rest = {**env, **more}, rest[1 + more_count:]
    if rest[:1] == ["export"]:
        env = {**env, **assignments(rest[1:])[0]}
    return Command(tuple(rest), env, cwd, stdin)


def commands(text, cwd):
    """Every simple command in a Bash tool call, in order."""
    kept, bodies = split_heredocs(text)

    def step(state, simple):
        built, directory, bodies = state
        words, heredoc = simple
        stdin, bodies = (bodies[0], bodies[1:]) if heredoc and bodies else ("", bodies)
        command = command_of(words, directory, stdin)
        moved = (
            os.path.normpath(os.path.join(directory, os.path.expanduser(command.words[1])))
            if command.words[:1] == ("cd",) and len(command.words) > 1 else directory
        )
        return built + [command], moved, bodies

    return reduce(step, simple_commands(tokens(kept)), ([], cwd, bodies))[0]


def git(command):
    """A git command as (the directory it runs in, its subcommand, the subcommand's words), or
    None for anything else."""
    if command.words[:1] != ("git",):
        return None

    def walk(index, directory):
        if index >= len(command.words):
            return None
        word = command.words[index]
        if word in GIT_VALUE_OPTIONS and index + 1 < len(command.words):
            value = command.words[index + 1]
            moved = os.path.normpath(os.path.join(directory, value)) if word == "-C" else directory
            return walk(index + 2, moved)
        if word.startswith("-"):
            return walk(index + 1, directory)
        return directory, word, command.words[index + 1:]

    return walk(1, command.cwd)


def options_and_operands(words, value_options):
    """A subcommand's words as (its options, a valued one written `-m=…`; its operands).
    `value_options` names the options that take a value. Short flags may be bundled (`-am`); in a
    bundle, a value option takes the rest of the word, or else the next word."""

    def walk(index, options, operands):
        if index >= len(words):
            return options, operands
        word = words[index]
        if word == "--":
            return options, operands + list(words[index + 1:])
        if word.startswith("--"):
            name = word.split("=", 1)[0]
            if "=" not in word and name in value_options and index + 1 < len(words):
                return walk(index + 2, options + [f"{name}={words[index + 1]}"], operands)
            return walk(index + 1, options + [word], operands)
        if word.startswith("-") and len(word) > 1:
            flags = [f"-{letter}" for letter in word[1:]]
            valued = next((at for at, flag in enumerate(flags) if flag in value_options), None)
            if valued is None:
                return walk(index + 1, options + flags, operands)
            inline = word[2 + valued:]
            value, step = (inline, 1) if inline else (
                (words[index + 1], 2) if index + 1 < len(words) else ("", 1))
            return walk(index + step, options + flags[:valued] + [f"{flags[valued]}={value}"], operands)
        return walk(index + 1, options, operands + [word])

    return walk(0, [], [])


def option_value(options, *names):
    """The values of the named options, in order: `-m=one` gives `one`."""
    return [option.split("=", 1)[1] for option in options if option.split("=", 1)[0] in names and "=" in option]
