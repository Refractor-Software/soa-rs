use crate::{__alloc::alloc::Global, Soa, Soars};
use serde::{
    de::{Deserialize, DeserializeSeed, Deserializer, SeqAccess, Visitor},
    ser::{Serialize, SerializeSeq, Serializer},
};
use core::{
    alloc::Allocator,
    fmt::{self, Formatter},
    marker::PhantomData,
};

impl<T, A> Serialize for Soa<T, A>
where
    T: Soars,
    A: Allocator,
    for<'a> T::Ref<'a>: Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(self.len()))?;
        for el in self {
            seq.serialize_element(&el)?;
        }
        seq.end()
    }
}

impl<'de, T> Deserialize<'de> for Soa<T>
where
    T: Soars + Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        SoaSeed::new_in(Global).deserialize(deserializer)
    }
}

/// Deserializes a [`Soa`] that allocates with a given allocator.
pub struct SoaSeed<T, A> {
    alloc: A,
    marker: PhantomData<T>,
}

impl<T, A> SoaSeed<T, A> {
    /// Constructs a seed for a `Soa` that will allocate with `alloc`.
    pub fn new_in(alloc: A) -> Self {
        Self {
            alloc,
            marker: PhantomData,
        }
    }
}

impl<'de, T, A> DeserializeSeed<'de> for SoaSeed<T, A>
where
    T: Soars + Deserialize<'de>,
    A: Allocator,
{
    type Value = Soa<T, A>;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(SoaVisitor(self))
    }
}

struct SoaVisitor<T, A>(SoaSeed<T, A>);

impl<'de, T, A> Visitor<'de> for SoaVisitor<T, A>
where
    T: Soars + Deserialize<'de>,
    A: Allocator,
{
    type Value = Soa<T, A>;

    fn expecting(&self, formatter: &mut Formatter) -> fmt::Result {
        formatter.write_str("a sequence of maps")
    }

    fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
    where
        S: SeqAccess<'de>,
    {
        let mut out = Soa::<T, A>::new_in(self.0.alloc);
        while let Some(next) = seq.next_element()? {
            out.push(next);
        }
        Ok(out)
    }
}
