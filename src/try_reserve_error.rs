use crate::__alloc::alloc::handle_alloc_error;
use core::{
    alloc::Layout,
    error::Error,
    fmt::{self, Display, Formatter},
};

/// The error type for the `try_` methods of [`Soa`].
///
/// [`Soa`]: crate::Soa
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TryReserveError {
    /// The requested capacity exceeds the maximum allocation size.
    CapacityOverflow,
    /// The allocator returned an error.
    AllocError {
        /// The layout of the allocation request that failed.
        layout: Layout,
    },
}

impl TryReserveError {
    #[cold]
    pub(crate) fn handle(self) -> ! {
        match self {
            Self::CapacityOverflow => panic!("capacity overflow"),
            Self::AllocError { layout } => handle_alloc_error(layout),
        }
    }
}

impl Display for TryReserveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CapacityOverflow => "capacity overflow",
            Self::AllocError { .. } => "memory allocation failed",
        })
    }
}

impl Error for TryReserveError {}
