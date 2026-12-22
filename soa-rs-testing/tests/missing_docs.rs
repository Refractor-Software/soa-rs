//! Compiles public types under `deny(missing_docs)`.

#![deny(missing_docs)]

use soa_rs::{Soa, SoaClone, Soars, soa};

/// Named fields
#[derive(Soars, SoaClone, Clone, Debug, PartialEq)]
#[soa_derive(Debug, PartialEq)]
#[soa_array]
pub struct Named {
    /// First
    pub a: u8,
    /// Second
    pub b: u32,
}

/// Unnamed fields
#[derive(Soars, SoaClone, Clone, Debug, PartialEq)]
#[soa_derive(Debug, PartialEq)]
#[soa_array]
pub struct Tuple(
    /// First
    pub u8,
    /// Second
    pub u32,
);

/// No fields
#[derive(Soars, SoaClone, Clone, Debug, PartialEq)]
pub struct Unit;

#[test]
fn public_types_need_no_extra_docs() {
    let named = soa![Named { a: 1, b: 2 }];
    let tuple = soa![Tuple(3, 4)];
    let unit: Soa<Unit> = soa![Unit];
    assert_eq!(named.b(), [2]);
    assert_eq!(tuple.f1(), [4]);
    assert_eq!(unit.len(), 1);
}
