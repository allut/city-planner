//! Dense integer ids for world entities.
//!
//! Ids are indexes into `Vec`s, not hash keys. Iteration in id order is then
//! the canonical order everywhere, and tie-breaks such as "equal cost: lower
//! node id wins" are well defined.

/// Defines a `u32` newtype id that serializes as a bare integer.
#[macro_export]
macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash,
            ::serde::Serialize, ::serde::Deserialize, ::schemars::JsonSchema,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// The id as a `Vec` index.
            pub const fn index(self) -> usize {
                self.0 as usize
            }

            /// The id for `Vec` index `i`.
            ///
            /// # Panics
            /// If `i` does not fit in a `u32`.
            pub fn from_index(i: usize) -> Self {
                Self(u32::try_from(i).expect(concat!(stringify!($name), " index overflowed u32")))
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{}#{}", stringify!($name), self.0)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    define_id!(
        /// A test-only id.
        WidgetId
    );

    #[test]
    fn round_trips_through_index_and_json() {
        let id = WidgetId::from_index(12);
        assert_eq!(id.index(), 12);
        assert_eq!(id.to_string(), "WidgetId#12");
        assert_eq!(serde_json::to_string(&id).unwrap(), "12");
        assert_eq!(serde_json::from_str::<WidgetId>("12").unwrap(), id);
    }

    #[test]
    fn orders_by_number() {
        assert!(WidgetId(2) < WidgetId(10));
    }
}
