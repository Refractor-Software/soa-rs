use serde::de::DeserializeSeed;
use soa_rs::{Soa, SoaClone, SoaSeed, Soars, TryReserveError, soa};
use std::{
    alloc::{AllocError, Allocator, Global, Layout},
    cell::{Cell, RefCell},
    collections::HashMap,
    ptr::NonNull,
    rc::Rc,
};

#[derive(Default)]
struct State {
    live: RefCell<HashMap<NonNull<u8>, Layout>>,
    allocations: Cell<usize>,
    fail: Cell<bool>,
}

impl Drop for State {
    fn drop(&mut self) {
        assert!(self.live.get_mut().is_empty());
    }
}

/// Leaves `grow` and `shrink` at their defaults, so every resize moves the
/// block and shows up as an `allocate` and a `deallocate`.
#[derive(Clone, Default)]
struct Tracking(Rc<State>);

unsafe impl Allocator for Tracking {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        if self.0.fail.get() {
            return Err(AllocError);
        }
        let ptr = Global.allocate(layout)?;
        self.0.live.borrow_mut().insert(ptr.cast(), layout);
        self.0.allocations.update(|n| n + 1);
        Ok(ptr)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        assert_eq!(self.0.live.borrow_mut().remove(&ptr), Some(layout));
        unsafe { Global.deallocate(ptr, layout) }
    }
}

#[derive(Soars, SoaClone, Clone, Debug, PartialEq)]
#[soa_derive(Debug, PartialEq)]
struct Row {
    a: u8,
    #[align(64)]
    b: u32,
    c: String,
}

#[derive(Soars, SoaClone, Clone, Debug, PartialEq)]
#[soa_derive(Debug, PartialEq)]
struct Zst;

fn row(i: u8) -> Row {
    Row {
        a: i,
        b: u32::from(i) * 1000,
        c: i.to_string(),
    }
}

fn rows(len: u8, alloc: Tracking) -> Soa<Row, Tracking> {
    let mut soa = Soa::<Row, _>::new_in(alloc);
    soa.extend((0..len).map(row));
    soa
}

fn assert_rows(soa: &Soa<Row, Tracking>, len: u8) {
    assert!(soa.b().as_ptr().addr().is_multiple_of(64));
    assert!(soa.iter().map(Row::soa_clone).eq((0..len).map(row)));
}

#[test]
fn grow_and_shrink() {
    let alloc = Tracking::default();
    let mut soa = Soa::<Row, _>::new_in(alloc.clone());
    for i in 0..50 {
        soa.push(row(i));
        assert_rows(&soa, i + 1);
    }
    assert_eq!(alloc.0.allocations.get(), 5);
    soa.reserve_exact(100);
    assert_eq!(soa.capacity(), 150);
    assert_rows(&soa, 50);
    soa.shrink_to(60);
    assert_rows(&soa, 50);
    soa.truncate(7);
    soa.shrink_to_fit();
    assert_eq!(soa.capacity(), 7);
    assert_rows(&soa, 7);
    assert_eq!(alloc.0.live.borrow().len(), 1);
    soa.clear();
    soa.shrink_to_fit();
    assert!(alloc.0.live.borrow().is_empty());
    soa.push(row(0));
    assert_rows(&soa, 1);
}

#[test]
fn grow_and_shrink_in_place() {
    let mut soa = Soa::<Row, Global>::new_in(Global);
    soa.extend((0..50).map(row));
    soa.truncate(9);
    soa.shrink_to_fit();
    assert_eq!(soa.capacity(), 9);
    assert!(soa.into_iter().eq((0..9).map(row)));
}

#[test]
fn empty_and_zero_sized_do_not_allocate() {
    let alloc = Tracking::default();
    drop(Soa::<Row, _>::new_in(alloc.clone()));
    drop(Soa::<Row, _>::with_capacity_in(0, alloc.clone()).into_iter());
    drop(Soa::<Row, _>::new_in(alloc.clone()).clone());

    alloc.0.fail.set(true);
    let mut zst = Soa::<Zst, _>::try_with_capacity_in(10, alloc.clone()).unwrap();
    zst.try_reserve(10).unwrap();
    zst.try_push(Zst).unwrap();
    zst.shrink_to_fit();
    assert_eq!(zst.capacity(), usize::MAX);
    assert_eq!(
        zst.try_reserve(usize::MAX),
        Err(TryReserveError::CapacityOverflow)
    );
    assert_eq!(zst.clone().into_iter().count(), 1);
    assert_eq!(alloc.0.allocations.get(), 0);
}

#[test]
fn into_iter_frees_before_dropping_allocator() {
    let mut iter = rows(10, Tracking::default()).into_iter();
    assert_eq!(iter.next(), Some(row(0)));
    assert_eq!(iter.next_back(), Some(row(9)));
    drop(iter);
}

#[test]
fn clone_uses_source_allocator() {
    let alloc = Tracking::default();
    let soa = rows(10, alloc.clone());
    let mut clone = soa.clone();
    assert!(Rc::ptr_eq(&clone.allocator().0, &alloc.0));
    assert_eq!(alloc.0.live.borrow().len(), 2);
    assert_eq!(clone, soa);

    let other = Tracking::default();
    clone.clone_from(&rows(3, other.clone()));
    assert!(Rc::ptr_eq(&clone.allocator().0, &alloc.0));
    assert_rows(&clone, 3);
}

#[test]
fn append_between_allocators() {
    let mut dst = rows(3, Tracking::default());
    let mut src = Soa::<Row, _>::new_in(Tracking::default());
    src.extend((3..10).map(row));
    dst.append(&mut src);
    drop(src);
    assert_rows(&dst, 10);
}

#[test]
fn failed_allocation_leaves_container_unchanged() {
    let alloc = Tracking::default();
    alloc.0.fail.set(true);
    assert!(matches!(
        Soa::<Row, _>::try_with_capacity_in(4, alloc.clone()),
        Err(TryReserveError::AllocError { .. })
    ));
    let mut empty = Soa::<Row, _>::new_in(alloc.clone());
    assert!(empty.try_push(row(0)).is_err());
    assert_eq!((empty.len(), empty.capacity()), (0, 0));

    alloc.0.fail.set(false);
    let mut soa = rows(8, alloc.clone());
    assert_eq!(soa.capacity(), 8);
    alloc.0.fail.set(true);
    let ptr = soa.a().as_ptr();
    for result in [
        soa.try_push(row(8)),
        soa.try_reserve(1),
        soa.try_reserve_exact(1),
    ] {
        assert!(matches!(result, Err(TryReserveError::AllocError { .. })));
    }
    assert_eq!((soa.a().as_ptr(), soa.capacity()), (ptr, 8));
    assert_rows(&soa, 8);

    alloc.0.fail.set(false);
    soa.try_push(row(8)).unwrap();
    assert_rows(&soa, 9);
}

#[test]
fn capacity_overflow() {
    let alloc = Tracking::default();
    let mut soa = rows(8, alloc.clone());
    for n in [usize::MAX, usize::MAX / 2, isize::MAX as usize / 8] {
        let expected = Err(TryReserveError::CapacityOverflow);
        assert_eq!(soa.try_reserve(n), expected);
        assert_eq!(soa.try_reserve_exact(n), expected);
        assert_eq!(
            Soa::<Row, _>::try_with_capacity_in(n, alloc.clone()).err(),
            expected.err()
        );
    }
    assert_eq!(soa.capacity(), 8);
    assert_rows(&soa, 8);
}

#[test]
#[should_panic(expected = "capacity overflow")]
fn reserve_panics_on_capacity_overflow() {
    rows(1, Tracking::default()).reserve(usize::MAX);
}

#[test]
fn serialize() {
    #[derive(Soars)]
    #[soa_derive(include(Ref), serde::Serialize)]
    struct Test(u8);

    let mut soa = Soa::<Test, _>::new_in(Tracking::default());
    soa.push(Test(1));
    assert_eq!(serde_json::to_string(&soa).unwrap(), "[1]");
}

#[test]
fn deserialize() {
    #[derive(Soars, serde::Deserialize)]
    struct Test(u8);

    let alloc = Tracking::default();
    let mut json = serde_json::Deserializer::from_str("[1, 2, 3]");
    let soa: Soa<Test, _> = SoaSeed::new_in(alloc.clone())
        .deserialize(&mut json)
        .unwrap();
    assert_eq!(soa.f0(), [1, 2, 3]);
    assert_eq!(alloc.0.live.borrow().len(), 1);

    let mut json = serde_json::Deserializer::from_str("[1, true]");
    let seed = SoaSeed::<Test, _>::new_in(alloc.clone());
    assert!(seed.deserialize(&mut json).is_err());
    assert_eq!(alloc.0.live.borrow().len(), 1);
}

#[test]
fn from_iter_in() {
    let alloc = Tracking::default();
    let array: [Row; 5] = std::array::from_fn(|i| row(i as u8));
    let cloned = Soa::from_iter_in(array.iter().cloned(), alloc.clone());
    let moved = Soa::from_iter_in(array, alloc.clone());
    assert_rows(&cloned, 5);
    assert_rows(&moved, 5);
    assert_eq!(alloc.0.allocations.get(), 2);

    let unsized_hint = std::iter::successors(Some(0), |i| (*i < 9).then_some(i + 1));
    assert_rows(&Soa::from_iter_in(unsized_hint.map(row), alloc), 10);
}

#[test]
fn macro_in() {
    #[derive(Soars, Debug, PartialEq)]
    #[soa_derive(Debug, PartialEq)]
    struct NotClone(u8);

    let alloc = Tracking::default();
    let none: [Soa<Row, _>; 3] = [
        soa![in alloc.clone()],
        soa![in alloc.clone();],
        soa![in alloc.clone(); row(0); 0],
    ];
    assert!(none.iter().all(|soa| soa.is_empty()));
    assert_eq!(alloc.0.allocations.get(), 0);

    assert_rows(&soa![in alloc.clone(); row(0), row(1), row(2),], 3);
    assert_eq!(soa![in alloc.clone(); NotClone(7); 1].f0(), [7]);
    for n in 0..6 {
        let soa = soa![in alloc.clone(); row(3); n];
        assert!(Rc::ptr_eq(&soa.allocator().0, &alloc.0));
        assert_eq!(soa.a(), vec![3; n]);
    }
}

#[test]
fn raw_parts() {
    let alloc = Tracking::default();
    let soa = rows(5, alloc.clone());
    let (ptr, len, cap, returned) = soa.into_raw_parts_with_alloc();
    assert!(Rc::ptr_eq(&returned.0, &alloc.0));
    assert_eq!(Rc::strong_count(&alloc.0), 2);
    let soa = unsafe { Soa::<Row, _>::from_raw_parts_in(ptr, len, cap, returned) };
    assert_rows(&soa, 5);
}

#[test]
fn into_vec() {
    let alloc = Tracking::default();
    let soa = rows(5, alloc.clone());
    let other = Tracking::default();
    let cloned = soa.idx(1..4).to_vec_in(other.clone());
    assert!(cloned.iter().cloned().eq((1..4).map(row)));
    assert_eq!(other.0.live.borrow().len(), 1);

    let moved: Vec<Row, Tracking> = soa.into();
    assert!(Rc::ptr_eq(&moved.allocator().0, &alloc.0));
    assert!(moved.iter().cloned().eq((0..5).map(row)));
    assert_eq!(alloc.0.live.borrow().len(), 1);
}
