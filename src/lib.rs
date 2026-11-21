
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


// Our internal module defining private items
mod internal {

    // Error handling matters
    pub mod error;
    pub mod result;

    // I/O layer, fully hidden inside
    mod io {
        // Byte-order strategies: the only part of the I/O layer exposed to
        // users (see the re-export below).
        pub mod endian;
        pub mod writer;
    }

    // Re-export the byte-order types so the crate root can expose them while
    // the rest of the I/O layer stays hidden.
    pub use io::endian::{BigEndian, ByteOrder, LittleEndian};
    
    // Serde layer, with partially exposed items
    // mod serde {
    //     mod ser;
    // }
}


// RE-exports some items to the public-facing API layer

pub use internal::error::SbeError as Error;
pub use internal::result::SbeResult as Result;
