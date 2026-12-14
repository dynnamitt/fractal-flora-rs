//! Named choices: enums whose names parse and print the same way.

use std::fmt;

/// Joins the allowed names in a message.
const LIST_SEP: &str = ", ";

/// A closed set of choices, each with exactly one name.
pub trait Named: Copy + Eq + fmt::Debug + 'static {
    /// What the choice is called, in messages and on the command line, e.g. `foliage-kind`.
    const WHAT: &'static str;
    /// Every variant, in declaration order.
    const ALL: &'static [Self];
    /// Every name, in the same order as `ALL`.
    const NAMES: &'static [&'static str];
    /// The variant's name.
    fn as_str(self) -> &'static str;
}

/// A name that is not one of the allowed ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownName {
    /// What was being named, e.g. `phyllo`.
    pub what: &'static str,
    /// The name as given.
    pub got: String,
    /// The names that would have been accepted.
    pub allowed: Vec<&'static str>,
}

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} \"{}\" is not one of {}.",
            self.what,
            self.got,
            self.allowed.join(LIST_SEP)
        )
    }
}

impl std::error::Error for UnknownName {}

/// Finds the variant whose name is exactly `s`.
///
/// - `s`: the name, compared as is (no trimming, no case folding).
///
/// Returns the variant, or an [`UnknownName`] listing the allowed names.
pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName> {
    lookup(T::WHAT, s, T::ALL, |v| v.as_str()).copied()
}

/// Finds the entry called `got`: the one lookup behind every name the schema accepts.
///
/// - `what`: what the entries are called in the message, e.g. `phyllo`.
/// - `got`: the name to look for, compared as is.
/// - `entries`: the entries to search.
/// - `name`: gives each entry's name.
///
/// Returns the first entry named `got`, or an [`UnknownName`] listing every name.
pub fn lookup<'a, T>(
    what: &'static str,
    got: &str,
    entries: &'a [T],
    name: impl Fn(&T) -> &'static str,
) -> Result<&'a T, UnknownName> {
    entries
        .iter()
        .find(|e| name(e) == got)
        .ok_or_else(|| UnknownName {
            what,
            got: got.to_owned(),
            allowed: entries.iter().map(&name).collect(),
        })
}

/// Declares an enum from one `Variant => "name"` list, with `Named`, `FromStr` and `Display`.
///
/// ```
/// flora_core::kebab_enum! {
///     /// A coin.
///     pub enum Coin: "coin" { Heads => "heads", Tails => "tails" }
/// }
/// assert_eq!("tails".parse::<Coin>().unwrap(), Coin::Tails);
/// ```
#[macro_export]
macro_rules! kebab_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident: $what:literal { $($variant:ident => $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $(
                #[doc = concat!("`", $text, "`")]
                $variant,
            )+
        }

        impl $crate::schema::kinds::Named for $name {
            const WHAT: &'static str = $what;
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            const NAMES: &'static [&'static str] = &[$($text),+];
            fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }

        impl ::core::str::FromStr for $name {
            type Err = $crate::schema::kinds::UnknownName;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> {
                $crate::schema::kinds::parse(s)
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str($crate::schema::kinds::Named::as_str(*self))
            }
        }
    };
}

kebab_enum! {
    /// How the children of a fork turn around their parent, fork after fork.
    pub enum Phyllo: "phyllo" {
        Planar => "planar",
        Golden => "golden",
        Decussate => "decussate",
        Random => "random",
    }
}

kebab_enum! {
    /// What grows at the tips: needles, leaves, or nothing.
    pub enum FoliageKind: "foliage-kind" {
        Needles => "needles",
        Leaves => "leaves",
        None => "none",
    }
}

kebab_enum! {
    /// How much a field matters: primary fields shape the tree, detail fields fine-tune it.
    pub enum Tier: "tier" {
        Primary => "primary",
        Detail => "detail",
    }
}

/// What every registry lookup calls a kind in its message.
const KIND_WHAT: &str = "kind";

/// One kind of named choice, with the enum type erased.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    /// What the choice is called, in messages and on the command line, e.g. `foliage-kind`.
    pub what: &'static str,
    /// Every allowed name.
    pub names: &'static [&'static str],
}

impl Kind {
    /// Checks one name against the kind's names.
    ///
    /// - `s`: the name, compared as is.
    ///
    /// Returns `Ok`, or an [`UnknownName`] listing the allowed names.
    pub fn check(&self, s: &str) -> Result<(), UnknownName> {
        lookup(self.what, s, self.names, |n| *n).map(drop)
    }
}

/// The registry entry for the named choice `T`.
///
/// Returns a [`Kind`] that lists and checks `T`'s names.
pub const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
    }
}

/// Every kind of named choice in the schema.
pub const KINDS: &[Kind] = &[kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];

/// Finds a kind in [`KINDS`] by name.
///
/// - `what`: the kind's name, e.g. `foliage-kind`.
///
/// Returns the kind, or an [`UnknownName`] listing every kind.
pub fn find(what: &str) -> Result<&'static Kind, UnknownName> {
    lookup(KIND_WHAT, what, KINDS, |k| k.what)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trips<T: Named + std::str::FromStr>()
    where
        T::Err: std::fmt::Debug,
    {
        assert_eq!(T::ALL.len(), T::NAMES.len());
        T::ALL
            .iter()
            .for_each(|&v| assert_eq!(v.as_str().parse::<T>().unwrap(), v));
    }

    #[test]
    fn every_kind_round_trips() {
        round_trips::<Phyllo>();
        round_trips::<FoliageKind>();
        round_trips::<Tier>();
    }

    #[test]
    fn unknown_name_lists_the_allowed_ones() {
        assert_eq!(
            parse::<Phyllo>("spiral").unwrap_err().to_string(),
            r#"phyllo "spiral" is not one of planar, golden, decussate, random."#
        );
    }

    #[test]
    fn names_are_exact() {
        ["Golden", " golden", ""]
            .iter()
            .for_each(|s| assert!(parse::<Phyllo>(s).is_err(), "{s:?}"));
    }

    #[test]
    fn registry_names_are_command_line_words() {
        assert_eq!(
            KINDS.iter().map(|k| k.what).collect::<Vec<_>>(),
            ["phyllo", "foliage-kind", "tier"]
        );
    }

    #[test]
    fn registry_checks_without_knowing_the_enum() {
        let foliage = find(FoliageKind::WHAT).unwrap();
        assert!(foliage.check("needles").is_ok());
        assert_eq!(
            foliage.check("moss").unwrap_err().to_string(),
            r#"foliage-kind "moss" is not one of needles, leaves, none."#
        );
        assert_eq!(
            find("bark").unwrap_err().to_string(),
            r#"kind "bark" is not one of phyllo, foliage-kind, tier."#
        );
    }

    /// Expands the macro next to a local `Result`, `Option` and `Default`.
    #[allow(dead_code)]
    mod shadowed_result {
        type Result = ();
        type Option = ();
        trait Default {}
        crate::kebab_enum! {
            /// probe
            pub enum Probe: "probe" { A => "a" }
        }
    }
}
