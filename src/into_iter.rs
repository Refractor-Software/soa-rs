use crate::{
    __alloc::alloc::Global,
    Slice, Soa, SoaRaw, Soars,
    iter_raw::{IterRaw, IterRawAdapter, iter_with_raw},
};
use core::{
    alloc::Allocator,
    fmt::Debug,
    iter::FusedIterator,
    mem::{needs_drop, size_of},
    ptr::NonNull,
};

/// An iterator that moves out of a [`Soa`].
///
/// This struct is created by the [`into_iter`] method, provided by the
/// [`IntoIterator`] trait.
///
/// [`Soa`]: crate::Soa
/// [`into_iter`]: crate::Soa::into_iter
pub struct IntoIter<T, A = Global>
where
    T: Soars,
    A: Allocator,
{
    pub(crate) iter_raw: IterRaw<T, Self>,
    pub(crate) ptr: NonNull<u8>,
    pub(crate) cap: usize,
    pub(crate) alloc: A,
}

impl<T, A> IterRawAdapter<T> for IntoIter<T, A>
where
    T: Soars,
    A: Allocator,
{
    type Item = T;

    unsafe fn item_from_raw(raw: T::Raw) -> Self::Item {
        unsafe { raw.get() }
    }
}

impl<T> Default for IntoIter<T>
where
    T: Soars,
{
    fn default() -> Self {
        Soa::<T>::new().into_iter()
    }
}

impl<T, A> Debug for IntoIter<T, A>
where
    T: Soars,
    A: Allocator,
    for<'a> T::Ref<'a>: Debug,
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:?}", self.as_slice())
    }
}

impl<T, A> IntoIter<T, A>
where
    T: Soars,
    A: Allocator,
{
    /// Returns an immutable slice of all elements that have not been yielded
    /// yet.
    pub fn as_slice(&self) -> &Slice<T> {
        unsafe { self.iter_raw.as_slice() }
    }

    /// Returns a mutable slice of all elements that have not been yielded yet.
    pub fn as_mut_slice(&mut self) -> &mut Slice<T> {
        unsafe { self.iter_raw.as_mut_slice() }
    }
}

impl<T, A> Drop for IntoIter<T, A>
where
    T: Soars,
    A: Allocator,
{
    fn drop(&mut self) {
        if needs_drop::<T>() {
            for _ in self.by_ref() {}
        }

        if size_of::<T>() > 0 && self.cap > 0 {
            unsafe {
                <T::Raw as SoaRaw>::from_parts(self.ptr, self.cap).dealloc(self.cap, &self.alloc)
            }
        }
    }
}

iter_with_raw!(IntoIter<T, A>; A);
