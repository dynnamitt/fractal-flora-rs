//! Classes: the defaults and natural ranges of a kind of plant, and the advice they give.

use crate::growth::fork::{LEAD_MIN, side_max};
use crate::species::kinds::{Class, FoliageKind, name_of, names_of};
use crate::species::{Resolved, SparseSpec, parse, range_text};

/// How far the side ratio may pass its cap before it counts, for float noise.
const SIDE_EPSILON: f64 = 1e-9;

/// One class: what it sets, and what reads as natural for it.
#[derive(Debug)]
pub struct ClassRules {
    /// The class's name as messages use it, e.g. `herb or flower`.
    pub label: &'static str,
    /// Whether this is a natural class; only those decide what is alien.
    pub natural: bool,
    /// The class's layer, as species JSON (its `class` names itself).
    pub defaults: &'static str,
    /// Natural ranges: `(path, low, high)`.
    pub ranges: &'static [(&'static str, f64, f64)],
    /// Foliage kinds that fit; empty means the class has no opinion.
    pub foliage_kinds: &'static [FoliageKind],
}

const CONIFER: ClassRules = ClassRules {
    label: "conifer",
    natural: true,
    defaults: r#"{"class":"conifer","foliage":{"kind":"needles"},"world":{"gravity":0.9,"light":0.7}}"#,
    ranges: &[
        ("form.kids", 2.0, 3.0),
        ("form.angle", 40.0, 90.0),
        ("form.curl", -5.0, 5.0),
        ("world.gravity", 0.2, 1.5),
        ("world.light", 0.0, 1.2),
        ("form.depth", 4.0, 10.0),
        ("form.trunkLean", 0.0, 30.0),
        ("form.trunkBend", -50.0, 50.0),
    ],
    foliage_kinds: &[FoliageKind::Needles, FoliageKind::None],
};

const BROADLEAF: ClassRules = ClassRules {
    label: "broadleaf tree",
    natural: true,
    defaults: r#"{"class":"broadleaf","foliage":{"kind":"leaves"},"world":{"gravity":0.35,"light":0.55}}"#,
    ranges: &[
        ("form.kids", 2.0, 3.0),
        ("form.angle", 20.0, 70.0),
        ("form.curl", -5.0, 5.0),
        ("world.gravity", 0.0, 1.2),
        ("world.light", 0.0, 1.2),
        ("form.depth", 5.0, 12.0),
        ("form.trunkLean", 0.0, 30.0),
        ("form.trunkBend", -50.0, 50.0),
    ],
    foliage_kinds: &[FoliageKind::Leaves, FoliageKind::None],
};

const SHRUB: ClassRules = ClassRules {
    label: "shrub",
    natural: true,
    defaults: r#"{"class":"shrub","foliage":{"kind":"leaves","perTip":5,"size":1.4},"form":{"trunkLen":4,"kids":3,"angle":30,"baseR":1.5},"world":{"gravity":0.3,"light":0.6}}"#,
    ranges: &[
        ("form.kids", 2.0, 4.0),
        ("form.angle", 15.0, 60.0),
        ("form.curl", -8.0, 8.0),
        ("world.gravity", 0.0, 1.0),
        ("world.light", 0.0, 1.2),
        ("form.trunkLen", 2.0, 10.0),
        ("form.trunkLean", 0.0, 45.0),
        ("form.trunkBend", -50.0, 50.0),
    ],
    foliage_kinds: &[FoliageKind::Leaves, FoliageKind::None],
};

const HERB: ClassRules = ClassRules {
    label: "herb or flower",
    natural: true,
    defaults: r#"{"class":"herb","wood":{"domes":true},"foliage":{"kind":"leaves","perTip":3,"size":1.2},"form":{"depth":6,"baseR":0.5,"trunkLen":6,"minR":0.02},"world":{"gravity":0.15,"light":0.8}}"#,
    ranges: &[
        ("form.kids", 2.0, 8.0),
        ("form.angle", 10.0, 60.0),
        ("form.curl", -10.0, 10.0),
        ("world.gravity", 0.0, 0.8),
        ("world.light", 0.0, 1.5),
        ("form.baseR", 0.1, 1.5),
        ("form.depth", 2.0, 8.0),
        ("form.trunkLean", 0.0, 45.0),
        ("form.trunkBend", -50.0, 50.0),
    ],
    foliage_kinds: &[FoliageKind::Leaves, FoliageKind::None],
};

const EXPERIMENTAL: ClassRules = ClassRules {
    label: "experimental (alien)",
    natural: false,
    defaults: r#"{"class":"experimental"}"#,
    ranges: &[],
    foliage_kinds: &[],
};

const REFERENCE: ClassRules = ClassRules {
    label: "reference fixture (not a plant)",
    natural: false,
    defaults: r#"{"class":"reference"}"#,
    ranges: &[],
    foliage_kinds: &[],
};

impl Class {
    /// The class's defaults, natural ranges and kinds.
    pub fn rules(self) -> &'static ClassRules {
        match self {
            Class::Conifer => &CONIFER,
            Class::Broadleaf => &BROADLEAF,
            Class::Shrub => &SHRUB,
            Class::Herb => &HERB,
            Class::Experimental => &EXPERIMENTAL,
            Class::Reference => &REFERENCE,
        }
    }

    /// The class's own layer, read from its defaults.
    ///
    /// Returns the layer. Panics if the defaults don't parse or name another class: they are
    /// this crate's text, so a fault there is a bug here, never one in the user's file.
    pub fn layer(self) -> SparseSpec {
        let layer = parse(self.rules().defaults)
            .unwrap_or_else(|e| panic!("the {self:?} class defaults don't parse: {e}"));
        assert_eq!(
            layer.class, self,
            "the {self:?} class defaults name another class"
        );
        layer
    }
}

/// What a species does that its class wouldn't, or no natural class would. Never an error.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advice {
    /// Values outside the class's natural ranges, unusual kinds, and the side-ratio cap.
    pub warnings: Vec<String>,
    /// Traits no natural class has.
    pub alien: Vec<String>,
}

/// A warning when the foliage `kind` is not one of the kinds a class expects.
fn unusual(kind: FoliageKind, expected: &[FoliageKind], label: &str) -> Option<String> {
    (!expected.is_empty() && !expected.contains(&kind)).then(|| {
        format!(
            "foliage “{}” is unusual for a {label} (expects {}).",
            name_of(kind),
            names_of(expected)
        )
    })
}

/// Advice for a resolved species: its class's natural ranges and kinds, the traits no natural class has, and the side-ratio cap.
///
/// - `resolved`: the species after all its layers.
///
/// Returns the warnings and alien traits, in the reference's order.
pub fn advise(resolved: &Resolved) -> Advice {
    let rules = resolved.class.rules();
    let label = rules.label;
    let out_of_range = rules.ranges.iter().filter_map(|&(path, low, high)| {
        resolved
            .number(path)
            .filter(|value| !(low..=high).contains(value))
            .map(|value| {
                format!(
                    "{path} = {value} is outside the natural {label} range {}.",
                    range_text(low, high)
                )
            })
    });
    let unusual_kind = unusual(resolved.foliage.kind(), rules.foliage_kinds, label);
    let cap = side_max(resolved.form.kids);
    let capped = (resolved.form.rad_side > cap + SIDE_EPSILON).then(|| {
        format!(
            "With {} children per fork, the side ratio is capped at {cap:.3} so the leader keeps {:.0}% of the radius.",
            resolved.form.kids,
            LEAD_MIN * 100.0
        )
    });
    Advice {
        warnings: out_of_range.chain(unusual_kind).chain(capped).collect(),
        alien: alien(resolved),
    }
}

/// A foliage kind none of the natural classes has, as an alien trait.
fn no_natural_class_has(
    kind: FoliageKind,
    kinds_per_class: impl IntoIterator<Item = &'static [FoliageKind]>,
) -> Option<String> {
    kinds_per_class
        .into_iter()
        .all(|kinds| !kinds.contains(&kind))
        .then(|| format!("foliage {} (no natural class has it)", name_of(kind)))
}

/// Traits outside every natural class: a range that every natural class has and all of them
/// leave, or a kind none of them has.
fn alien(resolved: &Resolved) -> Vec<String> {
    let natural: Vec<&ClassRules> = Class::ALL
        .iter()
        .map(|class| class.rules())
        .filter(|rules| rules.natural)
        .collect();
    let outside_all = |path: &str, value: f64| {
        natural.iter().all(|rules| {
            rules
                .ranges
                .iter()
                .find(|&&(p, _, _)| p == path)
                .is_some_and(|&(_, low, high)| !(low..=high).contains(&value))
        })
    };
    // A path counts only when every natural class has it, so the first one's paths are every candidate, in order.
    let candidates = natural.first().map_or(&[][..], |rules| rules.ranges);
    let ranges = candidates.iter().filter_map(|&(path, _, _)| {
        resolved
            .number(path)
            .filter(|&value| outside_all(path, value))
            .map(|value| format!("{path} = {value} (no natural class goes there)"))
    });
    let foliage = no_natural_class_has(
        resolved.foliage.kind(),
        natural.iter().map(|r| r.foliage_kinds),
    );
    ranges.chain(foliage).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::fields::{Leaves, Needles};
    use crate::species::kinds::Class;
    use crate::species::{Foliage, Resolved, load};

    #[test]
    fn every_class_layer_parses_and_resolves() {
        Class::ALL.iter().for_each(|&class| {
            let layer = class.layer();
            assert!(Resolved::core(class).with(&layer).is_ok(), "{class:?}");
        });
    }

    #[test]
    fn every_range_path_names_a_number() {
        let core = Resolved::core(Class::Experimental);
        Class::ALL
            .iter()
            .flat_map(|class| class.rules().ranges)
            .for_each(|&(path, _, _)| assert!(core.number(path).is_some(), "{path}"));
    }

    #[test]
    fn herb_defaults_reach_the_species() {
        let r = load(r#"{"class":"herb"}"#).unwrap();
        assert!(r.wood.domes);
        assert_eq!(
            r.foliage,
            Foliage::Leaves(Leaves {
                per_tip: 3,
                size: 1.2
            })
        );
    }

    #[test]
    fn switching_kind_drops_the_class_fields() {
        let r = load(r#"{"class":"herb","foliage":{"kind":"needles"}}"#).unwrap();
        assert_eq!(r.foliage, Foliage::Needles(Needles::default()));
    }

    #[test]
    fn natural_ranges_warn() {
        let advice = advise(&load(r#"{"class":"conifer","form":{"kids":5}}"#).unwrap());
        assert!(
            advice
                .warnings
                .contains(&"form.kids = 5 is outside the natural conifer range 2–3.".to_owned()),
            "{advice:?}"
        );
    }

    #[test]
    fn a_negative_natural_range_reads_apart() {
        let advice = advise(&load(r#"{"class":"conifer","form":{"curl":20}}"#).unwrap());
        assert_eq!(
            advice.warnings,
            ["form.curl = 20 is outside the natural conifer range -5 – 5."]
        );
    }

    #[test]
    fn a_strongly_bent_trunk_warns_in_every_natural_class() {
        ["conifer", "broadleaf", "shrub", "herb"]
            .iter()
            .for_each(|class| {
                let bent = |lean, bend| {
                    let form = format!(r#"{{"trunkLean":{lean},"trunkBend":{bend}}}"#);
                    load(&format!(r#"{{"class":"{class}","form":{form}}}"#)).unwrap()
                };
                assert_eq!(advise(&bent(30, -50)), Advice::default(), "{class}");
                let advice = advise(&bent(50, 60));
                assert_eq!(advice.warnings.len(), 2, "{class}: {advice:?}");
                assert_eq!(advice.alien.len(), 2, "{class}: {advice:?}");
            });
    }

    #[test]
    fn unusual_kinds_warn() {
        let advice = advise(&load(r#"{"class":"herb","foliage":{"kind":"needles"}}"#).unwrap());
        assert_eq!(
            advice.warnings,
            ["foliage “needles” is unusual for a herb or flower (expects leaves or none)."]
        );
    }

    #[test]
    fn side_ratio_is_capped() {
        let advice =
            advise(&load(r#"{"class":"experimental","form":{"kids":3,"radSide":0.7}}"#).unwrap());
        assert_eq!(
            advice.warnings,
            [
                "With 3 children per fork, the side ratio is capped at 0.648 so the leader keeps 40% of the radius."
            ]
        );
    }

    #[test]
    fn a_kind_no_natural_class_has_is_alien() {
        let advice =
            advise(&load(r#"{"class":"experimental","foliage":{"kind":"mixed"}}"#).unwrap());
        assert_eq!(advice.alien, ["foliage mixed (no natural class has it)"]);
    }
}
