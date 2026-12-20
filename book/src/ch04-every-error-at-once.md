# Every error at once

*Code at [`ch04`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch04). · [Contents](../TOC.md)*

You've written a species by hand and got three numbers wrong. A checker that stops at the first
mistake tells you about one. You fix it, run again, and meet the second. Then the third. Each round
trip is cheap, but it's the kind of cheap that wears you down.

The range checks in this chapter report every bad field in one go. "Done" was one layer of `form`,
`{"depth":14,"angle":-1,"kids":3}`, coming back as exactly two messages, the depth one first:

```text
form.depth = 14 is outside the hard range 1–12.
form.angle = -1 is outside the hard range 0–120.
```

`kids: 3` is fine, so it says nothing. The work happens in one method that the
[`fields!` macro](ch03-say-each-field-once.md) writes for every module.

## One signature

Here's the signature the macro writes for `Form`, with `$sparse` and `Self` filled in:

**`crates/flora-core/src/species/fields.rs`** (expanded for `Form`, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch04/crates/flora-core/src/species/fields.rs))

```rust
pub fn with(&self, sparse: &SparseForm) -> Result<Form, Vec<String>>
```

Read it left to right. `&self` is the `form` you have so far, borrowed, not changed. `sparse` is what
one layer of a species says about `form`, also borrowed. What comes back is a new `Form` with the
layer's fields laid on top, or a list of messages, one per bad value.

There's no `&mut self` anywhere. `with` never edits the module it's called on; it returns a new one.
That's the shape the whole species is built from: a later chapter resolves the core, the class and
the species file as a fold over layers, each step one call to `with` that hands its result to the
next. A method that mutated in place couldn't be folded like that, and it would leave you wondering
what state the old value is in after a failure. Here the old value is exactly what it was.

The error type is a plain `Vec<String>`. The messages are the product, written as full sentences
for the person who wrote the species, so there's nothing to gain from an error enum yet.

[Chapter 1](ch01-a-workspace-and-one-binary.md#one-exit-path) used `?` to carry a failure straight
out of the sampler's `run`. Right tool there, wrong one here.

## Why not `?`

`?` stops. It returns the first `Err` it meets
([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)), and the
rest of the function never runs. That's what you want when the next step needs the last one's value:
you can't parse a file you couldn't read.

Range checks aren't like that. Whether `depth` is in range tells you nothing about `angle`. Each
check needs only its own value, so there's no reason to skip the second because the first failed.
Stopping early would just hide information you already have.

The same idea, with stopping instead of collecting, is pattern [P5], "Parse, don't validate", in
bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#5-parse-dont-validate).
It checks untrusted input once, at the boundary, and turns it into types the rest of the program can
trust. Its version uses `collect::<Result<Vec<_>, _>>()?`, which stops at the first bad argument.
For a few command-line flags that's fine. For a species file with nearly thirty fields, you want them all.

And it's a `Result`, not a panic. [RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
draws the line: a panic is for a bug, a state your code promised never to reach. A depth of 14 in a
hand-written file isn't a bug; it's Tuesday. The caller gets it back as a value and decides what to
do, which for `sampler` means printing it and exiting 1.

## Collect, then decide

Here's `with` as the macro writes it:

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch04/crates/flora-core/src/species/fields.rs))

```rust
            /// Applies one layer's fields on top of these.
            ///
            /// - `sparse`: the fields the layer sets.
            ///
            /// Returns the merged fields, or one message per value outside its hard range.
            pub fn with(&self, sparse: &$sparse) -> Result<Self, Vec<String>> {
                let errors: Vec<String> = [$(fields!(@check $module, $json, $type, sparse.$field $(, $lo, $hi)?)),+]
                    .into_iter()
                    .flatten()
                    .collect();
                match errors.is_empty() {
                    true => Ok(Self { $($field: sparse.$field.map(|v| fields!(@from v, $type $(, $lo)?)).unwrap_or(self.$field),)+ }),
                    false => Err(errors),
                }
            }
```

The first step builds an array with one element per field line. `$( … ),+` repeats the `@check` call
once per field, so for `form` the array has twelve elements, each an `Option<String>`: `Some` with a
message if the field is bad, `None` if it's fine or the layer didn't set it. The array's length is
fixed by the macro at compile time, so nothing is allocated until the end.

Then a pipeline. `into_iter()` walks the array by value. `flatten()` does the interesting part: an
`Option` is itself an iterator of zero or one items, so flattening an iterator of options drops every
`None` and unwraps every `Some`. `collect()` gathers what's left into a `Vec<String>`. Three calls,
no loop, no `let mut errors = Vec::new()` with a `push` in an `if`. The messages come out in the
order the fields are declared, whatever order the file wrote them in.

The second step is a `match` on whether that list is empty. If it is, a struct literal builds the new
module in one expression, each field either the layer's value, narrowed by `@from`, or the one below
(`unwrap_or(self.$field)`). If it isn't, the messages go back and no `Form` is built at all.

That makes `with` all or nothing. In the "done" case, `kids: 3` was valid, yet it isn't applied: the
layer failed, so there's no merged module for it to land in. You can't get half a layer by
accident, because the type has no room for one. `Ok` holds a whole `Form`; `Err` holds messages and
nothing else.

### The same check in JavaScript

The same generator in JavaScript also collects every error instead of stopping. Its resolver walks
the fields, checks each value, and either records a message or writes the value into the species:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
        if(!typeOk(f,v)){errors.push(ln+': '+path+' = '+JSON.stringify(v)+' is not a valid '+f.type+(f.type==='enum'?' ('+f.hard.join(', ')+')':'')+'.');continue}
        if(!inHard(f,v)){errors.push(ln+': '+path+' = '+v+' is outside the hard range '+f.hard[0]+'–'+f.hard[1]+'.');continue}
        R[m][k]=v;prov[path]=ln;
      }
    }
  }
  // …
  return{R,prov,errors,info,warnings:adv.warnings,alien:adv.alien};
```

The idea is the same; the shape isn't. `R` is filled in place, field by field, so when a layer has a
bad value its good values are already written. The function returns the half-applied species *and*
the errors, side by side, and every caller has to remember to look at `errors.length` before
trusting `R`.

`Result` turns that convention into a type. A caller of `with` can't get at a `Form` without
matching `Ok`, and in the `Err` arm there's no `Form` to misuse. The check the JS leaves to
discipline, the Rust compiler does on every call.

## The check

Each element of that array comes from one of two internal rules, picked by whether the field line
has a range:

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch04/crates/flora-core/src/species/fields.rs))

```rust
    (@check $module:literal, $json:literal, $type:ty, $value:expr, $lo:literal, $hi:literal) => {
        $value.and_then(|v: f64| match ((($lo as f64)..=($hi as f64)).contains(&v), (v as $type) as f64 == v) {
            (false, _) => Some(format!("{}.{} = {} is outside the hard range {}–{}.", $module, $json, v, $lo, $hi)),
            (true, false) => Some(format!("{}.{} = {} is not a whole number.", $module, $json, v)),
            (true, true) => None,
        })
    };
    (@check $module:literal, $json:literal, $type:ty, $value:expr) => {
        None::<String>
    };
```

The second rule is for fields without a range, like `phyllo` or `domes`. Serde already refused any
value of the wrong type for those, so there's nothing left to check. It still has to produce an
element for the array, and `None::<String>` spells out its type. For `wood`, whose two fields have no
ranges, that turbofish is the only place in the whole array where `String` is written.

The first rule is for numbers. `$value` is the layer's `Option<f64>`, and `and_then` runs the closure
only if the layer set the field: a missing key or a `null` stays `None` and costs nothing. The
closure returns an `Option<String>` of its own, and `and_then` passes it through. It's a new value
built from the old one, with no flag to set and read back.

Inside, the closure asks two questions about `v` and matches on both answers at once. Is it inside
the hard range, an inclusive `RangeInclusive<f64>` built from the line's literals? And does it
survive a round trip through the field's own type? For a `u32` field, `6.5 as u32` is `6`, and `6.0`
isn't `6.5`, so the answer is no. For an `f64` field the round trip is the identity, so the second
question is always yes and only the range matters.

The order of the arms is the order of the questions: a value outside the range is reported as that,
and only one inside it gets asked whether it's whole. The `_` in the first arm says so in the
pattern itself.

The range literals are cast with `as f64` because a line may write them as integers (`1..=12`) or
floats (`0.3..=1`). `$lo` and `$hi` also go into the message exactly as the field line spells
them, which is why it reads `1–12` and not `1.0–12.0`.

This check didn't always ask two questions.

> **Review lesson: when a value can fail two ways, ask both questions in one `match`**
>
> Once the sparse twin read every number as `f64`, a range check alone let `6.5` through for
> `depth`, and the cast after it would have quietly made it `6`. A `filter` then a `map` can only say
> one thing about a value.
>
> **Before:** **`crates/flora-core/src/species/fields.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/fields.rs))
>
> ```rust
>     (@check $module:literal, $json:literal, $value:expr, $lo:literal, $hi:literal) => {
>         $value
>             .filter(|v| !(($lo as f64)..=($hi as f64)).contains(&(*v as f64)))
>             .map(|v| format!("{}.{} = {} is outside the hard range {}–{}.", $module, $json, v, $lo, $hi))
>     };
> ```
>
> **After:** **`crates/flora-core/src/species/fields.rs`** at `part1-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-review/crates/flora-core/src/species/fields.rs))
>
> ```rust
>     (@check $module:literal, $json:literal, $type:ty, $value:expr, $lo:literal, $hi:literal) => {
>         $value.and_then(|v: f64| match ((($lo as f64)..=($hi as f64)).contains(&v), (v as $type) as f64 == v) {
>             (false, _) => Some(format!("{}.{} = {} is outside the hard range {}–{}.", $module, $json, v, $lo, $hi)),
>             (true, false) => Some(format!("{}.{} = {} is not a whole number.", $module, $json, v)),
>             (true, true) => None,
>         })
>     };
> ```
>
> A tuple of answers lays out every combination, the compiler checks they're all covered, and the
> arm order says which message wins. It's still one expression returning a new `Option`, so the
> check stays a single element of the array.

That's what makes `@from`'s cast in `with`'s success arm safe: as
[Chapter 3](ch03-say-each-field-once.md#optional-pieces) promised, it only runs once every number has
passed both questions, so there's no fraction to drop and no negative to clamp.

## What a `Form` promises

Put the pieces together and you get [P5]'s promise, in this crate's terms. JSON never becomes a
`Form` directly: as [Chapter 3](ch03-say-each-field-once.md#two-structs-two-directions) showed,
`Form` doesn't even implement `Deserialize`. The only way from a species file to a `Form` is a
`SparseForm` going through `with`, and `with` only returns `Ok` when every value is in range and of
the right kind. So code that holds a resolved `Form` doesn't check `depth` again. It's between 1 and
12 because it couldn't have got there otherwise.

The promise covers input, not every line of Rust. `Form`'s fields are `pub`, so code inside the
program could still write `Form { depth: 99, ..Form::default() }`. That's a choice the program makes
about itself, not something a species file can do, and the struct update syntax the tests lean on is
worth more than a constructor wall around nine floats, two ints and an enum.

One `with` checks one module of one layer. A species file has five modules, and a mistake in
`world` shouldn't hide one in `form`. Combining several of these `Result`s so their messages add up
instead of the first one winning is the [next chapter's](ch05-a-species-file.md) job, and it uses
the same collect-then-decide shape, one level up.

## Running it

The "done" case as a species file, with the fields in a different order:

```console
$ cat two.json
{
  "class": "experimental",
  "form": { "angle": -1, "kids": 3, "depth": 14 }
}
$ cargo run -q --bin sampler -- two.json
form.depth = 14 is outside the hard range 1–12.
form.angle = -1 is outside the hard range 0–120.
$ echo $?
1
```

Two lines, `depth` first even though the file wrote `angle` first: the array in `with` follows the
field lines, not the file. `kids` is valid and stays quiet. Nothing went to stdout, because there's
no resolved species to print.

Now the edges:

```console
$ cat edges.json
{
  "class": "herb",
  "form": { "depth": 12.5, "kids": 9, "curl": -60 }
}
$ cargo run -q --bin sampler -- edges.json
form.depth = 12.5 is outside the hard range 1–12.
form.kids = 9 is outside the hard range 2–8.
$ echo $?
1
```

`12.5` is both fractional and too big, and the first arm of the `match` wins: it's out of range. `9`
is whole but one child too many. `curl` sits exactly on its lower bound, and since `..=` includes
both ends, it passes without a word. Three fields, two messages, one run.

---

Next: [Chapter 5, A species file](ch05-a-species-file.md) · [Contents](../TOC.md)
