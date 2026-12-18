# Geometry asides

From the mesh chapters on, the code uses 3D maths that most developers have never needed: normals,
winding, dot and cross products, a frame that travels along a branch, re-orthogonalising it, turning
around an axis, the golden angle. A geometry aside explains one such idea where the chapter's code
first uses it, so the reader can follow the code without leaving the book.

## What the reader already knows

x, y and z; a point vs a direction; adding and scaling vectors; length with Pythagoras; sin and cos;
radians vs degrees. Don't explain these. Explain anything past them the first time the code relies on
it: dot product as "how much of one lies along the other", cross product as "the direction at right
angles to both", unit vectors and `normalize`, normals and winding order, the tangent/normal (`T`/`N`)
frame, Gram–Schmidt (`reorth`), rotating around an axis, interpolation, phyllotaxis.

## Shape

A blockquote with up to four parts, in this order.

1. **Title:** `> **Geometry: <the idea>**`, named as the field names it ("the cross product",
   "a frame along a branch"), not after the function that uses it.
2. **Picture:** what it means in words, before any symbol: what the reader would see if they held the
   branch, the triangle or the vector. A small plain-text sketch is welcome when it says more than a
   sentence (a fenced block, no labels needed).
3. **Formula:** one or two lines, in the code's own names (`n = normalize(n − dot(n, t)·t)`), then one
   sentence that points at the line in the chapter's code that does it.
4. **Read more** (optional): one link to a stable source (Wikipedia, a textbook chapter, a well-known
   article), as one line: `> *Read more:* [Gram–Schmidt process](https://…)`.

## Rules

- **Only where the code needs it.** An aside sits next to the code that uses the idea, in a chapter
  whose code really uses it. No maths for its own sake, and no idea the chapter's code doesn't touch.
- **At most two per chapter,** about 200 words of prose each. More than two ideas new to the reader
  means the chapter explains the most important ones and links out for the rest.
- **The code is the proof.** The formula uses the same names and the same order of operations as the
  code at the chapter's tag. Never write maths the code doesn't do.
- **Not twice in the book.** If an earlier chapter in `book/src/` already has an aside on the idea,
  link back to it in one sentence: `[the cross product](ch11-six-sides.md#<heading-anchor>)`.
- **Separate from review lessons.** An aside never sits inside a review lesson's quote, and a lesson
  never carries geometry beyond one clause; when a lesson needs the idea, put the aside before it.
- **Same tone as the chapter.** A colleague at a whiteboard: intuition first, no proofs, no hype.

## Example

````markdown
> **Geometry: keeping a frame square**
>
> A branch carries two arrows: `t` points the way it grows, `n` points off to one side and marks
> "zero degrees" when forks turn around the branch. Gravity bends `t` a little each step, and `n`
> doesn't follow, so the two slowly stop being at right angles. Fix it by taking away the part of `n`
> that lies along `t`, then stretching what's left back to length one:
>
> ```text
> n = normalize(n − dot(n, t)·t)
> ```
>
> That's the one line in `reorth` above.
>
> *Read more:* [Gram–Schmidt process](https://en.wikipedia.org/wiki/Gram%E2%80%93Schmidt_process)
````
