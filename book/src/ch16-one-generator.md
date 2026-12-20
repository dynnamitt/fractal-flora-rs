# One generator

*Code at [`ch16`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch16). · [Contents](../TOC.md)*

[Chapter 15](ch15-a-handle-across-the-c-abi.md) gave C a species it can build field by field. It
can set a depth, read back a stem length and learn why a value was refused. What it can't do yet is
see the plant. Nothing comes back out but numbers and messages.

This chapter adds the way out, and only one. In the core, a species becomes a mesh through one
function, `generate`. At the boundary, `flora_gen` hands that mesh to C as plain arrays it can read
in place, and `flora_mesh_unload` takes it back. For now the plant is still the sunflower. When Part V
grows real trees, the body of `generate` changes, and neither signature does.

"Done" meant that the arrays C reads are exactly the core's, float for float:

```rust
assert_eq!(read(mesh.positions, vertices * 3), want.positions.concat());
```

## One door in the core

Until now, `sampler` called `sunflower` itself. That was fine while one program wanted a mesh. Now two
do, and both would have to know which shape to call. So the core gets a function whose name says
what it does rather than what it currently makes:

**`crates/flora-core/src/mesh/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-core/src/mesh/mod.rs))

```rust
/// The mesh of a species: the one way a mesh is made from a species. For now it is the sunflower,
/// a stem and its head; what grows changes, this signature doesn't.
///
/// - `resolved`: the species.
///
/// Returns its mesh.
pub fn generate(resolved: &Resolved) -> Mesh {
    sunflower::sunflower(resolved)
}
```

A function that only forwards looks like ceremony. It's a seam. `sampler` and `flora-ffi` both call
`generate`, so neither of them knows that a sunflower exists, and when a grown tree replaces it, one
line changes and both callers get the tree. It takes the species by shared reference and returns a
new `Mesh`, like every step since [Chapter 7](ch07-layers.md): nothing is changed, so nobody has to
wonder who else sees the change.

`sampler` swaps one import and one call:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-core/src/bin/sampler.rs))

```rust
use flora_core::mesh::generate;
// …
    let resolved = load(&json).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    let advice = advise(&resolved);
    let mesh = generate(&resolved);
```

Its `.obj` is byte for byte what it was, which the snapshot from
[Chapter 13](ch13-out-to-a-file.md#a-snapshot-of-a-whole-mesh) checks without being asked.

## A struct C can read

The [`Mesh`](ch10-a-mesh-is-a-few-arrays.md#four-arrays) is four `Vec`s. C can't hold a `Vec`: its
layout isn't promised, and C has no idea how to free one. What C can hold is a pointer and a count.

raylib, which the client uses in Part III, already has an answer to "how does a C library hand out a
mesh". `GenMeshCube` returns a `Mesh` struct by value: some counts, and pointers to the arrays.
`UnloadMesh` takes the same struct back, by value, and frees what it points to. No handle to query,
no getter per array. The flora API borrows that shape:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-ffi/src/lib.rs))

```rust
/// What a vertex belongs to, so the client can colour by it. New parts are only appended.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraPart(pub u8);

impl FloraPart {
    /// The stem.
    pub const STEM: FloraPart = FloraPart(0);
    /// The flower head.
    pub const HEAD: FloraPart = FloraPart(1);
}

/// A triangle mesh, as plain arrays: `f32`, Y up, centimetres, counter-clockwise front faces.
/// Every three `indices` make a triangle. Give it back with `flora_mesh_unload`; new fields only
/// go after `owner`.
#[repr(C)]
#[derive(Debug)]
pub struct FloraMesh {
    /// Three floats per vertex: x, y, z.
    pub positions: *const f32,
    /// Three floats per vertex: the unit normal.
    pub normals: *const f32,
    /// One part per vertex.
    pub parts: *const FloraPart,
    /// The number of vertices.
    pub vertex_count: u32,
    /// Three vertex indices per triangle.
    pub indices: *const u32,
    /// The number of indices: three per triangle.
    pub index_count: u32,
    /// Private: what `flora_mesh_unload` gives back.
    pub owner: *mut c_void,
}
```

`FloraPart` is the same kind of id as `FloraClass` and `FloraField` in Chapter 15: a
`#[repr(transparent)]` newtype with named constants, so any byte C writes there is a valid
`FloraPart`, whether or not a part has that number. Its values are the core's `Part` values, `Stem` 0
and `Head` 1, which [Chapter 10](ch10-a-mesh-is-a-few-arrays.md#parts-not-colours) pinned with
`#[repr(u8)]` for exactly this moment.

`#[repr(C)]` is the other half. Without it, Rust may reorder fields to save space. With it, fields
sit in the order they're written, padded the way a C compiler would pad them, so a C struct with the
same fields matches it byte for byte. Here's that C struct:

**`crates/flora-ffi/include/flora.h`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-ffi/include/flora.h))

```c
typedef uint8_t FloraPart;
// The stem.
#define FloraPart_STEM 0
// The flower head.
#define FloraPart_HEAD 1

typedef struct {
  // Three floats per vertex: x, y, z.
  const float *positions;
  // Three floats per vertex: the unit normal.
  const float *normals;
  // One part per vertex.
  const FloraPart *parts;
  // The number of vertices.
  uint32_t vertex_count;
  // Three vertex indices per triangle.
  const uint32_t *indices;
  // The number of indices: three per triangle.
  uint32_t index_count;
  // Private: what `flora_mesh_unload` gives back.
  void *owner;
} FloraMesh;
// …
FloraMesh flora_gen(const FloraSpecies *species);
// …
void flora_mesh_unload(FloraMesh mesh);
```

Nobody typed that; [Chapter 17](ch17-beginning-cbindgen.md) shows where it comes from.

Two things in the Rust are there for C's sake. The array pointers are `*const`: C reads the mesh and
never writes to it. And `owner` is a `*mut c_void`, C's `void *`, which says "a pointer to something
you don't get to look at". It's the only field C doesn't read. It's what lets the mesh find its way
home.

Field order is a promise now. On a 64-bit machine the struct is 56 bytes, and 8 of them are padding:
each `u32` count sits before an 8-byte pointer and leaves a four-byte hole. Moving the counts
together would close the holes and break every compiled client. The doc comment says new fields only
go after `owner`, and Chapter 17 makes that a rule for the whole header.

## Lending the arrays, keeping the box

Here's how a `Mesh` becomes a `FloraMesh`:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-ffi/src/lib.rs))

```rust
impl FloraMesh {
    /// The mesh with no vertices and nothing to give back.
    const EMPTY: FloraMesh = FloraMesh {
        positions: ptr::null(),
        normals: ptr::null(),
        parts: ptr::null(),
        vertex_count: 0,
        indices: ptr::null(),
        index_count: 0,
        owner: ptr::null_mut(),
    };

    /// Hands `mesh` to C: the arrays point into it, and `owner` carries it back to Rust.
    fn owning(mesh: Mesh) -> FloraMesh {
        let length =
            |items: usize| u32::try_from(items).expect("a mesh has fewer than 2³² vertices");
        let mesh = Box::new(mesh);
        FloraMesh {
            // `[f32; 3]` has no padding, so a slice of them reads as three floats each.
            positions: mesh.positions.as_ptr().cast(),
            normals: mesh.normals.as_ptr().cast(),
            // `Part` is `repr(u8)` and `FloraPart` a transparent `u8`: the same bytes.
            parts: mesh.parts.as_ptr().cast(),
            vertex_count: length(mesh.positions.len()),
            indices: mesh.indices.as_ptr(),
            index_count: length(mesh.indices.len()),
            // Last, after the arrays are read: moving the box moves no array, so the pointers
            // above stay good until `flora_mesh_unload`.
            owner: Box::into_raw(mesh).cast(),
        }
    }
}
```

`owning` takes the `Mesh` by value. Whatever happens next, the caller no longer has it.

The arrays aren't copied. `as_ptr` gives the address of each `Vec`'s buffer, and `cast` changes what
the pointer claims to point at. That's only honest because of the two comments. A `[f32; 3]` is 12
bytes with 4-byte alignment, so a `Vec<[f32; 3]>` is a run of floats with no gaps, and C can read
it as `x, y, z, x, y, z, …`, which is why the test above compares against `want.positions.concat()`.
And a `Part` is one byte with the same value as the `FloraPart` that names it. The `[f32; 3]`s that
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row) chose over a vector type pay off
here: they're already the layout C wants.

Then the mesh has to outlive the function, and stay put. `Box::new` moves it onto the heap, and
`Box::into_raw` lets go of the box without dropping what's in it, the same move `flora_species_init`
makes in [Chapter 15](ch15-a-handle-across-the-c-abi.md). Nothing inside moves when the box does: the
buffers belong to the `Vec`s and live on the heap wherever the `Vec`s go. So the pointers taken a
line earlier stay good until the box is rebuilt and dropped.

Why one box for the whole mesh, and not four boxed slices? To free a `Vec`'s buffer you need its
capacity as well as its length, and C would have to carry both back for every array. A `Box<Mesh>`
remembers all of that itself. One pointer back, four arrays freed.

The order of the fields matters, and the compiler enforces it. Struct fields are evaluated in the
order they're written, so the arrays are read first and the box is given up last. Put `owner` first
and the next line borrows `mesh` after it moved: error E0382.

> **Review lesson: when every field must be set, name every field**
>
> The mesh was built twice. The first literal filled the fields it knew and took the rest from
> `EMPTY`, then a second literal swapped in the owner. Any field left out came quietly from `EMPTY`.
> The struct only grows, so a field added later and forgotten here would have reached C as NULL,
> and it would have compiled.
>
> **Before:** **`crates/flora-ffi/src/lib.rs`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/crates/flora-ffi/src/lib.rs))
>
> ```rust
>         let mesh = Box::new(mesh);
>         let arrays = FloraMesh {
>             // …
>             index_count: count(mesh.indices.len()),
>             ..FloraMesh::EMPTY
>         };
>         // Moving the box moves no array: the pointers above stay good until `flora_mesh_unload`.
>         FloraMesh {
>             owner: Box::into_raw(mesh).cast(),
>             ..arrays
>         }
> ```
>
> **After:** **`crates/flora-ffi/src/lib.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-ffi/src/lib.rs))
>
> ```rust
>         let mesh = Box::new(mesh);
>         FloraMesh {
>             // …
>             index_count: length(mesh.indices.len()),
>             // Last, after the arrays are read: moving the box moves no array, so the pointers
>             // above stay good until `flora_mesh_unload`.
>             owner: Box::into_raw(mesh).cast(),
>         }
> ```
>
> One literal, all seven fields. A new field now fails to compile until `owning` sets it: the
> compiler reports the missing field instead of `EMPTY` filling it in. And it's one expression, with
> no half-built value holding a NULL owner in between.

`..FloraMesh::EMPTY` is still a fine tool when the default really is the right answer for the fields
you skip. Here no field has a right default.

`EMPTY` itself is a `const`, and `FloraMesh` isn't `Copy`. That works because a `const` isn't a
variable: each place that names it gets a fresh value, built from the same constant expression.

## Out, and back

Here are the two functions C calls:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch16/crates/flora-ffi/src/lib.rs))

```rust
/// The mesh of a species: the one way a mesh leaves the library. Give it back with
/// `flora_mesh_unload`.
///
/// Returns the mesh, or the empty mesh for a NULL species.
///
/// # Safety
///
/// `species` is NULL or a live pointer from `flora_species_init`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_gen(species: *const FloraSpecies) -> FloraMesh {
    // SAFETY: the caller passes NULL or a live species.
    (unsafe { species.as_ref() }).map_or(FloraMesh::EMPTY, |handle| {
        FloraMesh::owning(generate(handle.species.resolved()))
    })
}

/// Gives a mesh from `flora_gen` back. The empty mesh is fine.
///
/// # Safety
///
/// `mesh` came from `flora_gen` and is given back once; its arrays are not read after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flora_mesh_unload(mesh: FloraMesh) {
    // SAFETY: `owner` is NULL or the `Box<Mesh>` that `FloraMesh::owning` let go of, given back once.
    unsafe { reclaim(mesh.owner.cast::<Mesh>()) }
}
```

`flora_gen` is the same `Option` pipeline as the getters in
[Chapter 15](ch15-a-handle-across-the-c-abi.md#reading-back): `as_ref` gives `None` for NULL, and
`map_or` makes a mesh from a species and the empty mesh from nothing. No `if`, and no branch where
NULL gets dereferenced.

The pipeline also shows what the mesh doesn't hold on to. `generate` borrows the resolved species
for the length of the call and returns a mesh that owns its data. C can change the species and
generate again while the old mesh is still on screen, or finish the species first and unload the
mesh later. The client in [Chapter 19](ch19-the-plant-in-raylib-and-flecs.md) does the first every
time you press an arrow key.

`flora_mesh_unload` takes the struct by value, as `UnloadMesh` does, and reads one field, `owner`.
It hands that to `reclaim`, the generic helper
[Chapter 15](ch15-a-handle-across-the-c-abi.md#an-opaque-handle) wrote for exactly this second use:
one unsafe idiom, one function, one safety contract, now shared by the species and the mesh.
Dropping the rebuilt `Box<Mesh>` drops the `Mesh`, which drops its four `Vec`s, which free their
buffers: the `Drop` chain from [RPL 15.3](https://doc.rust-lang.org/book/ch15-03-drop.html), started
by hand at the one point where Rust gets its value back. The empty mesh's `owner` is NULL, so
unloading it does nothing, and so does unloading any all-zero `FloraMesh` C makes itself.

By value means different things on the two sides. In Rust, `FloraMesh` isn't `Copy`, so passing it
to `flora_mesh_unload` moves it, and a second call on the same value doesn't compile. In C, passing a
struct copies it, and the copy left behind still points at freed memory. That's why the `# Safety`
section says "given back once" and "not read after": the promise moves from the compiler to the
caller's discipline, which is what `unsafe` means.

Empty arrays get the same care in the other direction. The empty mesh's pointers are NULL, and the
pointer of an empty `Vec` points at nothing. Neither may be read. A reader checks the count before it
touches the pointer, in Rust too: `slice::from_raw_parts` refuses a NULL pointer even for zero items.

## Running it

`sampler` goes through the new door and comes out where it did:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ grep -n '^g' examples/sunflower.obj
66:g stem
79:g head
```

Same 32 vertices, same 48 triangles, same groups on the same lines as in Chapter 13. `generate` made
the sunflower, which is the whole point of a function whose body is one call.

The C side runs in `flora-ffi`'s tests, which call `flora_gen` and `flora_mesh_unload` the way C
would, through raw pointers:

```console
$ cargo test -p flora-ffi -- mesh gen part
test tests::a_null_species_gives_the_empty_mesh_and_unloading_it_is_fine ... ok
test tests::part_ids_follow_the_core_parts ... ok
test tests::flora_gen_gives_the_arrays_of_generate ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s
```

The last one sets a herb's stem to 30 cm through `flora_species_set_number`, generates it, and reads
every position, normal, index and part back through the pointers. Float for float, they're what
`generate` gives for the same species.

---

Next: [Chapter 17, Beginning cbindgen](ch17-beginning-cbindgen.md) · [Contents](../TOC.md)
