//! Named choices: enums whose names parse and print the same way.

use std::fmt;

/// An enum with a fixed external name for each value.
pub trait Named: Copy + Eq + fmt::Debug + 'static {
    /// What a value of this enum is called in messages, e.g. `phyllo`.
    const WHAT: &'static str;
    /// Every value, in declaration order.
    const ALL: &'static [Self];
    /// Every external name, in the same order as `ALL`.
    const NAMES: &'static [&'static str];
    /// The external name of `self`.
    fn as_str(self) -> &'static str;
}

/// A name that isn't one of an enum's values.
#[derive(Clone, Debug, PartialEq)]
pub struct UnknownName {
    /// What kind of value was asked for (`Named::WHAT`).
    pub what: &'static str,
    /// The name that was given.
    pub got: String,
    /// The names that would have been accepted.
    pub allowed: &'static [&'static str],
}

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} \"{}\" is not one of {}.",
            self.what,
            self.got,
            self.allowed.join(", ")
        )
    }
}

impl std::error::Error for UnknownName {}

/// Finds the value of `T` whose external name is exactly `s`.
///
/// `s`: the name to look up; case and spaces count.
/// Returns the value, or an `UnknownName` listing every accepted name.
pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName> {
    T::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
        .ok_or_else(|| UnknownName {
            what: T::WHAT,
            got: s.to_owned(),
            allowed: T::NAMES,
        })
}

/// Declares a fieldless enum from one `Variant => "name"` list, and implements `Named`,
/// `FromStr` and `Display` for it. `ALL` and `NAMES` come from the same list, so neither
/// can miss a variant.
#[macro_export]
macro_rules! kebab_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident : $what:literal { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name { $(#[doc = concat!("`", $text, "`")] $variant),+ }

        impl $crate::kinds::Named for $name {
            const WHAT: &'static str = $what;
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            const NAMES: &'static [&'static str] = &[$($text),+];
            fn as_str(self) -> &'static str { match self { $(Self::$variant => $text),+ } }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::kinds::UnknownName;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> { $crate::kinds::parse(s) }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str($crate::kinds::Named::as_str(*self))
            }
        }
    };
}

kebab_enum! {
    /// The azimuth step from one fork to the next.
    pub enum Phyllo: "phyllo" { Planar => "planar", Golden => "golden", Decussate => "decussate", Random => "random" }
}

kebab_enum! {
    /// Which foliage a plant carries.
    pub enum FoliageKind: "foliage kind" { Needles => "needles", Leaves => "leaves", None => "none" }
}

kebab_enum! {
    /// How central a field is: `primary` fields shape the tree, `detail` fields fine-tune it.
    pub enum Tier: "tier" { Primary => "primary", Detail => "detail" }
}

/// One named choice, with its type erased: what it's called, its names, and a check for one name.
pub struct Kind {
    /// `Named::WHAT` of the enum.
    pub what: &'static str,
    /// `Named::NAMES` of the enum.
    pub names: &'static [&'static str],
    /// Parses one name, keeping only whether it was accepted.
    pub check: fn(&str) -> Result<(), UnknownName>,
}

impl Kind {
    /// The command-line spelling of this kind: spaces become dashes (`foliage-kind`).
    pub fn arg(&self) -> String {
        self.what.replace(' ', "-")
    }
}

/// The `Kind` entry for the enum `T`.
pub const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
        check: |s| parse::<T>(s).map(drop),
    }
}

/// Every named choice in the schema, as `flora-kinds` lists them. A new `kebab_enum!` used by a field belongs here.
pub const KINDS: &[Kind] = &[kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];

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

    /// A caller with its own `Result` alias in scope can still use the macro.
    #[allow(dead_code)]
    mod shadowed_result {
        type Result<T> = std::result::Result<T, ()>;
        crate::kebab_enum! {
            /// Test-only.
            pub enum Probe: "probe" { One => "one" }
        }
    }

    #[test]
    fn empty_name_gets_the_usual_message() {
        assert_eq!(
            parse::<Phyllo>("").unwrap_err().to_string(),
            r#"phyllo "" is not one of planar, golden, decussate, random."#
        );
    }

    #[test]
    fn names_are_exact() {
        ["Golden", " golden", ""]
            .iter()
            .for_each(|s| assert!(parse::<Phyllo>(s).is_err(), "{s:?}"));
    }
}
