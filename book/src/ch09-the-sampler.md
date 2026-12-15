# The sampler

*Code at [`ch09`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch09).*

Every chapter so far has ended the same way: run `sampler` on a file and read what comes back. You've
seen it print a resolved species, refuse a misspelt key, list two range mistakes, and grumble about a
herb that curls too much. This chapter is about the program itself, the contract it keeps with whoever
runs it. Three questions, really. What goes to stdout? What goes to stderr? And what does the exit code
say?

"Done" was two runs. The sunflower resolves with no advice: exit 0, stderr empty. A file with two bad
fields gives two lines and exit 1, and stdout stays empty:

```rust
assert_eq!((code, out.as_str()), (1, ""));
```

That empty string is half the point.

## Three outcomes

[Chapter 1](ch01-a-workspace-and-one-binary.md#one-exit-path) set up the shape: `main` returns
`ExitCode`, `run` returns a `Result`, and the one `match` between them is the only place the program
stops. Here's the whole table of what that `match` can produce:

| exit | stdout | stderr | when |
|---|---|---|---|
| 0 | the resolved species | advice, often nothing | the species resolved |
| 1 | nothing | every message | the file can't be read, isn't valid JSON, or breaks a range |
| 2 | nothing | the usage line | not exactly one argument |

Exit 0 holds even when there's advice. A warning says the plant is odd, not that it's broken, and
odd plants are allowed. A script that checks `$?` should go on with an alien species, because there
is a species to go on with.

Exit 1 lumps three failures together: a missing file, a shape mistake from serde, and range mistakes
from the checks ([Chapter 5](ch05-a-species-file.md#two-kinds-of-mistake) has the last two as
`SpecError`). To a script they're the same answer: this file isn't a usable species. The message
tells a person which kind it was. Exit 2 is different because the fault isn't in any file. The
command line itself was wrong, and no file was even opened.

## Two streams

stdout carries one thing: the species, as one JSON document. Everything meant for a person goes to
stderr, whether it's an error, the usage line or advice. That rule is what makes the output usable
by something other than your eyes. Redirect stdout to a file, and the file holds JSON and nothing
else. Pipe it into another program, and the advice still lands on your terminal instead of breaking
the parse at the other end.

`main` is where the split happens:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch09/crates/flora-core/src/bin/sampler.rs))

```rust
/// What a successful run prints: data on stdout, advice for people on stderr.
struct Sampled {
    out: String,
    err: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(Sampled { out, err }) => {
            print!("{out}");
            eprint!("{err}");
            ExitCode::SUCCESS
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}
```

`Sampled` names the two streams of a good run. `run` fills both and never prints; `main` prints and
never decides.

Look at the macros. The success arm uses `print!` and `eprint!`, with no `ln`, because each string
already ends in its own newline: `out` gets one appended, and every advice line is formatted with
`\n` at its end. That has a quiet payoff. When there's no advice, `err` is the empty string, and
`eprint!` writes nothing at all. A clean species leaves stderr truly empty, not one blank line, so a
test can compare it with `""` and a person sees nothing to worry about.

The error arm uses `eprintln!`, because there the message carries no newline of its own. A
`SpecError` with three range mistakes joins them with `"\n"` between, not after, so `eprintln!` adds
the last one. Either way, every line on stderr ends exactly once.

## Writing the species back out

What goes to stdout is a `Resolved`, the species after every layer has had its say
([Chapter 7](ch07-layers.md)):

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch09/crates/flora-core/src/species/mod.rs))

```rust
/// A species with every field set, after all its layers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resolved {
    /// The species' id, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The class.
    pub class: Class,
    /// Relative rules.
    pub form: Form,
    /// Absolute rules.
    pub world: World,
    /// Natural noise.
    pub noise: Noise,
    /// Joints and taper.
    pub wood: Wood,
    /// The foliage and its fields.
    pub foliage: Foliage,
}
```

`#[derive(Serialize)]` writes the fields in the order they're declared, which is why the output reads
top to bottom like a species file: id, class, the four field modules, foliage. The names inside come
from attributes you've already met: the modules' `rename` to `lenSide` and friends
([Chapter 3](ch03-say-each-field-once.md#two-structs-two-directions)), the enums' lowercase names
([Chapter 2](ch02-named-choices.md#what-derive-writes-for-you)), and foliage written flat with its
`kind` ([Chapter 6](ch06-fields-that-depend-on-a-kind.md#one-flat-object-out)).

The one new attribute is `skip_serializing_if`. A species without an id would otherwise print
`"id": null`. That would even read back, since a missing key and `null` are both `None` to the
sparse struct, but it's a line that says nothing. Skipping it keeps the output to what the species
actually has.

The JSON text comes from one call in `run`:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch09/crates/flora-core/src/bin/sampler.rs))

```rust
let out =
    serde_json::to_string_pretty(&resolved).expect("a resolved species serializes") + "\n";
```

`to_string_pretty` takes `&T` where `T: ?Sized + Serialize`, and returns
`serde_json::Result<String>`. It borrows: `resolved` is only read, and it's still there afterwards if
anything wants it. "Pretty" means two-space indents and one field per line. `to_string` would write
the same data on one line, which is fine for a machine and miserable for a diff.

Why a `Result`? Serializing can fail in serde's model. A hand-written `Serialize` may decide to return
an error, and `serde_json` gives up on a map whose keys can't be written as strings. `Resolved` has neither: its impl is
derived all the way down, over numbers, bools and enums, with no maps anywhere. So an `Err` here
wouldn't be bad input. It would be a bug in this crate, and that's what `expect` is for
([RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)). Its message
states the invariant rather than the symptom: if it ever fires, you learn which promise broke.

Then `+ "\n"`. That's `String + &str`, and `Add` for `String` takes the left side by value. The
`String` that `to_string_pretty` returned moves into the addition, gets the newline pushed onto its
own buffer, and comes out as `out`. No copy, and no `let mut` to append to.

## Output that reads back

There's a stronger promise hiding in "stdout is a species": it's a species *file*. Save it, hand it
back to `sampler`, and you get the same species again, byte for byte.

That isn't luck. The resolved structs and the sparse ones are written by the same macro line, so they
share every field name. The enums read and write the same lowercase words. And resolving is
idempotent: the class layer fills in its defaults first, then the saved file overrides every one of
them, because it now names every field. A layer that says everything leaves nothing for the layers
below it to say.

The promise wasn't always kept. Back when the resolved species still carried a bark (you watched it
go in [Chapter 5](ch05-a-species-file.md#keys-read-and-dropped)), the bark broke it.

> **Review lesson: what a program prints should be input it accepts**
>
> The resolved species wrote its bark as a bare string, `"bark": "smooth"`, but a species file
> writes `"bark": { "kind": "smooth" }`. Save a run and feed it back, and `sampler` refused its own
> output: `invalid type: string "smooth", expected struct SparseBark at line 34 column 18`.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/mod.rs))
>
> ```rust
> /// The bark a layer picks.
> #[derive(Clone, Debug, Default, PartialEq, Deserialize)]
> #[serde(deny_unknown_fields)]
> pub struct SparseBark {
> // …
>     /// Joints and taper.
>     pub wood: Wood,
>     /// The bark kind.
>     pub bark: BarkKind,
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
> /// The bark a layer picks.
> #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
> #[serde(deny_unknown_fields)]
> pub struct SparseBark {
> // …
>     /// Joints and taper.
>     pub wood: Wood,
>     /// The bark kind, written `{"kind": …}` as a layer writes it.
>     #[serde(serialize_with = "bark_as_layer")]
>     pub bark: BarkKind,
> // …
>
> /// Writes the bark the way a species layer does, so a resolved species reads back as one.
> fn bark_as_layer<S: serde::Serializer>(kind: &BarkKind, serializer: S) -> Result<S::Ok, S::Error> {
>     SparseBark { kind: Some(*kind) }.serialize(serializer)
> }
> ```
>
> The bark is now written through the very type it's read with, so the two directions can't
> disagree. And a saved run is a species file again: you can tweak one value in it and run it
> through.

That serializer is the one Chapter 5 deleted along with the bark. The rule outlived it: everything
still in `Resolved` reads back with plain derives, and the run below checks it.

## Running it

The sunflower, saved and fed back:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > sunflower-resolved.json
$ echo $?
0
$ cargo run -q --bin sampler -- sunflower-resolved.json | diff - sunflower-resolved.json
$ echo $?
0
```

Nothing on the terminal from the first run: the JSON went to the file, and a sunflower has no advice.
The second run read a file that spells out all two dozen fields, and `diff` stayed quiet. The `name` from the original is gone, read and dropped the first time round; everything the
mesh will need survived.

Now a herb that curls too much, with stdout going to a file:

```console
$ cat leaner.json
{
  "id": "leaner",
  "class": "herb",
  "form": { "curl": 12 }
}
$ cargo run -q --bin sampler -- leaner.json > leaner-resolved.json
warning: form.curl = 12 is outside the natural herb or flower range -10–10.
alien: form.curl = 12 (no natural class goes there)
$ echo $?
0
$ head -4 leaner-resolved.json
{
  "id": "leaner",
  "class": "herb",
  "form": {
$ cargo run -q --bin sampler -- leaner-resolved.json > /dev/null
warning: form.curl = 12 is outside the natural herb or flower range -10–10.
alien: form.curl = 12 (no natural class goes there)
```

The advice stayed on the terminal while the file got clean JSON. Run the saved file again and the same
two lines come back: advice reads only the resolved species, and the resolved species is all there
in the file.

Last, a file that doesn't resolve:

```console
$ cat broken.json
{
  "class": "herb",
  "form": { "depth": 0 },
  "world": { "light": 2 }
}
$ cargo run -q --bin sampler -- broken.json > broken-resolved.json
form.depth = 0 is outside the hard range 1–12.
world.light = 2 is outside the hard range -1–1.5.
$ echo $?
1
$ wc -c < broken-resolved.json
0
```

Both mistakes, one run, exit 1, and zero bytes on stdout. The shell still created the file, but
there's nothing in it to mistake for a species.

That's Part I. A species goes in as JSON, gets checked, layered and advised on, and comes back out
whole. Part II gives `sampler` one more output, a mesh written beside the input as `species.obj`.
stdout and stderr keep the jobs they have now.
