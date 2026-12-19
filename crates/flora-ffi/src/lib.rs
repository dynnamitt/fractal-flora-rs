//! The C ABI of flora: C builds a species through an opaque handle and gets its mesh back.
//!
//! No geometry and no validation here: every check is the core's. Ids cross as
//! `#[repr(transparent)]` newtypes, so any number C passes is safe to receive, and a `match` decides
//! what it means. `include/flora.h` is generated from this file and only grows.
#![deny(missing_docs)]

use flora_core::mesh::card::Card;
use flora_core::mesh::{Mesh, generate};
use flora_core::species::kinds::Class;
use flora_core::species::{FieldError, Species};
use std::ffi::{CString, c_char, c_void};
use std::mem::offset_of;
use std::ptr::{self, NonNull};

/// A species being built from C. Opaque: C holds only the pointer `flora_species_init` gives.
pub struct FloraSpecies {
    /// The species as it stands: every set so far that was accepted.
    species: Species,
    /// The last refused set's message; `None` after a set that was accepted.
    error: Option<CString>,
}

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

/// A field of a species, named by its path in the species format.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraField(pub u32);

impl FloraField {
    /// `form.depth`
    pub const FORM_DEPTH: FloraField = FloraField(0);
    /// `form.kids`
    pub const FORM_KIDS: FloraField = FloraField(1);
    /// `form.phyllo`
    pub const FORM_PHYLLO: FloraField = FloraField(2);
    /// `form.angle`
    pub const FORM_ANGLE: FloraField = FloraField(3);
    /// `form.deflect`
    pub const FORM_DEFLECT: FloraField = FloraField(4);
    /// `form.lenSide`
    pub const FORM_LEN_SIDE: FloraField = FloraField(5);
    /// `form.lenLead`
    pub const FORM_LEN_LEAD: FloraField = FloraField(6);
    /// `form.radSide`
    pub const FORM_RAD_SIDE: FloraField = FloraField(7);
    /// `form.trunkLen`
    pub const FORM_TRUNK_LEN: FloraField = FloraField(8);
    /// `form.baseR`
    pub const FORM_BASE_R: FloraField = FloraField(9);
    /// `form.curl`
    pub const FORM_CURL: FloraField = FloraField(10);
    /// `form.minR`
    pub const FORM_MIN_R: FloraField = FloraField(11);
    /// `world.gravity`
    pub const WORLD_GRAVITY: FloraField = FloraField(12);
    /// `world.light`
    pub const WORLD_LIGHT: FloraField = FloraField(13);
    /// `world.prune`
    pub const WORLD_PRUNE: FloraField = FloraField(14);
    /// `noise.jitter`
    pub const NOISE_JITTER: FloraField = FloraField(15);
    /// `noise.death`
    pub const NOISE_DEATH: FloraField = FloraField(16);
    /// `noise.lenNoise`
    pub const NOISE_LEN_NOISE: FloraField = FloraField(17);
    /// `noise.wobble`
    pub const NOISE_WOBBLE: FloraField = FloraField(18);
    /// `wood.domes`
    pub const WOOD_DOMES: FloraField = FloraField(19);
    /// `wood.taper`
    pub const WOOD_TAPER: FloraField = FloraField(20);
    /// `foliage.years`
    pub const FOLIAGE_YEARS: FloraField = FloraField(21);
    /// `foliage.fascicle`
    pub const FOLIAGE_FASCICLE: FloraField = FloraField(22);
    /// `foliage.len`
    pub const FOLIAGE_LEN: FloraField = FloraField(23);
    /// `foliage.density`
    pub const FOLIAGE_DENSITY: FloraField = FloraField(24);
    /// `foliage.spread`
    pub const FOLIAGE_SPREAD: FloraField = FloraField(25);
    /// `foliage.buds`
    pub const FOLIAGE_BUDS: FloraField = FloraField(26);
    /// `foliage.perTip`
    pub const FOLIAGE_PER_TIP: FloraField = FloraField(27);
    /// `foliage.size`
    pub const FOLIAGE_SIZE: FloraField = FloraField(28);
    /// `seed`: which plant of the species to grow, a whole number.
    pub const SEED: FloraField = FloraField(29);

    /// The field's path, or `None` for an id no field has.
    fn path(self) -> Option<&'static str> {
        usize::try_from(self.0)
            .ok()
            .and_then(|index| FIELD_PATHS.get(index))
            .copied()
    }
}

/// Each field's path, by its `FloraField` id: `FIELD_PATHS[8]` is `form.trunkLen`, `FORM_TRUNK_LEN`.
const FIELD_PATHS: [&str; 30] = [
    "form.depth",
    "form.kids",
    "form.phyllo",
    "form.angle",
    "form.deflect",
    "form.lenSide",
    "form.lenLead",
    "form.radSide",
    "form.trunkLen",
    "form.baseR",
    "form.curl",
    "form.minR",
    "world.gravity",
    "world.light",
    "world.prune",
    "noise.jitter",
    "noise.death",
    "noise.lenNoise",
    "noise.wobble",
    "wood.domes",
    "wood.taper",
    "foliage.years",
    "foliage.fascicle",
    "foliage.len",
    "foliage.density",
    "foliage.spread",
    "foliage.buds",
    "foliage.perTip",
    "foliage.size",
    "seed",
];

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

/// What a vertex belongs to, so the client can colour by it. New parts are only appended.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloraPart(pub u8);

impl FloraPart {
    /// The stem.
    pub const STEM: FloraPart = FloraPart(0);
    /// The flower head.
    pub const HEAD: FloraPart = FloraPart(1);
    /// A needle: a card that is widest at its base.
    pub const NEEDLE: FloraPart = FloraPart(2);
    /// A leaf: a card that is widest 0.4 of the way to its tip.
    pub const LEAF: FloraPart = FloraPart(3);
    /// A resting bud at a needle shoot's tip: a card that is widest 0.3 of the way along.
    pub const BUD: FloraPart = FloraPart(4);
}

/// One needle, leaf or bud: a line with a width, 32 bytes without padding, so an array of them can
/// be a vertex buffer as it is. Widen each one toward the camera; none knows which way its flat side
/// faces.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloraCard {
    /// Where it grows from: x, y, z.
    pub base: [f32; 3],
    /// Where it ends.
    pub tip: [f32; 3],
    /// How wide it is at its widest.
    pub width: f32,
    /// What it is.
    pub part: FloraPart,
    /// A needle's age in years; 0 for the rest.
    pub year: u8,
    /// A random number of its own, to tell neighbours apart by; 128 for buds.
    pub shade: u8,
    /// 1 for an old needle about to drop, which yellows first; else 0.
    pub fading: u8,
}

/// `flora_gen` hands out the core's cards as these, so the two must lie alike in memory.
const _: () = {
    assert!(size_of::<FloraCard>() == size_of::<Card>());
    assert!(align_of::<FloraCard>() == align_of::<Card>());
    assert!(offset_of!(FloraCard, base) == offset_of!(Card, base));
    assert!(offset_of!(FloraCard, tip) == offset_of!(Card, tip));
    assert!(offset_of!(FloraCard, width) == offset_of!(Card, width));
    assert!(offset_of!(FloraCard, part) == offset_of!(Card, part));
    assert!(offset_of!(FloraCard, year) == offset_of!(Card, year));
    assert!(offset_of!(FloraCard, shade) == offset_of!(Card, shade));
    assert!(offset_of!(FloraCard, fading) == offset_of!(Card, fading));
};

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
    /// The foliage, beside the triangles: no triangle above belongs to it.
    pub cards: *const FloraCard,
    /// The number of cards.
    pub card_count: u32,
}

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
        cards: ptr::null(),
        card_count: 0,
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
            // `FloraCard` lies in memory as `Card` does: asserted under its declaration.
            cards: mesh.cards.as_ptr().cast(),
            card_count: length(mesh.cards.len()),
            // Last, after the arrays are read: moving the box moves no array, so the pointers
            // above stay good until `flora_mesh_unload`.
            owner: Box::into_raw(mesh).cast(),
        }
    }
}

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

/// Drops what `Box::into_raw` let go of; NULL is fine.
///
/// # Safety
///
/// `pointer` is NULL or came from `Box::into_raw` for a `T`, and is not used after.
unsafe fn reclaim<T>(pointer: *mut T) {
    // SAFETY: as the caller promises.
    drop(NonNull::new(pointer).map(|owned| unsafe { Box::from_raw(owned.as_ptr()) }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use flora_core::mesh::Part;
    use flora_core::species::fields::{Form, Leaves, Needles, Noise, Wood, World};
    use std::collections::BTreeSet;
    use std::ffi::CStr;

    /// A species, given back when the test ends.
    struct TestSpecies(*mut FloraSpecies);

    impl TestSpecies {
        fn of(class: FloraClass) -> TestSpecies {
            TestSpecies(flora_species_init(class))
        }
        fn set(&self, field: FloraField, value: f64) -> FloraStatus {
            unsafe { flora_species_set_number(self.0, field, value) }
        }
        fn get(&self, field: FloraField) -> f64 {
            unsafe { flora_species_get_number(self.0, field) }
        }
        fn error(&self) -> Option<String> {
            let message = unsafe { flora_species_error(self.0) };
            (!message.is_null()).then(|| {
                unsafe { CStr::from_ptr(message) }
                    .to_string_lossy()
                    .into_owned()
            })
        }
    }

    impl Drop for TestSpecies {
        fn drop(&mut self) {
            unsafe { flora_species_fini(self.0) }
        }
    }

    #[test]
    fn a_refused_set_keeps_the_old_value_and_says_why() {
        let herb = TestSpecies::of(FloraClass::HERB);
        let depth = herb.get(FloraField::FORM_DEPTH);
        assert_eq!(
            herb.set(FloraField::FORM_DEPTH, 14.0),
            FloraStatus::OUT_OF_RANGE
        );
        assert_eq!(
            herb.error().as_deref(),
            Some("form.depth = 14 is outside the hard range 1–12.")
        );
        assert_eq!(herb.get(FloraField::FORM_DEPTH), depth);
    }

    #[test]
    fn an_accepted_set_reads_back_and_clears_the_error() {
        let herb = TestSpecies::of(FloraClass::HERB);
        assert_eq!(
            herb.set(FloraField::FORM_DEPTH, 14.0),
            FloraStatus::OUT_OF_RANGE
        );
        assert_eq!(herb.set(FloraField::FORM_TRUNK_LEN, 30.0), FloraStatus::OK);
        assert_eq!(herb.get(FloraField::FORM_TRUNK_LEN), 30.0);
        assert_eq!(herb.error(), None);
    }

    #[test]
    fn the_seed_is_a_number_field() {
        let herb = TestSpecies::of(FloraClass::HERB);
        assert_eq!(herb.get(FloraField::SEED), 7.0);
        assert_eq!(herb.set(FloraField::SEED, 9.0), FloraStatus::OK);
        assert_eq!(herb.get(FloraField::SEED), 9.0);
        assert_eq!(herb.set(FloraField::SEED, -1.0), FloraStatus::OUT_OF_RANGE);
    }

    #[test]
    fn each_refusal_has_its_status() {
        let herb = TestSpecies::of(FloraClass::HERB);
        assert_eq!(herb.set(FloraField(9999), 1.0), FloraStatus::BAD_ID);
        assert_eq!(herb.error().as_deref(), Some("9999 is not a field id."));
        assert_eq!(
            herb.set(FloraField::WOOD_DOMES, 1.0),
            FloraStatus::WRONG_TYPE
        );
        assert_eq!(
            herb.set(FloraField::FOLIAGE_YEARS, 2.0),
            FloraStatus::NOT_IN_KIND
        );
        assert!(herb.get(FloraField::FOLIAGE_YEARS).is_nan());
        assert!(herb.get(FloraField::WOOD_DOMES).is_nan());
    }

    #[test]
    fn a_null_species_is_never_a_crash() {
        let nothing = ptr::null_mut();
        unsafe {
            assert_eq!(
                flora_species_set_number(nothing, FloraField::FORM_DEPTH, 3.0),
                FloraStatus::BAD_ID
            );
            assert!(flora_species_get_number(nothing, FloraField::FORM_DEPTH).is_nan());
            assert!(flora_species_error(nothing).is_null());
            flora_species_fini(nothing);
        }
    }

    /// Reads `count` items from C's pointer; a count of 0 never reads it.
    fn read<T: Copy>(items: *const T, count: usize) -> Vec<T> {
        match count {
            0 => Vec::new(),
            _ => unsafe { std::slice::from_raw_parts(items, count) }.to_vec(),
        }
    }

    #[test]
    fn flora_gen_gives_the_arrays_of_generate() {
        let herb = TestSpecies::of(FloraClass::HERB);
        assert_eq!(herb.set(FloraField::FORM_TRUNK_LEN, 30.0), FloraStatus::OK);
        let mesh = unsafe { flora_gen(herb.0) };
        let want = generate(
            Species::new(Class::Herb)
                .with_number("form.trunkLen", 30.0)
                .unwrap()
                .resolved(),
        );
        let vertices = mesh.vertex_count as usize;
        assert_eq!(read(mesh.positions, vertices * 3), want.positions.concat());
        assert_eq!(read(mesh.normals, vertices * 3), want.normals.concat());
        assert_eq!(read(mesh.indices, mesh.index_count as usize), want.indices);
        let parts: Vec<u8> = read(mesh.parts, vertices)
            .iter()
            .map(|part| part.0)
            .collect();
        let want_parts: Vec<u8> = want.parts.iter().map(|&part| part as u8).collect();
        assert_eq!(parts, want_parts);
        unsafe { flora_mesh_unload(mesh) };
    }

    /// Checks that a species' cards cross as the core made them, and returns how many there are.
    fn assert_cards_cross(class: FloraClass, core: Class) -> usize {
        let species = TestSpecies::of(class);
        let mesh = unsafe { flora_gen(species.0) };
        let cards = read(mesh.cards, mesh.card_count as usize);
        let want = generate(Species::new(core).resolved()).cards;
        assert_eq!(cards.len(), want.len());
        cards.iter().zip(&want).for_each(|(card, want)| {
            assert_eq!(
                (card.base, card.tip, card.width),
                (want.base, want.tip, want.width)
            );
            assert_eq!(
                (card.part.0, card.year, card.shade, card.fading),
                (want.part as u8, want.year, want.shade, want.fading.into())
            );
        });
        let count = cards.len();
        unsafe { flora_mesh_unload(mesh) };
        count
    }

    #[test]
    fn flora_gen_gives_the_cards_of_generate() {
        assert_eq!(
            assert_cards_cross(FloraClass::CONIFER, Class::Conifer),
            7309
        );
        assert!(assert_cards_cross(FloraClass::HERB, Class::Herb) > 0);
    }

    #[test]
    fn a_species_without_foliage_has_no_cards() {
        let herb = TestSpecies::of(FloraClass::HERB);
        assert_eq!(herb.set(FloraField::FOLIAGE_PER_TIP, 0.0), FloraStatus::OK);
        let mesh = unsafe { flora_gen(herb.0) };
        assert!(mesh.vertex_count > 0);
        assert_eq!(mesh.card_count, 0);
        unsafe { flora_mesh_unload(mesh) };
    }

    #[test]
    fn every_index_names_a_vertex() {
        let herb = TestSpecies::of(FloraClass::HERB);
        let mesh = unsafe { flora_gen(herb.0) };
        assert!(mesh.vertex_count > 0 && mesh.index_count % 3 == 0);
        let indices = read(mesh.indices, mesh.index_count as usize);
        assert!(indices.iter().all(|&index| index < mesh.vertex_count));
        unsafe { flora_mesh_unload(mesh) };
    }

    #[test]
    fn part_ids_follow_the_core_parts() {
        assert_eq!(
            [
                Part::Stem as u8,
                Part::Head as u8,
                Part::Needle as u8,
                Part::Leaf as u8,
                Part::Bud as u8
            ],
            [
                FloraPart::STEM.0,
                FloraPart::HEAD.0,
                FloraPart::NEEDLE.0,
                FloraPart::LEAF.0,
                FloraPart::BUD.0
            ]
        );
    }

    #[test]
    fn a_null_species_gives_the_empty_mesh_and_unloading_it_is_fine() {
        let mesh = unsafe { flora_gen(ptr::null()) };
        assert_eq!(
            (mesh.vertex_count, mesh.index_count, mesh.card_count),
            (0, 0, 0)
        );
        assert!(mesh.owner.is_null());
        unsafe { flora_mesh_unload(mesh) };
    }

    #[test]
    fn a_class_past_the_last_gives_null() {
        assert!(flora_species_init(FloraClass(6)).is_null());
    }

    #[test]
    fn class_ids_follow_the_core_classes() {
        let classes: Vec<Class> = (0..).map(FloraClass).map_while(FloraClass::class).collect();
        assert_eq!(classes, Class::ALL);
    }

    #[test]
    fn named_ids_mean_what_they_say() {
        assert_eq!(FloraClass::HERB.class(), Some(Class::Herb));
        assert_eq!(FloraField::FORM_TRUNK_LEN.path(), Some("form.trunkLen"));
        assert_eq!(FloraField::WOOD_DOMES.path(), Some("wood.domes"));
        assert_eq!(FloraField::FOLIAGE_SIZE.path(), Some("foliage.size"));
        assert_eq!(FloraField::SEED.path(), Some("seed"));
    }

    #[test]
    fn every_core_field_has_one_id() {
        // A set, not a list: the core may add a field anywhere, an id is only ever appended.
        let ids: BTreeSet<&str> = FIELD_PATHS.into_iter().collect();
        assert_eq!(ids.len(), FIELD_PATHS.len(), "a path has two ids");
        let core: BTreeSet<String> = [
            (Form::MODULE, Form::FIELD_NAMES),
            (World::MODULE, World::FIELD_NAMES),
            (Noise::MODULE, Noise::FIELD_NAMES),
            (Wood::MODULE, Wood::FIELD_NAMES),
            (Needles::MODULE, Needles::FIELD_NAMES),
            (Leaves::MODULE, Leaves::FIELD_NAMES),
        ]
        .into_iter()
        .flat_map(|(module, names)| names.iter().map(move |name| format!("{module}.{name}")))
        // The one number no module holds.
        .chain(["seed".to_owned()])
        .collect();
        assert_eq!(ids, core.iter().map(String::as_str).collect());
    }
}
