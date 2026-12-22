"""The measuring and the falloff, without the client: python3 -m unittest discover -s .claude/skills/botanist"""

import random
import unittest

import numpy as np

import bonsai


def plant(scale=1, lean=0, crown=20):
    """A trunk with a round crown, as (wood, foliage, base)."""
    size = 200 * scale
    ys, xs = (np.mgrid[:size, :size] + 0.5) / scale
    wood = (abs(xs - 100) < 5) & (ys > 80) & (ys < 150)
    foliage = (xs - 100 - lean) ** 2 + (ys - 70) ** 2 < crown ** 2
    return wood & ~foliage, foliage, (100 * scale, 150 * scale)


def score(ours, theirs):
    return bonsai.scores(*(bonsai.blurred(bonsai.on_canvas(*one)) for one in (ours, theirs)))["total"]


class Measuring(unittest.TestCase):
    def test_a_plant_is_its_own_likeness_at_any_size(self):
        self.assertAlmostEqual(score(plant(), plant()), 100)
        self.assertGreater(score(plant(scale=3), plant()), 95)

    def test_the_further_the_crown_the_lower_the_score(self):
        falling = [score(plant(lean=lean), plant()) for lean in (0, 10, 25, 50)]
        self.assertEqual(falling, sorted(falling, reverse=True))
        self.assertLess(falling[-1], 60)

    def test_wood_in_place_of_foliage_costs(self):
        wood, foliage, base = plant()
        self.assertLess(score((wood | foliage, foliage & False, base), plant()), 75)

    def test_no_plant_scores_nothing_and_breaks_nothing(self):
        wood, foliage, base = plant()
        self.assertEqual(score((wood & False, foliage & False, base), plant()), 0)


class Tracing(unittest.TestCase):
    def test_foliage_hides_the_wood_behind_it_but_not_in_front(self):
        limb = {"line": [[50, 90], [50, 10]], "width": [10, 4]}
        pad = [[30, 30], [70, 30], [70, 50], [30, 50]]
        behind = bonsai.masks_of_trace({"base": [50, 90], "wood": [limb], "foliage": [pad]}, (100, 100))
        front = bonsai.masks_of_trace({"base": [50, 90], "wood": [limb | {"front": True}], "foliage": [pad]}, (100, 100))
        self.assertEqual((behind[0][40, 50], behind[1][40, 50]), (False, True))
        self.assertEqual((front[0][40, 50], front[1][40, 50]), (True, False))
        self.assertGreater(front[0][85].sum(), front[0][15].sum())
        self.assertFalse(front[0][90:].any(), "the trunk is flat at the ground")


class Tuning(unittest.TestCase):
    def test_a_child_stays_inside_the_open_fields(self):
        chance = random.Random(1)
        open_fields = {"form.depth": [3, 6], "form.angle": [20.0, 40.0], "form.phyllo": ["golden", "random"]}
        one = {"class": "broadleaf", "form": {"kids": 2}}
        for _ in range(300):
            one = bonsai.child(one, open_fields, chance)
            self.assertEqual(one["form"]["kids"], 2)
            self.assertIn(one["form"].get("depth", 3), (3, 4, 5, 6))
            self.assertIsInstance(one["form"].get("depth", 3), int)
            self.assertTrue(20 <= one["form"].get("angle", 20) <= 40)
            self.assertIn(one["form"].get("phyllo", "golden"), ("golden", "random"))
        self.assertEqual(len(one["form"]), 4)

    def test_the_parents_are_the_best_of_different_seeds(self):
        found = [{"scores": {"total": total}, "species": {"seed": seed}}
                 for total, seed in ((50, 1), (60, 1), (55, 1), (40, 2), (30, 3), (20, 4), (10, 5))]
        parents = [(one["scores"]["total"], one["species"]["seed"]) for one in bonsai.fittest(found)]
        self.assertEqual(parents, [(60, 1), (40, 2), (30, 3), (20, 4)])

    def test_a_design_is_spent_when_its_last_rounds_gain_nothing(self):
        self.assertFalse(bonsai.is_spent([10, 20, 30]))
        self.assertFalse(bonsai.is_spent([10, 20, 30, 40, 50, 60, 70]))
        self.assertTrue(bonsai.is_spent([10, 40] + [40.05] * 7))

    def test_the_curve_falls_off_after_two_designs_without_a_gain(self):
        def gains(*bests, finished=(1, 2, 3, 4)):
            return bonsai.design_gains(history(*bests), finished)

        def history(*bests):
            return [{"design": number, "best": best} for number, best in enumerate(bests, 1)]

        self.assertEqual(gains(40, 55, 50), [40, 15, 0])
        self.assertFalse(bonsai.has_fallen_off(gains(40, 55, 50)))
        self.assertTrue(bonsai.has_fallen_off(gains(40, 55, 50, 55.5)))

    def test_a_design_cut_short_does_not_count_toward_the_falloff(self):
        history = [{"design": 1, "best": 50}, {"design": 2, "best": 28}, {"design": 3, "best": 50.5}]
        self.assertEqual(bonsai.design_gains(history, {1, 3}), [50, 0.5])
        self.assertEqual(bonsai.design_gains(history, set()), [])

    def test_only_fields_of_a_module_can_be_open_and_not_the_foliage_kind(self):
        self.assertIsNone(bonsai.open_mistake({"form.angle": [30.0, 90.0], "wood.domes": [True, False]}))
        for path in ("class", "seed", "foliage.kind"):
            self.assertIn(path, bonsai.open_mistake({path: ["a", "b"]}))

    def test_every_end_of_an_open_field_is_tried(self):
        ends = bonsai.at_the_ends({"class": "herb"}, {"form.angle": [30.0, 90.0], "form.phyllo": ["golden", "planar"]})
        self.assertEqual([one["form"] for one in ends],
                         [{"angle": 30.0}, {"angle": 90.0}, {"phyllo": "golden"}, {"phyllo": "planar"}])


if __name__ == "__main__":
    unittest.main()
