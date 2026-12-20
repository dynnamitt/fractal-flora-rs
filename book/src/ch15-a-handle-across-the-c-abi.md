# A handle across the C ABI

*Code at [`ch15`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch15). · [Contents](../TOC.md)*

[Chapter 14](ch14-one-field-at-a-time.md) made a species you can build in code: `Species::new`, then
`with_number` for each field, every call handing back a new `Species` or a `FieldError` that says
why not. That's a fine API for Rust. The client in this part isn't Rust, though. It's a Zig app, and
Zig talks to libraries the way C does.

C has none of what makes the Rust API pleasant. No `Result`, no enums that carry data, no `String`,
no lifetimes, no idea who owns what. What C does have is pointers, integers and `double`. So the job
is to say everything `Species` says in those three, without letting C break anything the core
promises.

The shape this chapter lands on looks like any C library you've used: an opaque pointer you get
from `init` and give back to `fini`, integer ids for classes and fields, a setter that answers with a
status code, a getter, and a function that hands you the last error's text. raylib and flecs, the two
C libraries the client is built on, work the same way.

"Done" meant a herb set to depth 14 answers like this:

```rust
assert_eq!(herb.set(FloraField::FORM_DEPTH, 14.0), FloraStatus::OUT_OF_RANGE);
```

and then its error text is Part I's own `form.depth = 14 is outside the hard range 1–12.`, and the
depth reads back as it was before.

## A second crate

The C API gets a crate of its own, `flora-ffi`, beside `flora-core` in the workspace. It holds no
geometry and no validation: every check is the core's, and this crate only translates.

**`crates/flora-ffi/Cargo.toml`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/Cargo.toml))

```toml
[lib]
# staticlib for the client to link; rlib so `cargo test` can run the tests.
crate-type = ["staticlib", "rlib"]

[dependencies]
flora-core = { path = "../flora-core" }
```

`staticlib` makes cargo write `libflora_ffi.a`, an archive a C linker understands. It bundles
`flora-core`, serde_json and the parts of `std` they use, so the client links one file and needs no
Rust toolchain at run time.

## An opaque handle

Here's what C holds while it builds a species:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// A species being built from C. Opaque: C holds only the pointer `flora_species_init` gives.
pub struct FloraSpecies {
    /// The species as it stands: every set so far that was accepted.
    species: Species,
    /// The last refused set's message; `None` after a set that was accepted.
    error: Option<CString>,
}
```

There's no `#[repr(C)]` on it, and that's the point. Rust is free to lay the struct out however it
likes, because C never looks inside. C's side of it, generated from this file in
[chapter 17](ch17-beginning-cbindgen.md), is one line with no fields:

**`crates/flora-ffi/include/flora.h`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/include/flora.h))

```c
typedef struct FloraSpecies FloraSpecies;
// …
FloraSpecies *flora_species_init(FloraClass class_);
// …
void flora_species_fini(FloraSpecies *species);
```

A C compiler can pass a `FloraSpecies *` around but can't make one, copy one or read a field of one.
The only way to get the pointer is to ask for it, and the only thing to do with it is pass it back.

Making one and giving it back are a `Box` each way:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// A new species of `class` that sets nothing of its own; give it back with `flora_species_fini`.
///
/// Returns the species, or NULL when `class` is no class.
#[unsafe(no_mangle)]
pub extern "C" fn flora_species_init(class: FloraClass) -> *mut FloraSpecies {
    class.class().map_or(ptr::null_mut(), |class| {
        Box::into_raw(Box::new(FloraSpecies {
            species: Species::new(class),
            error: None,
        }))
    })
}

/// Gives a species back. NULL is fine.
///
/// # Safety
///
/// `species` is NULL or a pointer from `flora_species_init` not given back yet; it is not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_species_fini(species: *mut FloraSpecies) {
    // SAFETY: the caller gives back a pointer `Box::into_raw` made, once.
    unsafe { reclaim(species) }
}

/// Drops what `Box::into_raw` let go of; NULL is fine.
///
/// # Safety
///
/// `pointer` is NULL or came from `Box::into_raw` for a `T`, and is not used after.
unsafe fn reclaim<T>(pointer: *mut T) {
    // SAFETY: as the caller promises.
    drop(NonNull::new(pointer).map(|owned| unsafe { Box::from_raw(owned.as_ptr()) }));
}
```

`extern "C"` gives the function C's calling convention, and `#[unsafe(no_mangle)]` keeps its symbol
name as written, so the linker finds `flora_species_init` and not some hash-decorated Rust name. The
`unsafe(…)` around the attribute is Rust 2024's way of saying the attribute itself carries a risk:
two unmangled functions with the same name anywhere in a program is undefined behaviour, and the
compiler can't check that for you.

`Box::new` puts the species on the heap ([RPL 15.1](https://doc.rust-lang.org/book/ch15-01-box.html)),
and `Box::into_raw` turns the box into a plain pointer and stops Rust from dropping it. Ownership
hasn't vanished. It has moved to C, which is now responsible for handing it back exactly once.
`Box::from_raw` is the way back: it rebuilds the box, and the box's drop frees the species, its
`Species`, and its `CString`.

`reclaim` is generic over `T` because the next chapter gives back a mesh the same way. One unsafe
idiom, one function, one safety contract: [chapter 2](ch02-named-choices.md#a-name-for-messages)'s
rule about a phrase used in two places counts double when the phrase is `unsafe`. The body is an
`Option` pipeline rather than an `if`. `NonNull::new` turns NULL into `None`, `map` rebuilds the box
only when there is one, and `drop` ends it. NULL needs no branch because `None` has nothing to drop.

Notice which functions are `unsafe` to call. `flora_species_init` isn't: it takes a number by value,
and any number is fine. `flora_species_fini` is, because it trusts a pointer, and the `# Safety`
section says exactly what the caller must promise ([RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html)).
Each `unsafe` block inside has a `SAFETY:` comment saying which promise it leans on. That's the
whole discipline: write the contract down at the edge, and the inside stays ordinary Rust.

## Ids C can't get wrong

`flora_species_init` takes a `FloraClass`. The obvious Rust type for "one of six classes" is an enum,
and the obvious C type is an integer. Put a `#[repr(u32)]` enum in the signature and you'd get both
at once, with one catch: C can pass any `u32` at all, and a Rust enum holding a value that's no
variant is undefined behaviour. The very first `match` on it could do anything.

So the ids are newtypes over the integer instead:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// A class of plant, for `flora_species_init`.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraClass(pub u32);

impl FloraClass {
    /// Conifer.
    pub const CONIFER: FloraClass = FloraClass(0);
    /// Broadleaf tree.
    pub const BROADLEAF: FloraClass = FloraClass(1);
    /// Shrub.
    pub const SHRUB: FloraClass = FloraClass(2);
    /// Herb or flower.
    pub const HERB: FloraClass = FloraClass(3);
    /// Experimental: no natural ranges.
    pub const EXPERIMENTAL: FloraClass = FloraClass(4);
    /// A reference fixture.
    pub const REFERENCE: FloraClass = FloraClass(5);

    /// The core's class, or `None` for an id no class has. The ids follow `Class::ALL`.
    fn class(self) -> Option<Class> {
        usize::try_from(self.0)
            .ok()
            .and_then(|index| Class::ALL.get(index))
            .copied()
    }
}
```

`#[repr(transparent)]` promises the struct has exactly the layout of its one field, so across the
ABI a `FloraClass` *is* a `u32`. Every bit pattern is a valid `FloraClass`. Receiving a bad one is
fine; it's deciding what it means that has to be careful, and `class` does that by returning an
`Option`. Id 6 gives `None`, and `flora_species_init`'s `map_or` turns that into NULL.

The associated consts give the ids names on the Rust side, and they'll become `#define`s in the
header. `class` doesn't list them, though. It reads
[`Class::ALL`](ch02-named-choices.md#every-value-where-something-needs-them), the array of every
class, at the id's index.

`FloraField` follows the same pattern, with twenty-nine fields named by their paths in the species
format:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// A field of a species, named by its path in the species format.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraField(pub u32);

impl FloraField {
    /// `form.depth`
    pub const FORM_DEPTH: FloraField = FloraField(0);
    // …
    /// `form.trunkLen`
    pub const FORM_TRUNK_LEN: FloraField = FloraField(8);
    // …
    /// `foliage.size`
    pub const FOLIAGE_SIZE: FloraField = FloraField(28);

    /// The field's path, or `None` for an id no field has.
    fn path(self) -> Option<&'static str> {
        usize::try_from(self.0)
            .ok()
            .and_then(|index| FIELD_PATHS.get(index))
            .copied()
    }
}

/// Each field's path, by its `FloraField` id: `FIELD_PATHS[8]` is `form.trunkLen`, `FORM_TRUNK_LEN`.
const FIELD_PATHS: [&str; 29] = [
    "form.depth",
    // …
    "foliage.size",
];
```

The path is all the core needs: `with_number("form.trunkLen", 30.0)` is chapter 14's API, so a field
id is just a cheap way for C to spell a path, and one it can't misspell. Fixed data belongs in a
`const` table, as in [chapter 11](ch11-six-sides.md#six-directions-written-down), but `path` got
there by a different road.

> **Review lesson: ids counted from zero are indices, so look them up**
>
> Twenty-nine arms paired each const with its path, plus a catch-all. The ids run 0, 1, 2…, so the
> `match` was an array lookup written out by hand, and every new field meant a const, an arm and a
> place in the order, all kept in step by eye. `class` had the same shape over six classes.
>
> **Before:** **`crates/flora-ffi/src/lib.rs`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     /// The field's path, or `None` for an id no field has.
>     fn path(self) -> Option<&'static str> {
>         match self {
>             FloraField::FORM_DEPTH => Some("form.depth"),
>             FloraField::FORM_KIDS => Some("form.kids"),
>             // …
>             FloraField::FOLIAGE_PER_TIP => Some("foliage.perTip"),
>             FloraField::FOLIAGE_SIZE => Some("foliage.size"),
>             _ => None,
>         }
>     }
> ```
>
> **After:** **`crates/flora-ffi/src/lib.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     /// The field's path, or `None` for an id no field has.
>     fn path(self) -> Option<&'static str> {
>         usize::try_from(self.0)
>             .ok()
>             .and_then(|index| FIELD_PATHS.get(index))
>             .copied()
>     }
> // …
> /// Each field's path, by its `FloraField` id: `FIELD_PATHS[8]` is `form.trunkLen`, `FORM_TRUNK_LEN`.
> const FIELD_PATHS: [&str; 29] = [
>     "form.depth",
>     "form.kids",
>     // …
>     "foliage.perTip",
>     "foliage.size",
> ];
> ```
>
> The id already is the index, so the lookup is a three-step `Option` pipeline instead of a
> hand-written `match`. `get` answers every id: past the end is `None`, so the catch-all goes too. `try_from`
> turns a `u32` that doesn't fit a `usize` into `None` instead of truncating it. A new field is now
> one line at the end of the table and one const.

The table does give something up. In the `match`, each const sat next to its path; now the pairing is
a position, and the doc comment's worked example (`FIELD_PATHS[8]` is `FORM_TRUNK_LEN`) is there to
remind you.

## A setter that answers

`with_number` returns `Result<Species, FieldError>`. C can't receive either half of that, so it gets
split. The kind of failure becomes a number:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// What a set did.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraStatus(pub u32);

impl FloraStatus {
    /// The set was accepted.
    pub const OK: FloraStatus = FloraStatus(0);
    /// The value is outside the field's hard range, or not whole where it must be.
    pub const OUT_OF_RANGE: FloraStatus = FloraStatus(1);
    /// A foliage field that the species' foliage kind doesn't have.
    pub const NOT_IN_KIND: FloraStatus = FloraStatus(2);
    /// The field isn't of the setter's type: a number set on a bool, say.
    pub const WRONG_TYPE: FloraStatus = FloraStatus(3);
    /// No such field, or no species (a NULL pointer).
    pub const BAD_ID: FloraStatus = FloraStatus(4);

    /// The status for why the core refused a field.
    fn of(error: &FieldError) -> FloraStatus {
        match error {
            FieldError::Unknown(_) => FloraStatus::BAD_ID,
            FieldError::WrongType(_) => FloraStatus::WRONG_TYPE,
            FieldError::OutOfRange(_) => FloraStatus::OUT_OF_RANGE,
            FieldError::NotInKind(_) => FloraStatus::NOT_IN_KIND,
        }
    }
}
```

Here a `match` is exactly right. It has no catch-all, so if the core grows a fifth way to refuse a
field, `flora-ffi` stops compiling until someone decides which status C sees for it. That's the
exhaustiveness [chapter 14](ch14-one-field-at-a-time.md#an-error-that-says-why) paid for by making
the reasons variants. The status is the part of the error a program acts on; the message, kept on the
handle for later, is the part a person reads.

Here's the setter that does the split:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// Sets a number field. A refused value leaves the species as it was and keeps the message for
/// `flora_species_error`.
///
/// Returns `OK`, or why the value was refused.
///
/// # Safety
///
/// `species` is NULL or a live pointer from `flora_species_init`, used by no one else during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_species_set_number(
    species: *mut FloraSpecies,
    field: FloraField,
    value: f64,
) -> FloraStatus {
    // SAFETY: the caller passes NULL or a live species that nothing else uses during the call.
    let Some(handle) = (unsafe { species.as_mut() }) else {
        return FloraStatus::BAD_ID;
    };
    let set = field
        .path()
        .ok_or_else(|| FieldError::Unknown(format!("{} is not a field id.", field.0)))
        .and_then(|path| handle.species.with_number(path, value));
    // The one mutation: the handle is the state C holds, so it takes the new species or the message.
    match set {
        Ok(species) => {
            *handle = FloraSpecies {
                species,
                error: None,
            };
            FloraStatus::OK
        }
        Err(refused) => {
            handle.error = CString::new(refused.to_string()).ok();
            FloraStatus::of(&refused)
        }
    }
}
```

`as_mut` on a raw pointer gives `Option<&mut FloraSpecies>`: `None` for NULL, a real reference
otherwise. The [`let … else`](ch01-a-workspace-and-one-binary.md#exactly-one-argument) takes the
NULL case off the top, and from there on `handle` is plain safe Rust. That `&mut` is the only one the library makes, and it never reaches the core. `with_number`
takes `&self` and hands back a new `Species`, so the core stays the immutable API chapter 14 built,
and the mutation lives at the boundary, where C's idea of state needs it.

The middle is a pipeline over `Result`. An id with no path becomes the core's own `Unknown` error, so
a bad field id and a bad path end up in the same `FieldError` and get the same treatment from `of`.
`and_then` only calls `with_number` when there's a path to give it.

Then the one write. "Keeps the old value when it refuses" costs nothing here: `with_number` never
touched the old species, so on `Err` there's nothing to roll back. The handle just keeps the species
it had and takes the message. On `Ok`, the whole handle is replaced at once, new species and cleared
error together, so it can't end up half-updated.

## Reading back

The getter goes through the resolved species, so it reports what the plant will actually use, class
defaults included:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// A number field of the species, with every layer applied.
///
/// Returns the value, or NaN when the field isn't a number (or the species has no such foliage).
///
/// # Safety
///
/// `species` is NULL or a live pointer from `flora_species_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_species_get_number(
    species: *const FloraSpecies,
    field: FloraField,
) -> f64 {
    // SAFETY: the caller passes NULL or a live species.
    (unsafe { species.as_ref() })
        .zip(field.path())
        .and_then(|(handle, path)| handle.species.resolved().number(path))
        .unwrap_or(f64::NAN)
}
```

Three things can be missing: the species, the field, or a number at that path. Each one is an
`Option`, `zip` needs the first two together, `and_then` adds the third, and only at the very end
does the answer turn into something C can hold. C has no `Option<f64>`, but every `double` has a
value that means "not a number", and NaN says exactly that. A herb's `foliage.years` reads NaN,
because a herb has leaves and only needles have years. So does `wood.domes`, a bool.

The error text is a `CString`, and that's where lifetimes come back in, unchecked by any compiler:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/crates/flora-ffi/src/lib.rs))

```rust
/// The message of the last refused set, a full sentence.
///
/// Returns the message, valid until the next call on this species, or NULL after a set that was
/// accepted.
///
/// # Safety
///
/// `species` is NULL or a live pointer from `flora_species_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_species_error(species: *const FloraSpecies) -> *const c_char {
    // SAFETY: the caller passes NULL or a live species.
    (unsafe { species.as_ref() })
        .and_then(|handle| handle.error.as_ref())
        .map_or(ptr::null(), |message| message.as_ptr())
}
```

A Rust `String` isn't NUL-terminated, and C needs it to be. `CString::new` in the setter copies the
message and adds the NUL. It would fail if the text held a NUL already, which is what the `.ok()`
there is for.

The pointer `as_ptr` returns points into the `CString` that lives in `handle.error`. Rust would
normally tie it to a borrow of the handle and stop you from outliving it. As a `*const c_char`, that
tie is gone, so the doc comment carries it in words instead. The message stays put until the next
set replaces `error`, or `fini` drops the handle. That's why the message lives on the handle at all,
rather than in a fresh allocation per call: something has to own the bytes while C reads them, and
the handle is the one thing C is already keeping alive.

## Panics stay home

Rust code can panic, and C has no idea what a panic is. Letting one unwind through C's stack frames
would be undefined behaviour. Since Rust 1.81, a panic that reaches the edge of an `extern "C"`
function aborts the process instead, so the worst case is a crash with a message, not corruption.
The workspace makes the same choice for every release build:

**`Cargo.toml`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch15/Cargo.toml))

```toml
# A panic can't unwind into C: abort instead (edition 2024 aborts at an `extern "C"` boundary anyway).
[profile.release]
panic = "abort"
```

None of the functions above is meant to panic on anything C can pass. Bad ids, NULL, NaN and
out-of-range values all come back as statuses. The panics left are the core's own bugs, such as
`Species::new` on a class whose defaults don't resolve.

## Keeping the ids in step

There's one more promise, and it's about time rather than memory. A C program compiled against today's
`FORM_TRUNK_LEN = 8` must still mean `form.trunkLen` when it links next year's library. So ids are
only ever appended: an existing id never changes meaning, and a new field takes the next number. The
core makes no such promise about its own field order, and shouldn't have to.

A test checks that every core field has an id and every id names a core field. How it checks that
matters.

> **Review lesson: test the promise, not the order it happens to be in**
>
> The test compared the ids in id order with the core's fields in the core's order. Add a field in
> the middle of `form`, and the only way to make it pass was to renumber every id after it, which is
> exactly what C must never see.
>
> **Before:** **`crates/flora-ffi/src/lib.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     fn field_ids_follow_the_core_fields() {
>         let ids: Vec<&str> = (0..).map(FloraField).map_while(FloraField::path).collect();
>         let core: Vec<String> = [
>             // …
>         ]
>         .into_iter()
>         .flat_map(|(module, names)| names.iter().map(move |name| format!("{module}.{name}")))
>         .collect();
>         assert_eq!(ids, core);
>     }
> ```
>
> **After:** **`crates/flora-ffi/src/lib.rs`** at `part3-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-review/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     fn every_core_field_has_one_id() {
>         // A set, not a list: the core may add a field anywhere, an id is only ever appended.
>         let ids: BTreeSet<&str> = FIELD_PATHS.into_iter().collect();
>         assert_eq!(ids.len(), FIELD_PATHS.len(), "a path has two ids");
>         let core: BTreeSet<String> = [
>             // …
>         ]
>         .into_iter()
>         .flat_map(|(module, names)| names.iter().map(move |name| format!("{module}.{name}")))
>         .collect();
>         assert_eq!(ids, core.iter().map(String::as_str).collect());
>     }
> ```
>
> As sets, the two sides must hold the same paths and nothing says in what order. The length check
> catches a path given two ids, which a set would otherwise hide. A new core field passes once it
> gets an id at the end.

## Running it

There's no C program yet; the Zig client arrives in chapter 18. What you can look at now is the
archive and the names it exports:

```console
$ cargo build -q --release -p flora-ffi
$ nm -g --defined-only target/release/libflora_ffi.a | grep ' T flora_'
0000000000000000 T flora_gen
0000000000000000 T flora_mesh_unload
0000000000000000 T flora_species_error
0000000000000000 T flora_species_fini
0000000000000000 T flora_species_get_number
0000000000000000 T flora_species_init
0000000000000000 T flora_species_set_number
$ du -h target/release/libflora_ffi.a
22M	target/release/libflora_ffi.a
```

Five of those seven are this chapter's, under exactly the names in the source, thanks to
`no_mangle`. The other two are how a mesh gets out, and they're the next chapter's. The 22 MB is
everything the library might need, `std` and serde_json included; the linker keeps only what the
client calls.

The species C builds is still checked by the same code that checks a species file. C just never
gets to hold it.

---

Next: [Chapter 16, One generator](ch16-one-generator.md) · [Contents](../TOC.md)
