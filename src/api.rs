use crate::internal::io::endianness::ByteOrderOps;
use crate::internal::result::SbeResult;
use crate::internal::serde::ser::SbeSerializer;


// ===============================================================================
//  B Y T E   O R D E R
// ===============================================================================

/// A byte order, selected at compile time.
///
/// SBE carries no byte-order marker on the wire: the order is fixed by the
/// schema before the program is compiled. It is therefore expressed as a
/// **type** rather than as runtime state, which lets the compiler monomorphize
/// every conversion down to a direct `to_le_bytes()` / `to_be_bytes()` call.
///
/// The trait is implemented by the marker types [`LittleEndian`] (SBE's default)
/// and [`BigEndian`], and is **sealed**: it cannot be implemented by downstream
/// crates.
#[allow(private_bounds)] // sealed trait: `ByteOrderOps` is crate-private on purpose
pub trait ByteOrder: ByteOrderOps {}

/// Little-endian byte order — SBE's default.
///
/// An *uninhabited* enum: it has no variants and therefore can never be
/// constructed. It is used purely as a type-level marker to select the
/// little-endian conversions at compile time.
pub enum LittleEndian {}

/// Big-endian ("network") byte order.
///
/// An *uninhabited* enum: it has no variants and therefore can never be
/// constructed. It is used purely as a type-level marker to select the
/// big-endian conversions at compile time.
pub enum BigEndian {}

impl ByteOrder for LittleEndian {}
impl ByteOrder for BigEndian {}


// ===============================================================================
//  S E R I A L I Z A T I O N
// ===============================================================================

/// Serializes a Rust value of type `T` into a standard [`std::io::Write`] sink.
///
/// This is the streaming entry point of the crate: the value is written directly
/// into the provided writer (an in-memory buffer, a file, a network socket, the
/// console, …), without allocating an intermediate buffer.
///
/// # Byte order
///
/// SBE carries no byte-order marker on the wire: the order is fixed by the schema
/// before the program is compiled. It is therefore selected here at compile time
/// through the `B` type parameter — one of the marker types [`crate::LittleEndian`]
/// (SBE's default) or [`crate::BigEndian`]. Because `B` is known to the compiler,
/// every multi-byte primitive is converted with a direct `to_le_bytes()` /
/// `to_be_bytes()` call, with no runtime branch. Single-octet types (`char`,
/// `int8`, `uint8`) have no byte order and are unaffected.
///
/// This function is available only when the `std` feature is enabled.
///
/// # Buffering
///
/// Be aware that, to avoid accidental double buffering, this function does **not**
/// wrap the provided writer into a buffered one. Therefore, the caller should
/// provide such a buffered writer if desired.
///
/// # Flushing
///
/// This function also does **not** flush the provided writer. Flushing is a
/// property of the buffer, which belongs to the caller: only the caller knows
/// whether the bytes should be pushed out immediately or accumulated across
/// several calls, and only the caller can decide how to react to a flush
/// failure. When the writer is buffered, such as an [`std::io::BufWriter`], flush
/// it after this function returns. Note that a `BufWriter` does flush when
/// dropped, but any error raised at that point is silently discarded.
///
/// # Errors
///
/// This function returns a [`crate::Error`] if `value` cannot be represented as
/// SBE (for example an `i128`/`u128`, a `char` outside the SBE `char` domain, or
/// variable-length data whose `uint16` length prefix would overflow), or if the
/// underlying writer reports an I/O error.
///
/// # Examples
/// ```rust
/// use std::io::{self, Write};
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///
///   // Create a serializable value, such as a simple number, or a
///   // complex value for which you have implemented (or derived an
///   // implementation for) the serde::Serialize trait.
///   let value = 65000_i32;
///
///   // Create a writer, wrapped into a buffering one
///   let mut writer = io::BufWriter::new(Vec::new());
///
///   // Serialize the value, then flush the buffer owned by the caller
///   serde_sbe::to_writer::<serde_sbe::LittleEndian, _, _>(&mut writer, &value)?;
///   writer.flush()?;
///
///   // Recover the serialized bytes from the underlying buffer
///   let sbe_bytes = writer.into_inner()?;
///   Ok(())
/// }
/// ```
#[cfg(feature = "std")]
pub fn to_writer<B, W, T>(write: &mut W, value: &T) -> SbeResult<()>
where
    B: ByteOrder,
    W: std::io::Write,
    T: serde::Serialize,
{
    let mut serializer = SbeSerializer::<B, _>::new(write);
    value.serialize(&mut serializer)
}


/// Serializes a Rust value of type `T` into a heap-allocated vector of bytes.
///
/// The returned [`Vec<u8>`](alloc::vec::Vec) holds the complete SBE-encoded
/// representation of `value`. It is the `no_std`-with-`alloc` counterpart of
/// [`to_writer`]: instead of streaming into a caller-provided sink, it grows an
/// in-memory buffer for you. For a strictly `no_std` alternative that requires
/// no heap allocator, see [`to_slice`].
///
/// # Byte order
///
/// SBE carries no byte-order marker on the wire: the order is fixed by the schema
/// before the program is compiled. It is therefore selected here at compile time
/// through the `B` type parameter — one of the marker types [`crate::LittleEndian`]
/// (SBE's default) or [`crate::BigEndian`]. Because `B` is known to the compiler,
/// every multi-byte primitive is converted with a direct `to_le_bytes()` /
/// `to_be_bytes()` call, with no runtime branch. Single-octet types (`char`,
/// `int8`, `uint8`) have no byte order and are unaffected.
///
/// This function is available only when the `alloc` (or `std`) feature is
/// enabled.
///
/// # Errors
///
/// This function returns a [`crate::Error`] if `value` cannot be represented as
/// SBE (for example an `i128`/`u128`, a `char` outside the SBE `char` domain, or
/// variable-length data whose `uint16` length prefix would overflow).
///
/// # Examples
/// ```rust
/// fn main() -> Result<(), serde_sbe::Error> {
///   // Create a serializable value, such as a simple number, or a
///   // complex value for which you have implemented (or derived an
///   // implementation for) the serde::Serialize trait.
///   let value = 123_i8;
///
///   // Serialize the value to a heap-allocated, growable vector of bytes
///   let sbe_bytes: Vec<u8> = serde_sbe::to_vec::<serde_sbe::LittleEndian, _>(&value)?;
///
///   // Do something with the bytes …
///   Ok(())
/// }
/// ```
#[cfg(feature = "alloc")]
pub fn to_vec<B, T>(value: &T) -> SbeResult<alloc::vec::Vec<u8>>
where 
    B: ByteOrder,
    T: serde::Serialize,
{
    let mut vec = alloc::vec::Vec::new();
    let mut serializer = SbeSerializer::<B, _>::new(&mut vec);
    value.serialize(&mut serializer)?;
    Ok(vec)
}


/// Serializes a Rust value of type `T` into the provided byte slice.
///
/// On success, returns the number of bytes written at the beginning of `buf`. The remaining
/// (unwritten) tail of `buf` is left untouched.
///
/// This is the `no_std`-friendly counterpart of [`to_vec`]: it writes into a
/// caller-provided buffer instead of allocating a new one, and therefore
/// requires no heap allocator.
///
/// # Byte order
///
/// SBE carries no byte-order marker on the wire: the order is fixed by the schema
/// before the program is compiled. It is therefore selected here at compile time
/// through the `B` type parameter — one of the marker types [`crate::LittleEndian`]
/// (SBE's default) or [`crate::BigEndian`]. Because `B` is known to the compiler,
/// every multi-byte primitive is converted with a direct `to_le_bytes()` /
/// `to_be_bytes()` call, with no runtime branch. Single-octet types (`char`,
/// `int8`, `uint8`) have no byte order and are unaffected.
///
/// # Errors
///
/// If `buf` is too small to hold the serialized value, the underlying sink
/// reports an `embedded_io::ErrorKind::WriteZero` (an attempted write could not
/// write any data), which surfaces as [`Error::IO`](crate::Error::IO); the bytes
/// already written up to that point remain at the start of `buf`. This function
/// also returns a [`crate::Error`] if `value` cannot be represented as SBE (for
/// example an `i128`/`u128`, a `char` outside the SBE `char` domain, or
/// variable-length data whose `uint16` length prefix would overflow).
///
/// # Examples
/// ```rust
/// fn main() -> Result<(), serde_sbe::Error> {
///   // Create a serializable value, such as a simple number, or a
///   // complex value for which you have implemented (or derived an
///   // implementation for) the serde::Serialize trait.
///   let value = 123_i8;
///
///   // Create a fixed-size stack-allocated buffer
///   let mut buf = [0u8; 16];
///
///   // Serialize the value to the buffer
///   let written = serde_sbe::to_slice::<serde_sbe::LittleEndian, _>(&value, &mut buf)?;
///   let sbe_bytes = &buf[..written];
///
///   // Do something with the bytes …
///   Ok(())
/// }
/// ```
pub fn to_slice<B, T>(value: &T, buf: &mut [u8]) -> SbeResult<usize>
where
    B: ByteOrder,
    T: serde::Serialize,
{
    let original_len = buf.len();

    // Keep a local slice referring to the still-unwritten part of `buf`. The `&mut [u8]` sink
    // implementation advances it as bytes get written, so its final length tells us how many
    // bytes were consumed.
    let mut remaining: &mut [u8] = buf;
    {
        let mut serializer = SbeSerializer::<B, _>::new(&mut remaining);
        value.serialize(&mut serializer)?;
    }

    Ok(original_len - remaining.len())
}