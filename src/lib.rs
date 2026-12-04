#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

// Disable the standard library unless the "std" feature is active
#![cfg_attr(not(feature = "std"), no_std)]

// Bring heap-allocated types (String, Vec, Box) into scope whenever
// either the "alloc" or "std" feature is active
#[cfg(feature = "alloc")]
extern crate alloc;

// (Optional) Explicitly reference the std crate when the std feature is enabled,
// although standard library items are in the prelude by default.
#[cfg(feature = "std")]
extern crate std;


// The SBE schema model: Rust types that model an SBE 1.0 message schema,
// exposed publicly as `serde_sbe::sbe`.
pub mod sbe;


// Our internal module defining private items
mod internal {

    // Error handling matters
    pub mod error;
    pub mod result;

    // Name resolution over the dumb `sbe` model (viewing, not modeling).
    pub mod schema;

    // I/O layer, fully hidden inside
    pub mod io {
        // Byte-order strategies: the only part of the I/O layer exposed to
        // users (see the re-export below).
        pub mod endianness;
        pub mod encoder;
    }

    // Serde layer, with partially exposed items
    pub mod serde {
        pub mod ser;
    }
}


// Public serialization entry points.
mod api;


// RE-exports some items to the public-facing API layer

pub use internal::error::SbeError as Error;
pub use internal::result::SbeResult as Result;



pub use api::to_slice;

#[cfg(feature = "alloc")]
pub use api::to_vec;

#[cfg(feature = "std")]
pub use api::to_writer;
