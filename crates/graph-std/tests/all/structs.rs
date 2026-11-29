//! A struct's and a choice's default store is one implementation of `Store`, and a Rust
//! type of your own can replace it. Everything marked "generated" is written here by hand
//! as the code generator is meant to write it (see DESIGN.md).

use graph_std::{copy, FromKnown, Known, ListStore, ListView, Store, Str, StrView, VecList};

// ---------------------------------------------------------------- a struct
//
//     Point: { x: Int32, y: Int32 };

/// Generated, from the definition: a look at a `Point`, whichever store keeps it. Each
/// field is looked at through the store of the set it is said to be in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLook<'a> {
    pub x: <i32 as Store>::Look<'a>,
    pub y: <i32 as Store>::Look<'a>,
}

/// Generated, from the definition: what it takes to make a `Point`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointParts {
    pub x: i32,
    pub y: i32,
}

/// Generated: the default store of `Point`, a Rust struct of its stored fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Store for Point {
    type Look<'a> = PointLook<'a>;
    type Parts = PointParts;
    fn look(&self) -> PointLook<'_> {
        PointLook { x: self.x.look(), y: self.y.look() }
    }
    fn make(p: PointParts) -> Self {
        Point { x: p.x, y: p.y }
    }
    fn from_look(l: PointLook<'_>) -> Self {
        Point { x: i32::from_look(l.x), y: i32::from_look(l.y) }
    }
}

/// Generated: a known `Point` built in `const` code.
impl<K: Known<Data = PointParts>> FromKnown<K> for Point {
    const VALUE: Self = Point { x: K::DATA.x, y: K::DATA.y };
}

/// Your own store of `Point`, named with `Point.build.rust: "crate::PackedPoint"; Point.build.visible: true;`: both fields
/// in one `u64`. It answers the same look, so it is closed (exactly `x` and `y`) and
/// everything generated code does with a `Point` works on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PackedPoint(u64);

impl PackedPoint {
    pub const fn pack(x: i32, y: i32) -> Self {
        PackedPoint(((x as u32 as u64) << 32) | (y as u32 as u64))
    }
}

impl Store for PackedPoint {
    type Look<'a> = PointLook<'a>;
    type Parts = PointParts;
    fn look(&self) -> PointLook<'_> {
        PointLook { x: (self.0 >> 32) as u32 as i32, y: self.0 as u32 as i32 }
    }
    fn make(p: PointParts) -> Self {
        PackedPoint::pack(p.x, p.y)
    }
    fn from_look(l: PointLook<'_>) -> Self {
        PackedPoint::pack(l.x, l.y)
    }
}

impl<K: Known<Data = PointParts>> FromKnown<K> for PackedPoint {
    const VALUE: Self = PackedPoint::pack(K::DATA.x, K::DATA.y);
}

/// Generated for `origin: Point: { x: 0, y: -5 };`.
#[allow(non_camel_case_types)]
struct __known_origin;
impl Known for __known_origin {
    type Data = PointParts;
    const DATA: PointParts = PointParts { x: 0, y: -5 };
}

/// What generated code does with any store `S` of `Point`: read `x`, and make one.
fn shifted<S>(p: &S) -> S
where
    for<'a> S: Store<Parts = PointParts, Look<'a> = PointLook<'a>>,
{
    let l = p.look();
    S::make(PointParts { x: l.x + 1, y: l.y })
}

#[test]
fn struct_default_and_own_store_agree() {
    let parts = PointParts { x: -3, y: 7 };
    let a = Point::make(parts);
    let b = PackedPoint::make(parts);
    assert_eq!(a.look(), b.look());
    assert_eq!(shifted(&a).look(), shifted(&b).look());
}

#[test]
fn struct_copied_between_stores() {
    let a = Point { x: 1, y: -2 };
    let b: PackedPoint = copy(&a);
    assert_eq!(b.look(), PointLook { x: 1, y: -2 });
    let c: Point = copy(&b);
    assert_eq!(c, a);
}

#[test]
fn known_struct_in_const() {
    let a = const { <Point as FromKnown<__known_origin>>::VALUE };
    let b = const { <PackedPoint as FromKnown<__known_origin>>::VALUE };
    assert_eq!(a, Point { x: 0, y: -5 });
    assert_eq!(b.look(), a.look());
}

// ---------------------------------------------------------------- a choice
//
//     Inc:  { kind: "inc", x: Int32, result: x + 1 };
//     Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
//     Step: Inc | Dbl;
//
// `kind` is known to one value and `result` is computed, so neither is stored.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inc {
    pub x: i32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dbl {
    pub x: i32,
}

macro_rules! one_field_store {
    ($t:ident) => {
        impl Store for $t {
            type Look<'a> = $t;
            type Parts = $t;
            fn look(&self) -> $t {
                *self
            }
            fn make(p: $t) -> $t {
                p
            }
            fn from_look(l: $t) -> $t {
                l
            }
        }
    };
}
one_field_store!(Inc);
one_field_store!(Dbl);

/// Generated: a look at a `Step`: which alternative it is, and a look at that one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StepLook<'a> {
    Inc(<Inc as Store>::Look<'a>),
    Dbl(<Dbl as Store>::Look<'a>),
}

/// Generated: what it takes to make a `Step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StepParts {
    Inc(Inc),
    Dbl(Dbl),
}

/// Generated: the default store of `Step`, an `enum`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Inc(Inc),
    Dbl(Dbl),
}

impl Store for Step {
    type Look<'a> = StepLook<'a>;
    type Parts = StepParts;
    fn look(&self) -> StepLook<'_> {
        match self {
            Step::Inc(i) => StepLook::Inc(i.look()),
            Step::Dbl(d) => StepLook::Dbl(d.look()),
        }
    }
    fn make(p: StepParts) -> Self {
        match p {
            StepParts::Inc(i) => Step::Inc(i),
            StepParts::Dbl(d) => Step::Dbl(d),
        }
    }
    fn from_look(l: StepLook<'_>) -> Self {
        match l {
            StepLook::Inc(i) => Step::Inc(Inc::from_look(i)),
            StepLook::Dbl(d) => Step::Dbl(Dbl::from_look(d)),
        }
    }
}

/// Your own store of `Step`: which one as a sign bit of a wider number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactStep(i64);

impl Store for CompactStep {
    type Look<'a> = StepLook<'a>;
    type Parts = StepParts;
    fn look(&self) -> StepLook<'_> {
        if self.0 < 0 {
            StepLook::Dbl(Dbl { x: (!self.0) as i32 })
        } else {
            StepLook::Inc(Inc { x: self.0 as i32 })
        }
    }
    fn make(p: StepParts) -> Self {
        match p {
            StepParts::Inc(i) => CompactStep(i.x as u32 as i64),
            StepParts::Dbl(d) => CompactStep(!(d.x as u32 as i64)),
        }
    }
    fn from_look(l: StepLook<'_>) -> Self {
        match l {
            StepLook::Inc(i) => Self::make(StepParts::Inc(i)),
            StepLook::Dbl(d) => Self::make(StepParts::Dbl(d)),
        }
    }
}

/// `run: { step: Step, out: step.result };`, as generated code reads it from any store.
fn out<S>(step: &S) -> i64
where
    for<'a> S: Store<Look<'a> = StepLook<'a>>,
{
    match step.look() {
        StepLook::Inc(i) => i.x as i64 + 1,
        StepLook::Dbl(d) => d.x as i64 * 2,
    }
}

#[test]
fn choice_default_and_own_store_agree() {
    for parts in [
        StepParts::Inc(Inc { x: 5 }),
        StepParts::Dbl(Dbl { x: 5 }),
        StepParts::Inc(Inc { x: -1 }),
        StepParts::Dbl(Dbl { x: i32::MIN }),
        StepParts::Inc(Inc { x: i32::MAX }),
    ] {
        let a = Step::make(parts);
        let b = CompactStep::make(parts);
        assert_eq!(a.look(), b.look(), "{parts:?}");
        assert_eq!(out(&a), out(&b));
        let c: Step = copy(&b);
        assert_eq!(c, a);
    }
}

// ---------------------------------------------------------------- fields kept by other stores
//
//     Track: { name: Str, points: [Point; _] };
//
// Each field is kept by the store of the set it is said to be in: `name` by `Str`,
// `points` by the list store of `[Point; _]` (here the default, `VecList`).

#[derive(Clone, Copy, Debug)]
pub struct TrackLook<'a> {
    pub name: <Str as Store>::Look<'a>,
    pub points: <VecList<Point> as Store>::Look<'a>,
}

pub struct TrackParts {
    pub name: Str,
    pub points: VecList<Point>,
}

#[derive(Clone, Debug)]
pub struct Track {
    name: Str,
    points: VecList<Point>,
}

impl Store for Track {
    type Look<'a> = TrackLook<'a>;
    type Parts = TrackParts;
    fn look(&self) -> TrackLook<'_> {
        TrackLook { name: self.name.look(), points: self.points.look() }
    }
    fn make(p: TrackParts) -> Self {
        Track { name: p.name, points: p.points }
    }
    fn from_look(l: TrackLook<'_>) -> Self {
        Track { name: Str::from_look(l.name), points: VecList::from_look(l.points) }
    }
}

#[test]
fn nested_fields_are_looked_at_without_copying() {
    let t = Track::make(TrackParts {
        name: Str::from("walk"),
        points: VecList::from_members([Point { x: 0, y: 0 }, Point { x: 3, y: 4 }]),
    });
    let l = t.look();
    assert_eq!(l.name, StrView("walk"));
    assert_eq!(l.points.len(), 2);
    assert_eq!(l.points.get(1), Some(PointLook { x: 3, y: 4 }));
    let t2: Track = copy(&t);
    assert_eq!(t2.points.as_slice(), t.points.as_slice());
}
