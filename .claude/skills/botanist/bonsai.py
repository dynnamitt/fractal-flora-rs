"""The botanist's bench: measures how close a species comes to a traced photo, and tunes it.

    bonsai.py start <folder> --photo <file>   copy the photo in, and draw a grid on it to trace by
    bonsai.py trace <folder>   draw trace.json over its photo, as trace.png
    bonsai.py tune <folder>    try design.json's open fields and seeds until the gain falls off
    bonsai.py look <folder>    draw and measure the best plant so far beside the trace

A folder holds one likeness. The botanist writes trace.json and design.json (SKILL.md says how);
everything else in it is written here. The plants are drawn by the client in `--snapshots` mode.
"""

import argparse
import json
import math
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parents[3]
CLIENT_PREFIX = ROOT / "target" / "botanist" / "client"

# The stem colours in client/src/drawing.zig: every other opaque pixel of a snapshot is foliage.
STEM_COLOURS = [(0x78, 0x5C, 0x40), (0x5E, 0x8C, 0x31)]
TURNS = 24
PHOTO_WIDTH = 1400
VIEW_SIZE = 192

# Both plants are measured on this canvas, standing at BASE and scaled until the wood and foliage lie
# this far from the base (root mean square). So size doesn't count, but proportions do.
CANVAS = (224, 176)
BASE = (112, 132)
SPREAD = 36
# How far off, in canvas pixels, a branch may be and still count for something: a near and a far look.
BLURS = (2, 6)
WEIGHTS = {"whole": 0.4, "wood": 0.3, "foliage": 0.3}

CANDIDATES = 32
PARENTS = 4
WORKERS = min(4, os.cpu_count() or 1)
SEEDS = 10_000
# A design is spent when its last WINDOW rounds together gained less than ROUND_GAIN points; the whole
# likeness is, when two designs in a row each raised the best by less than DESIGN_GAIN.
WINDOW = 6
ROUND_GAIN = 0.5
DESIGN_GAIN = 1.0

INK, MUTED, GRID, SURFACE = "#0b0b0b", "#898781", "#e1e0d9", "#fcfcfb"
SERIES = "#2a78d6"


# --- Measuring ---------------------------------------------------------------------------------


def on_canvas(wood, foliage, base):
    """Two masks of one plant, moved and scaled onto the canvas, with their union as `whole`. A pixel's
    middle is at a half, so `base` lies between pixels when it is whole."""
    whole = wood | foliage
    ys, xs = np.nonzero(whole)
    if len(xs) == 0:
        blank = Image.new("L", CANVAS)
        return {"whole": blank, "wood": blank, "foliage": blank}
    spread = math.sqrt(np.mean((xs + 0.5 - base[0]) ** 2 + (ys + 0.5 - base[1]) ** 2))
    step = max(spread, 1.0) / SPREAD
    move = (step, 0, base[0] - BASE[0] * step, 0, step, base[1] - BASE[1] * step)

    def placed(mask):
        picture = Image.fromarray(mask.astype(np.uint8) * 255)
        # Shrinking skips pixels, so soften first by what is skipped.
        if step > 1:
            picture = picture.filter(ImageFilter.GaussianBlur(step / 2))
        return picture.transform(CANVAS, Image.Transform.AFFINE, move, Image.Resampling.BILINEAR)

    return {"whole": placed(whole), "wood": placed(wood), "foliage": placed(foliage)}


def blurred(masks):
    return {
        name: [np.asarray(mask.filter(ImageFilter.GaussianBlur(blur)), dtype=np.float32) for blur in BLURS]
        for name, mask in masks.items()
    }


def overlap(ours, theirs):
    """What two blurred masks share, over what either covers: 1 when they are the same."""
    either = np.maximum(ours, theirs).sum()
    return 1.0 if either == 0 else float(np.minimum(ours, theirs).sum() / either)


def scores(ours, theirs):
    """The overlap of each part, 0-100, and `total`, their weighted mean. Both arguments are `blurred`."""
    parts = {
        name: 100 * sum(overlap(a, b) for a, b in zip(ours[name], theirs[name])) / len(BLURS)
        for name in WEIGHTS
    }
    return parts | {"total": sum(WEIGHTS[name] * parts[name] for name in WEIGHTS)}


def views_of(picture, size):
    """Each view in a snapshot as (wood, foliage, base): a plant stands in the middle of its view."""
    pixels = np.asarray(Image.open(picture).convert("RGBA"))
    solid = pixels[..., 3] > 127
    wood = solid & np.any([np.all(pixels[..., :3] == stem, axis=-1) for stem in STEM_COLOURS], axis=0)
    foliage = solid & ~wood
    middle = (size / 2, size / 2)
    return [
        (wood[:, left:left + size], foliage[:, left:left + size], middle)
        for left in range(0, pixels.shape[1], size)
    ]


# --- The trace ---------------------------------------------------------------------------------


def masks_of_trace(trace, size):
    """The trace's wood and foliage as masks of the photo's size. Foliage hides the wood behind it,
    as it does in a snapshot, unless a limb says it lies in front."""
    def limbs(front):
        picture = Image.new("L", size)
        draw = ImageDraw.Draw(picture)
        for limb in trace["wood"]:
            if limb.get("front", False) == front:
                draw_limb(draw, limb["line"], limb["width"])
        return np.asarray(picture) > 127

    pads = Image.new("L", size)
    for pad in trace["foliage"]:
        ImageDraw.Draw(pads).polygon([tuple(point) for point in pad], fill=255)
    front = limbs(True)
    # A limb has round ends, and a trunk is flat where it leaves the ground.
    (x, y), foot = trace["base"], trace["wood"][0]["width"][0] / 2 + 2
    ImageDraw.Draw(ground := Image.new("L", size)).rectangle((x - foot, y, x + foot, y + foot), fill=255)
    above = np.asarray(ground) == 0
    foliage = (np.asarray(pads) > 127) & ~front
    return ((limbs(False) & ~foliage) | front) & above, foliage


def draw_limb(draw, line, width):
    """A limb that runs along `line` and narrows evenly from `width[0]` to `width[1]`."""
    reach = np.cumsum([0.0] + [math.dist(a, b) for a, b in zip(line, line[1:])])
    for (a, b), start, end in zip(zip(line, line[1:]), reach, reach[1:]):
        steps = max(1, math.ceil(end - start) * 2)
        for step in range(steps + 1):
            along = step / steps
            x, y = (p + (q - p) * along for p, q in zip(a, b))
            part = (start + (end - start) * along) / max(reach[-1], 1e-9)
            radius = (width[0] + (width[1] - width[0]) * part) / 2
            draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=255)


def start(folder, file):
    """Copies the photo to a size that is easy to trace, and draws a grid with its coordinates on it."""
    folder.mkdir(parents=True, exist_ok=True)
    photo = ImageOps.exif_transpose(Image.open(file)).convert("RGB")
    scale = PHOTO_WIDTH / photo.width
    photo = photo.resize((PHOTO_WIDTH, round(photo.height * scale)), Image.Resampling.LANCZOS)
    photo.save(folder / "photo.png")
    draw = ImageDraw.Draw(photo)
    for x in range(0, photo.width, 100):
        draw.line((x, 0, x, photo.height), fill="#2a78d6")
        draw.text((x + 3, 2), str(x), fill="#d03b3b", font=ImageFont.load_default(18))
    for y in range(100, photo.height, 100):
        draw.line((0, y, photo.width, y), fill="#2a78d6")
        draw.text((3, y + 2), str(y), fill="#d03b3b", font=ImageFont.load_default(18))
    photo.save(folder / "grid.png")
    print(f"Wrote {folder / 'photo.png'} and {folder / 'grid.png'}.")


def read_trace(folder):
    trace = json.loads((folder / "trace.json").read_text())
    photo = Image.open(folder / "photo.png").convert("RGB")
    wood, foliage = masks_of_trace(trace, photo.size)
    return trace, photo, wood, foliage


# --- Growing candidates ------------------------------------------------------------------------


def build_client():
    subprocess.run(
        ["zig", "build", "-Doptimize=safe", "--prefix", str(CLIENT_PREFIX)], cwd=ROOT / "client", check=True)


def snapshots(species, folder, turns=TURNS, size=VIEW_SIZE):
    """Has the client draw every species in `species`; returns the pictures, in order."""
    files = [folder / f"{index:03}.json" for index in range(len(species))]
    for file, one in zip(files, species):
        file.write_text(json.dumps(one))
    run = subprocess.run(
        [CLIENT_PREFIX / "bin" / "flora-client", "--snapshots", folder, str(turns), str(size), *files],
        capture_output=True, text=True)
    if run.returncode != 0:
        sys.exit(f"The client drew nothing: {run.stderr.strip()}")
    return [file.with_suffix(".png") for file in files]


def judge_batch(batch, target):
    with tempfile.TemporaryDirectory() as folder:
        return [best_view(picture, target) for picture in snapshots(batch, Path(folder))]


def judge(pool, species, target):
    """Each species' best (scores, turn) against the blurred trace, worked out by the processes in `pool`."""
    batches = [batch for batch in (species[start::WORKERS] for start in range(WORKERS)) if batch]
    judged = [None] * len(species)
    for start, results in enumerate(pool.map(judge_batch, batches, [target] * len(batches))):
        judged[start::WORKERS] = results
    return judged


def best_view(picture, target):
    """The best (scores, turn) of one snapshot."""
    judged = [scores(blurred(on_canvas(*view)), target) for view in views_of(picture, VIEW_SIZE)]
    turn = max(range(len(judged)), key=lambda index: judged[index]["total"])
    return judged[turn], turn


def with_field(species, path, value):
    """`species` with the field at `path` (`form.angle`) set to `value`."""
    module, key = path.split(".")
    return species | {module: species.get(module, {}) | {key: value}}


def field_of(species, path):
    module, key = path.split(".")
    return species.get(module, {}).get(key)


def open_mistake(open_fields):
    """Why these fields can't be open, or None."""
    wrong = [path for path in open_fields if path.count(".") != 1 or path == "foliage.kind"]
    return f"{', '.join(wrong)} can't be open: make it another design." if wrong else None


def at_the_ends(species, open_fields):
    """`species` with each open field at each end of its range, or at each of its choices."""
    return [with_field(species, path, value) for path, allowed in open_fields.items() for value in allowed]


def is_range(allowed):
    return len(allowed) == 2 and all(type(end) in (int, float) for end in allowed)


def drawn(allowed, old, reach, chance):
    """A value for a field: near `old` in a range (whole numbers when both ends are), any of a list."""
    if not is_range(allowed):
        return chance.choice(allowed)
    low, high = allowed
    middle = chance.uniform(low, high) if old is None else old
    value = min(high, max(low, chance.gauss(middle, reach * (high - low))))
    whole = all(type(end) is int for end in allowed)
    # A small move of a whole number would round back to where it was.
    if whole and old is not None and round(value) == old:
        value = min(high, max(low, old + chance.choice((-1, 1))))
    return round(value) if whole else round(value, 3)


def child(parent, open_fields, chance):
    """`parent` with another seed, some of its open fields moved, or both."""
    reseeded = parent | {"seed": chance.randrange(SEEDS)}
    kind = chance.random()
    if kind < 0.3 or not open_fields:
        return reseeded
    moved = [path for path in open_fields if chance.random() < 0.3] or [chance.choice(list(open_fields))]
    reach = 10 ** chance.uniform(-1.7, -0.5)
    species = reseeded if kind < 0.5 else parent
    for path in moved:
        species = with_field(species, path, drawn(open_fields[path], field_of(species, path), reach, chance))
    return species


def fittest(found):
    """The best plants, the best first, and only one of each seed: a seed decides how the branches lie,
    so without that all of them would soon be one plant with small changes."""
    ranked = sorted(found, key=lambda one: one["scores"]["total"])
    by_seed = {one["species"]["seed"]: one for one in ranked}
    return sorted(by_seed.values(), key=lambda one: -one["scores"]["total"])[:PARENTS]


# --- The falloff -------------------------------------------------------------------------------


def read_history(folder):
    file = folder / "history.jsonl"
    return [json.loads(line) for line in file.read_text().splitlines()] if file.exists() else []


def is_spent(bests):
    """Whether a design's best scores, one per round, have stopped rising."""
    return len(bests) > WINDOW and bests[-1] - bests[-1 - WINDOW] < ROUND_GAIN


def finished_designs(folder):
    return {int(file.stem.removeprefix("design-")) for file in folder.glob("design-*.json")}


def design_gains(history, finished):
    """How much each design in `finished` raised the best score, in order; the first counts from 0. One
    that was cut short says nothing about the falloff."""
    ends = [max(row["best"] for row in history if row["design"] == design)
            for design in sorted({row["design"] for row in history} & set(finished))]
    highest = [0.0, *np.maximum.accumulate(ends).tolist()] if ends else [0.0]
    return [after - before for before, after in zip(highest, highest[1:])]


def has_fallen_off(gains):
    return len(gains) > 2 and max(gains[-2:]) < DESIGN_GAIN


def tune(folder, rounds):
    build_client()
    design = json.loads((folder / "design.json").read_text())
    trace, _, wood, foliage = read_trace(folder)
    target = blurred(on_canvas(wood, foliage, trace["base"]))
    history = read_history(folder)
    number = max((row["design"] for row in history), default=0) + 1
    chance = random.Random(number)
    first = {"seed": 7} | design["species"]
    open_fields = design.get("open", {})

    if mistake := open_mistake(open_fields):
        sys.exit(mistake)
    # A range past the hard one stops here, before it costs a round.
    with tempfile.TemporaryDirectory() as scratch:
        snapshots([first, *at_the_ends(first, open_fields)], Path(scratch), turns=1, size=16)

    # The first round is the design as it stands, over many seeds.
    species = [first] + [first | {"seed": chance.randrange(SEEDS)} for _ in range(CANDIDATES - 1)]
    parents, bests = [], []
    with ProcessPoolExecutor(WORKERS) as pool:
        for round_number in range(1, rounds + 1):
            judged = judge(pool, species, target)
            found = [{"scores": s, "turn": t, "species": one} for one, (s, t) in zip(species, judged)]
            parents = fittest(parents + found)
            bests.append(parents[0]["scores"]["total"])
            # Kept every round, so a run that is cut short loses nothing.
            keep_best(folder, parents[0], number)
            with (folder / "history.jsonl").open("a") as file:
                file.write(json.dumps({
                    "design": number, "round": round_number, "best": round(bests[-1], 3),
                    "typical": round(float(np.median([s["total"] for s, _ in judged])), 3),
                }) + "\n")
            print(f"design {number}, round {round_number}: best {bests[-1]:.1f}", flush=True)
            if is_spent(bests):
                break
            species = [child(chance.choice(parents)["species"], open_fields, chance) for _ in range(CANDIDATES)]

    (folder / f"design-{number}.json").write_text(json.dumps(design | {"found": parents[0]}, indent=2) + "\n")
    history = read_history(folder)
    draw_falloff(history, folder / "falloff.png")
    gains = design_gains(history, finished_designs(folder))
    print(f"\nDesign {number} {'is spent' if is_spent(bests) else 'ran out of rounds'} at {bests[-1]:.1f}. "
          f"It raised the best of all by {gains[-1]:.1f}.")
    print("Gain of each design:", ", ".join(f"{gain:.1f}" for gain in gains))
    print("The curve has fallen off: another redesign isn't worth it." if has_fallen_off(gains)
          else "The curve hasn't fallen off yet: redesign and tune again.")
    look(folder)


def keep_best(folder, found, number):
    file = folder / "best.json"
    old = json.loads(file.read_text())["scores"]["total"] if file.exists() else -1
    if found["scores"]["total"] > old:
        file.write_text(json.dumps(found | {"design": number}, indent=2) + "\n")
        (folder / "species.json").write_text(json.dumps(found["species"], indent=2) + "\n")


# --- Looking -----------------------------------------------------------------------------------


def proportions(masks):
    """What a grower would measure, in heights of the plant above its base."""
    whole, wood, foliage = (np.asarray(masks[name]) > 127 for name in ("whole", "wood", "foliage"))
    ys, xs = np.nonzero(whole)
    if len(xs) == 0 or ys.min() >= BASE[1]:
        return {}
    height = BASE[1] - ys.min()
    leaves = np.nonzero(foliage)
    foot = wood[int(BASE[1] - height * 0.15):BASE[1]].sum(axis=1)
    return {
        "reach to the left": (BASE[0] - xs.min()) / height,
        "reach to the right": (xs.max() - BASE[0]) / height,
        "lowest point": (BASE[1] - ys.max()) / height,
        "trunk width near the foot": float(np.median(foot)) / height,
        "foliage centre, sideways": (float(leaves[1].mean()) - BASE[0]) / height if len(leaves[1]) else 0.0,
        "foliage centre, up": (BASE[1] - float(leaves[0].mean())) / height if len(leaves[0]) else 0.0,
        "foliage part of the outline": foliage.sum() / whole.sum(),
    }


def look(folder):
    """Writes best.png (photo, trace, plant, difference) and prints the scores and proportions."""
    best = json.loads((folder / "best.json").read_text())
    trace, photo, wood, foliage = read_trace(folder)
    size = 512
    with tempfile.TemporaryDirectory() as scratch:
        picture = snapshots([best["species"]], Path(scratch), size=size)[0]
        view = views_of(picture, size)[best["turn"]]
        left = best["turn"] * size
        plant = Image.open(picture).convert("RGBA").crop((left, 0, left + size, size))
    theirs, ours = on_canvas(wood, foliage, trace["base"]), on_canvas(*view)

    shared = padded_box(ImageChops.lighter(theirs["whole"], ours["whole"]))
    on_white = Image.new("RGBA", plant.size, SURFACE)
    on_white.alpha_composite(plant)
    draw_panels([
        ("Photo", photo),
        ("Trace", coloured(theirs).crop(shared)),
        (f"Best plant, {best['scores']['total']:.1f} of 100", on_white.convert("RGB").crop(padded_box(plant))),
        ("Blue: missing. Orange: too much", difference(theirs, ours).crop(shared)),
    ], folder / "best.png")

    print(f"\nBest: design {best['design']}, seed {best['species']['seed']}, "
          f"turned {best['turn'] * 360 // TURNS} degrees")
    print("  ".join(f"{name} {value:.1f}" for name, value in best["scores"].items()))
    wanted, grown = proportions(theirs), proportions(ours)
    print(f"\n{'in heights of the plant':<30}{'photo':>8}{'plant':>8}")
    for name in wanted:
        print(f"{name:<30}{wanted[name]:>8.2f}{grown.get(name, math.nan):>8.2f}")


def padded_box(plant):
    left, top, right, bottom = plant.getbbox() or (0, 0, *plant.size)
    return max(0, left - 10), max(0, top - 10), min(plant.width, right + 10), min(plant.height, bottom + 10)


def coloured(masks):
    wood, foliage = (np.asarray(masks[name])[..., None] / 255 for name in ("wood", "foliage"))
    paper = np.full((CANVAS[1], CANVAS[0], 3), 252.0)
    paper += wood * (np.array(STEM_COLOURS[0]) - paper)
    paper += foliage * (np.array((0x5E, 0x8C, 0x31)) - paper)
    return Image.fromarray(paper.astype(np.uint8))


def difference(theirs, ours):
    wanted, grown = (np.asarray(masks["whole"])[..., None] / 255 for masks in (theirs, ours))
    paper = np.full((CANVAS[1], CANVAS[0], 3), 252.0)
    for amount, colour in (
        (np.minimum(wanted, grown), (0xC3, 0xC2, 0xB7)),
        (np.clip(wanted - grown, 0, 1), (0x2A, 0x78, 0xD6)),
        (np.clip(grown - wanted, 0, 1), (0xEB, 0x68, 0x34)),
    ):
        paper += amount * (np.array(colour) - paper)
    return Image.fromarray(paper.astype(np.uint8))


def draw_panels(panels, file):
    width, height, title = 560, 440, 40
    sheet = Image.new("RGB", (width * 2, (height + title) * 2), SURFACE)
    draw = ImageDraw.Draw(sheet)
    for index, (name, picture) in enumerate(panels):
        x, y = index % 2 * width, index // 2 * (height + title)
        scale = min((width - 20) / picture.width, height / picture.height)
        shown = picture.resize((round(picture.width * scale), round(picture.height * scale)), Image.Resampling.LANCZOS)
        draw.text((x + 12, y + 10), name, fill=INK, font=ImageFont.load_default(20))
        sheet.paste(shown, (x + (width - shown.width) // 2, y + title + (height - shown.height) // 2))
    sheet.save(file)


def draw_falloff(history, file):
    """The best score of all after every round, with a rule where each design starts."""
    scale = 2
    width, height = 900 * scale, 460 * scale
    left, right, top, bottom = 60 * scale, 70 * scale, 80 * scale, 50 * scale
    best = np.maximum.accumulate([row["best"] for row in history])
    typical = [row["typical"] for row in history]
    ceiling = min(100, math.ceil(max(best) / 10 + 0.5) * 10)
    floor = max(0, math.floor(min(typical) / 10) * 10)

    def at(index, score):
        across = index / max(1, len(history) - 1)
        up = (score - floor) / (ceiling - floor)
        return left + across * (width - left - right), height - bottom - up * (height - top - bottom)

    sheet = Image.new("RGB", (width, height), SURFACE)
    draw = ImageDraw.Draw(sheet)
    small, large = ImageFont.load_default(12 * scale), ImageFont.load_default(17 * scale)
    draw.text((left, 14 * scale), "How close the best plant comes to the photo, 0-100", fill=INK, font=large)
    draw.text((left, 40 * scale), "Line: best so far. Dots: the middle candidate of each round.", fill=MUTED, font=small)
    for score in range(floor, ceiling + 1, 10):
        y = at(0, score)[1]
        draw.line((left, y, width - right, y), fill=GRID, width=scale)
        draw.text((left - 10 * scale, y), str(score), fill=MUTED, font=small, anchor="rm")
    for index, row in enumerate(history):
        if row["round"] == 1:
            x = at(index, floor)[0]
            draw.line((x, top, x, height - bottom), fill=GRID, width=scale)
            draw.text((x + 4 * scale, top - 2 * scale), f"design {row['design']}", fill=MUTED, font=small, anchor="lb")
    for index, score in enumerate(typical):
        x, y = at(index, score)
        draw.ellipse((x - 3 * scale, y - 3 * scale, x + 3 * scale, y + 3 * scale), fill="#c3c2b7")
    line = [at(index, score) for index, score in enumerate(best)]
    if len(line) > 1:
        draw.line(line, fill=SERIES, width=2 * scale, joint="curve")
    x, y = line[-1]
    draw.ellipse((x - 5 * scale, y - 5 * scale, x + 5 * scale, y + 5 * scale), fill=SERIES)
    draw.text((x + 10 * scale, y), f"{best[-1]:.1f}", fill=INK, font=large, anchor="lm")
    draw.text(((left + width - right) / 2, height - 14 * scale), f"{len(history)} rounds of {CANDIDATES} plants",
              fill=MUTED, font=small, anchor="mb")
    sheet.resize((width // scale * 2, height // scale * 2)).save(file)


def draw_trace(folder):
    trace, photo, wood, foliage = read_trace(folder)
    pixels = np.asarray(photo).astype(float)
    for mask, colour in ((wood, (0xEB, 0x68, 0x34)), (foliage, (0x2A, 0x78, 0xD6))):
        pixels[mask] = pixels[mask] * 0.5 + np.array(colour) * 0.5
    sheet = Image.fromarray(pixels.astype(np.uint8))
    draw = ImageDraw.Draw(sheet)
    x, y = trace["base"]
    draw.line((x - 30, y, x + 30, y), fill="red", width=3)
    draw.line((x, y - 30, x, y + 30), fill="red", width=3)
    sheet.save(folder / "trace.png")
    print(f"Wrote {folder / 'trace.png'}: wood orange, foliage blue, the base a red cross.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["start", "trace", "tune", "look"])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--rounds", type=int, default=40, help="the most rounds one design gets")
    parser.add_argument("--photo", type=Path, help="the photo, for start")
    arguments = parser.parse_args()
    if arguments.command == "start":
        if not arguments.photo:
            parser.error("start needs --photo")
        return start(arguments.folder, arguments.photo)
    if arguments.command == "trace":
        return draw_trace(arguments.folder)
    # The client needs a screen, even for a hidden window.
    if sys.platform == "linux" and not os.environ.get("DISPLAY") and not os.environ.get("WAYLAND_DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", sys.executable, *sys.argv])
    if arguments.command == "tune":
        return tune(arguments.folder, arguments.rounds)
    return look(arguments.folder)


if __name__ == "__main__":
    main()
