# An index arena

*Code at [`ch24`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch24). · [Contents](../TOC.md)*

The sunflower has been one stem and a ball since Part II. It's time it grew branches, and the first
question isn't about gravity or fork angles. It's where to put them.

A tree in most languages is a web of objects. A branch points at its children, each child points back
at its parent, and the garbage collector sorts out the rest. Write that in Rust and you soon stop.
Children are easy: `children: Vec<Branch>` compiles, and the parent owns them. But a branch also
wants to know its parent, and the parent already owns the branch. A plain reference back up would
borrow from the value it's stored in. The usual way out is `Rc<RefCell<_>>` going down and `Weak`
going up, which turns every look at a branch into a run-time check.

There's a plainer answer. Put every branch in one `Vec`, and let branches name each other by
position. That's an index arena, bonsai's
[[P3]](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#3-index-arena-for-the-tree).
The `Vec` owns everything, the links are numbers, and a number borrows nothing.

"Done" meant that a species with three children per fork and two generations of forks has the right
number of branches in each generation:

```rust
assert_eq!([0, 1, 2, 3].map(in_generation), [1, 3, 9, 0]);
```

All of it lives in a new module, `growth`, and so does the code of Part V's later chapters. Some names
below get their turn then.

## A number with a type

The link is the smallest piece:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
/// A branch's place in its [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(usize);
```

It's a `usize` with a name, so you can't pass a generation or a child number where a branch is meant.
The field is private, as in [Chapter 22's](ch22-one-stream-per-branch.md#a-key-is-a-path) `BranchKey`:
the only ids you'll ever hold are the ones a tree gave you.

That makes two identities for one branch. Chapter 22 turned down its place in the queue as a seed for
random numbers, because one dead bud renumbers everything after it. All true, and none of it matters
here. A `NodeId` is an address, not a seed. It only has to find the branch in this one tree.

Here is the branch it finds:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
/// One grown branch: from a fork to the next one, or to its tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The branch it grew from; `None` for the trunk.
    pub parent: Option<NodeId>,
    /// How many forks lie between it and the ground.
    pub generation: u32,
    /// Its length, in centimetres.
    pub length: f64,
    /// Its radius where it starts, in centimetres.
    pub start_radius: f64,
    /// Its radius where it ends, at the fork or the tip.
    pub end_radius: f64,
    /// Whether shade killed it back to a stub: short, bare and without children.
    pub stub: bool,
    /// The points of its axis, from its start to its end.
    pub joints: Vec<Joint>,
    /// Where its children lie in the arena: side by side, as they were pushed together.
    kids: Range<usize>,
}
```

Two fields are links. `parent` is an `Option`, so the trunk's missing parent is a `None` you have to
deal with, not a `-1` you have to remember. `kids` is the odd one: not a list of ids, but a range. A
branch with eight children stores the same two numbers as a branch with none. That only works if a
branch's children always lie side by side, and it's the order of growth that sees to it.

The rest is what later chapters fill in: radii in Chapter 25, joints in Chapter 26, stubs in
Chapter 28.

## Breadth first, so siblings are neighbours

Suppose growth were a recursive function: grow a branch, then call yourself for each child. The first
child's whole limb, every twig of it, would land in the `Vec` before the second child got a place.
Siblings would end up scattered, and each branch would need a list to find its own.

Use a queue instead. Take the oldest shoot, grow it, put all its children at the back, repeat. Now a
branch's children join the queue together, and they come out together. Here are three children per
fork and two generations of forks, as they end up in the arena:

```text
index         0  |  1     2     3    |  4  5  6  |  7  8  9  | 10 11 12
generation    0  |  1     1     1    |  2  2  2  |  2  2  2  |  2  2  2
parent        -  |  0     0     0    |  1  1  1  |  2  2  2  |  3  3  3
kids        1..4 | 4..7  7..10 10..13|           none
```

Two promises fall out of that order, and the rest of Part V leans on both. A branch's children are
one slice of the arena. And a parent always comes before its children, so a walk from front to back
meets parents first, and a walk from back to front meets children first. Chapter 29 ranks every
branch in one backwards pass because of it.

What you don't get is a whole limb in one piece. Branch 1 and its three children sit at 1 and 4–6,
with two strangers in between. If you needed limbs as slices, the recursive order would be the one to
pick. This code only ever asks for children.

## The tree

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
/// A grown plant: its branches, breadth first, so a parent always comes before its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Every branch; the trunk is the first.
    pub nodes: Vec<Node>,
    /// Whether growth stopped at [`MAX_NODES`] with shoots still waiting.
    pub capped: bool,
}

impl Tree {
    /// The children of a branch, the leader first.
    ///
    /// - `node`: a branch of this tree.
    ///
    /// Returns them as one slice of the arena, empty at a tip.
    pub fn kids(&self, node: &Node) -> &[Node] {
        &self.nodes[node.kids.clone()]
    }

    /// Every joint of every branch, breadth first.
    pub fn joints(&self) -> impl Iterator<Item = &Joint> {
        self.nodes.iter().flat_map(|node| &node.joints)
    }
}

impl Index<NodeId> for Tree {
    type Output = Node;

    fn index(&self, NodeId(index): NodeId) -> &Node {
        &self.nodes[index]
    }
}
```

`kids` hands out a `&[Node]`: no allocation, no iterator type to spell out, and everything a slice
can do. The `.clone()` looks suspicious, but it copies two numbers. `Range` is an iterator, and it
isn't `Copy` for the same reason [`Mulberry32` isn't](ch21-mulberry32-and-hash-pair.md#a-stream-is-an-iterator).

Going up, `Index` is [one more operator trait](ch20-vec3-without-allocation.md#operators-are-traits).
It makes `tree[id]` work, so a branch's parent is `node.parent.map(|id| &tree[id])`. The
`NodeId(index)` in the argument list is a pattern that takes the newtype apart on the way in.

Whole-tree questions don't follow links at all. The trunk is `nodes[0]`, and everything else is an
iterator over a `Vec`, as `joints` shows. The mesh is made that way too: `tree.nodes.iter()`, one
tube per branch, no recursion anywhere.

The arena has a price. An id means something only in the tree it came from, and nothing stops you
from using it on another. If you're lucky, that panics. If you aren't, you get a perfectly healthy
branch of the wrong tree. The same goes for passing `kids` a node from somewhere else. Removing a
branch would also shift every id after it, but growth never removes one.

> **Review lesson: ask for what the caller is holding**
>
> `kids` took an id. But a caller walking `tree.nodes` holds a `&Node`, and a node doesn't know its
> own id. Outside `growth`, where `NodeId` can't be built, the caller couldn't make one either.
>
> **Before:** **`crates/flora-core/src/growth/mod.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>     /// - `id`: the branch.
>     ///
>     /// Returns them as one slice of the arena, empty at a tip.
>     pub fn kids(&self, id: NodeId) -> &[Node] {
>         &self.nodes[self[id].kids.clone()]
>     }
> ```
>
> **After:** **`crates/flora-core/src/growth/mod.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>     /// - `node`: a branch of this tree.
>     ///
>     /// Returns them as one slice of the arena, empty at a tip.
>     pub fn kids(&self, node: &Node) -> &[Node] {
>         &self.nodes[node.kids.clone()]
>     }
> ```
>
> The id was only ever used to look up the node. Take the node, and
> `tree.nodes.iter().map(|node| tree.kids(node))` is a plain pipeline with no counter beside it. A
> caller who does hold an id writes `tree.kids(&tree[id])`.

## A queue that grows while you walk it

Now the growing. A branch that hasn't grown yet isn't a `Node` with half its fields empty. It has a
type of its own:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
/// A branch about to grow. `Copy`, so taking one out of the queue borrows nothing.
#[derive(Clone, Copy, Debug)]
struct Shoot {
    parent: Option<NodeId>,
    key: BranchKey,
    generation: u32,
    start: Joint,
    length: f64,
    radius: f64,
    /// Its azimuth around its parent, which its own fork turns on from.
    azimuth: f64,
    /// Whether shade has killed it already.
    stub: bool,
}
```

In JavaScript the queue is an array, `Q`, and you push to it while you loop over it (the `Q.push` for
each child is further down the body):

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
for(let qi=0;qi<Q.length;qi++){
  if(nodes.length>=MAXN){capped=true;break;}
  // …
  nodes.push(node);if(q.parent>=0)nodes[q.parent].kids.push(id);
  // …
}
```

In Rust you'd reach for an iterator, and that won't compile. Any `for shoot in &shoots` with a
`shoots.extend(…)` in its body gets E0502: ``cannot borrow `shoots` as mutable because it is also
borrowed as immutable``. The compiler isn't being fussy. `extend` may have to move the whole `Vec` to a
bigger allocation, and then the loop's reference points at freed memory. The
[RPL's chapter on vectors](https://doc.rust-lang.org/book/ch08-01-vectors.html) has the same error in
miniature. JavaScript gets away with it because `q` is a reference to an object on the heap that
stays put when the array moves.

So here is all of `grow`:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
/// Grows a species, breadth first.
///
/// - `resolved`: the species.
///
/// Returns its tree, cut off and marked [`Tree::capped`] if it reaches [`MAX_NODES`].
pub fn grow(resolved: &Resolved) -> Tree {
    let habit = Habit {
        species: resolved,
        kids: kids_of(&resolved.form),
        shade: shade_height(resolved),
    };
    // Imperative on purpose [P3]: the queue grows while it is walked, so an iterator over it
    // would still borrow it at the `extend`. `nodes.len()` is the index: the next shoot to grow.
    // Copying the shoot out ends the borrow.
    let mut shoots = vec![habit.trunk()];
    let mut nodes = Vec::new();
    while nodes.len() < MAX_NODES
        && let Some(&shoot) = shoots.get(nodes.len())
    {
        let joints = path(
            shoot.start,
            shoot.length,
            shoot.generation,
            shoot.key,
            resolved,
        );
        let end = joints[joints.len() - 1];
        let first_kid = shoots.len();
        // One shoot past the cap is enough to know that the tree was cut off.
        let room = (MAX_NODES + 1).saturating_sub(shoots.len());
        let id = NodeId(nodes.len());
        shoots.extend(habit.shoots_from(shoot, id, end).take(room));
        nodes.push(Node {
            parent: shoot.parent,
            generation: shoot.generation,
            length: shoot.length,
            start_radius: shoot.radius,
            end_radius: habit.end_radius(shoot),
            stub: shoot.stub,
            joints,
            // Shoots past the cap never grow, so no branch may name them.
            kids: first_kid.min(MAX_NODES)..shoots.len().min(MAX_NODES),
        });
    }
    Tree {
        capped: nodes.len() < shoots.len(),
        nodes,
    }
}
```

`Habit` holds what's the same for every fork of the plant, `path` bends a branch through the world,
and everything about `MAX_NODES` is Chapter 30's. Take those away and the loop is three steps: copy
the next shoot out, queue its children, push the finished branch. It ends when `get` finds no next
shoot and returns `None`.

### The borrow ends at the `&`

The line that satisfies the borrow checker is `let Some(&shoot) = shoots.get(nodes.len())`. `get`
returns an `Option<&Shoot>`, and the `&` in the pattern takes the reference off
([Chapter 2](ch02-named-choices.md#a-name-for-messages) did it with `|&choice|`). So `shoot` is a copy,
and the borrow is over before the body starts. That's what `Shoot` being `Copy` buys
([RPL 4.1](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html)): a hundred-odd bytes
copied per branch, and no argument about who may touch the queue.

The same choice shows in the method that makes the children:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch24/crates/flora-core/src/growth/mod.rs))

```rust
fn shoots_from(&self, shoot: Shoot, id: NodeId, end: Joint) -> impl Iterator<Item = Shoot>
```

It takes the shoot by value. Had it taken a `&Shoot` into the queue, the compiler would have to assume
that the returned iterator still holds that reference, and the `extend` would be refused again.

### One index, two vectors

There's no counter. Each turn grows one shoot into one node, so the next shoot to grow is always
number `nodes.len()`. A branch's place in the queue is its place in the arena, and that's why the code
can name nodes that don't exist yet: the children's range is the length of `shoots` before and after
the `extend`.

Nothing is ever popped. Grown shoots stay in `shoots` until `grow` returns, which wastes a little
memory and keeps the two indexes equal. A `VecDeque` would free the space and cost you that.

### As little mutation as it takes

This is the only `for`, `while` or `loop` in the library, and the comment above it says why.

The mutation is fenced in, though. Two local vectors grow, and nothing else changes. From outside,
`grow` takes a `&Resolved` and returns a new `Tree`. Inside, the children come from a pipeline that
knows nothing of the queue it ends up in.

And no node is touched after it's pushed. The JavaScript reaches back into each parent to add to its
`kids`, so a node isn't finished until its last child has grown. Here the children are queued first,
so their range is known when the parent is made. Every `Node` is complete from the start.

## Running it

Here's the tree from the diagram, as a species. Bud death is off, so that every fork gets all its
children:

```console
$ cat fork.json
{
  "class": "experimental",
  "form": { "depth": 2, "kids": 3 },
  "noise": { "death": 0 }
}
$ cargo run -q --bin sampler -- fork.json > /dev/null
wrote fork.obj: 516 vertices, 772 triangles
```

You can check that against the arena. The trunk and its three children are old wood, drawn in six
steps, so seven rings each. The nine twigs take four steps, so five rings. That's 73 rings, and every
branch has a flat cap on its end: 13 more. 86 times six corners is 516.

The sunflower has grown too. It was 32 vertices at the end of Part IV:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 3476 vertices, 5640 triangles
```

That's 82 branches. Six generations of forks in two would make 127, and the missing ones are buds that
died, along with everything that would have grown from them.

So the branches have somewhere to live. What each child takes from its parent, and how thick it may
be, is a rule Leonardo da Vinci wrote down, and the next chapter's subject.

---

Next: [Chapter 25, The `KIDS` table and Leonardo's rule](ch25-the-kids-table-and-leonardos-rule.md) · [Contents](../TOC.md)
