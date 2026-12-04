use crate::internal::result::SbeResult;
use crate::internal::serde::ser::SbeSerializer;
use crate::sbe;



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
/// The order is read from the schema at runtime: [`sbe::MessageSchema::byte_order`]
/// carries the `byteOrder` declared once at the schema root (little-endian by
/// default). The same function therefore emits either convention depending on the
/// schema passed in, with no type-level parameter and no change to the call. Every
/// multibyte primitive is converted through that order; single-octet types
/// (`char`, `int8`, `uint8`) have no byte order and are unaffected.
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
/// # Schema
///
/// The `schema` argument is the [`sbe::MessageSchema`] the value is encoded
/// with. Its `header_type` composite (by default the conventional eight-octet
/// `messageHeader`) defines the header layout, and it supplies the schema id and
/// version written into that header. It also resolves each top-level message by
/// name to its `blockLength` and `templateId`.
///
/// # Messages only
///
/// SBE has no primitive messages. A schema describes the *body* of each
/// message, while every transmission begins with the standard `messageHeader`;
/// consequently the top-level `value` must be a message declared in the schema
/// (a struct or unit struct whose name matches an `<sbe:message>`). A bare
/// scalar such as `i32` or `bool` is rejected with
/// [`Error::InvalidMessageType`](crate::Error::InvalidMessageType) before any octet
/// is written.
///
/// # Errors
///
/// This function returns a [`crate::Error`] if `value` cannot be represented as
/// SBE (for example an `i128`/`u128`, a `char` outside the SBE `char` domain,
/// variable-length data whose `uint16` length prefix would overflow, or a
/// top-level value that is not a message declared in the schema), or if the
/// underlying writer reports an I/O error.
///
/// # Examples
/// ```rust
/// use serde_sbe::sbe;
/// use std::io::{self, Write};
///
/// // SBE has no primitive messages: the top-level value must be a message
/// // declared in the schema. A message with an empty body is a unit struct.
/// #[derive(serde::Serialize)]
/// struct Ping;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///
///   // The standard message header, declared once as an SBE composite
///   let members = [
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16)),
///   ];
///   let types = [
///       sbe::Encoding::Composite(sbe::CompositeType::new("messageHeader").with_members(&members)),
///   ];
///   let messages = [sbe::Message::new("Ping", 1)];
///
///   // The schema the value is encoded with (schemaId 91, version 2)
///   let schema = sbe::MessageSchema::new(91, 2)
///       .with_types(&types)
///       .with_messages(&messages);
///
///   // Create a writer, wrapped into a buffering one
///   let mut writer = io::BufWriter::new(Vec::new());
///
///   // Serialize the message, then flush the buffer owned by the caller
///   serde_sbe::to_writer(&mut writer, &schema, &Ping)?;
///   writer.flush()?;
///
///   // Recover the serialized bytes: the eight-octet message header
///   let sbe_bytes = writer.into_inner()?;
///   assert_eq!(
///       &sbe_bytes[..],
///       &[0x00, 0x00, 0x01, 0x00, 0x5B, 0x00, 0x02, 0x00][..]
///   );
///   Ok(())
/// }
/// ```
#[cfg(feature = "std")]
pub fn to_writer<W, T>(write: &mut W, schema: &sbe::MessageSchema<'_>, value: &T) -> SbeResult<()>
where
    W: std::io::Write,
    T: serde::Serialize,
{
    let mut serializer = SbeSerializer::new(schema, write);
    value.serialize(&mut serializer)
}


/// Serializes a Rust value of type `T` into a heap-allocated vector of bytes.
///
/// The returned [`Vec<u8>`](alloc::vec::Vec) holds the complete SBE-encoded
/// representation of `value`. It is the `no_std`-with-`alloc` counterpart of
/// `to_writer`: instead of streaming into a caller-provided sink, it grows an
/// in-memory buffer for you. For a strictly `no_std` alternative that requires
/// no heap allocator, see [`to_slice`].
///
/// # Byte order
///
/// The order is read from the schema at runtime: [`sbe::MessageSchema::byte_order`]
/// carries the `byteOrder` declared once at the schema root (little-endian by
/// default). The same function therefore emits either convention depending on the
/// schema passed in, with no type-level parameter and no change to the call. Every
/// multibyte primitive is converted through that order; single-octet types
/// (`char`, `int8`, `uint8`) have no byte order and are unaffected.
///
/// This function is available only when the `alloc` (or `std`) feature is
/// enabled.
///
/// # Schema
///
/// The `schema` argument is the [`sbe::MessageSchema`] the value is encoded
/// with. Its `header_type` composite (by default the conventional eight-octet
/// `messageHeader`) defines the header layout, and it supplies the schema id and
/// version written into that header. It also resolves each top-level message by
/// name to its `blockLength` and `templateId`.
///
/// # Messages only
///
/// SBE has no primitive messages. A schema describes the *body* of each
/// message, while every transmission begins with the standard `messageHeader`;
/// consequently the top-level `value` must be a message declared in the schema
/// (a struct or unit struct whose name matches an `<sbe:message>`). A bare
/// scalar such as `i32` or `bool` is rejected with
/// [`Error::InvalidMessageType`](crate::Error::InvalidMessageType) before any octet
/// is written.
///
/// # Errors
///
/// This function returns a [`crate::Error`] if `value` cannot be represented as
/// SBE (for example an `i128`/`u128`, a `char` outside the SBE `char` domain,
/// variable-length data whose `uint16` length prefix would overflow, or a
/// top-level value that is not a message declared in the schema).
///
/// # Examples
/// ```rust
/// use serde_sbe::sbe;
///
/// // SBE has no primitive messages: the top-level value must be a message
/// // declared in the schema. A message with an empty body is a unit struct.
/// #[derive(serde::Serialize)]
/// struct Ping;
///
/// fn main() -> Result<(), serde_sbe::Error> {
///   // The standard message header, declared once as an SBE composite
///   let members = [
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16)),
///   ];
///   let types = [
///       sbe::Encoding::Composite(sbe::CompositeType::new("messageHeader").with_members(&members)),
///   ];
///   let messages = [sbe::Message::new("Ping", 1)];
///
///   // The schema the value is encoded with (schemaId 91, version 2)
///   let schema = sbe::MessageSchema::new(91, 2)
///       .with_types(&types)
///       .with_messages(&messages);
///
///   // Serialize the message to a heap-allocated, growable vector of bytes
///   let sbe_bytes: Vec<u8> = serde_sbe::to_vec(&Ping, &schema)?;
///
///   // The eight-octet header: blockLength, templateId, schemaId, version
///   assert_eq!(
///       &sbe_bytes[..],
///       &[0x00, 0x00, 0x01, 0x00, 0x5B, 0x00, 0x02, 0x00][..]
///   );
///   Ok(())
/// }
/// ```
#[cfg(feature = "alloc")]
pub fn to_vec<T>(value: &T, schema: &sbe::MessageSchema<'_>) -> SbeResult<alloc::vec::Vec<u8>>
where 
    T: serde::Serialize,
{
    let mut vec = alloc::vec::Vec::new();
    let mut serializer = SbeSerializer::new(schema, &mut vec);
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
/// The order is read from the schema at runtime: [`sbe::MessageSchema::byte_order`]
/// carries the `byteOrder` declared once at the schema root (little-endian by
/// default). The same function therefore emits either convention depending on the
/// schema passed in, with no type-level parameter and no change to the call. Every
/// multibyte primitive is converted through that order; single-octet types
/// (`char`, `int8`, `uint8`) have no byte order and are unaffected.
///
/// # Schema
///
/// The `schema` argument is the [`sbe::MessageSchema`] the value is encoded
/// with. Its `header_type` composite (by default the conventional eight-octet
/// `messageHeader`) defines the header layout, and it supplies the schema id and
/// version written into that header. It also resolves each top-level message by
/// name to its `blockLength` and `templateId`.
///
/// # Messages only
///
/// SBE has no primitive messages. A schema describes the *body* of each
/// message, while every transmission begins with the standard `messageHeader`;
/// consequently the top-level `value` must be a message declared in the schema
/// (a struct or unit struct whose name matches an `<sbe:message>`). A bare
/// scalar such as `i32` or `bool` is rejected with
/// [`Error::InvalidMessageType`](crate::Error::InvalidMessageType) before any octet
/// is written.
///
/// # Errors
///
/// If `buf` is too small to hold the serialized value, the underlying sink
/// reports an `embedded_io::ErrorKind::WriteZero` (an attempted write could not
/// write any data), which surfaces as [`Error::IO`](crate::Error::IO); the bytes
/// already written up to that point remain at the start of `buf`. This function
/// also returns a [`crate::Error`] if `value` cannot be represented as SBE (for
/// example an `i128`/`u128`, a `char` outside the SBE `char` domain,
/// variable-length data whose `uint16` length prefix would overflow, or a
/// top-level value that is not a message declared in the schema).
///
/// # Examples
/// ```rust
/// use serde_sbe::sbe;
///
/// // SBE has no primitive messages: the top-level value must be a message
/// // declared in the schema. A message with an empty body is a unit struct.
/// #[derive(serde::Serialize)]
/// struct Ping;
///
/// fn main() -> Result<(), serde_sbe::Error> {
///   // The standard message header, declared once as an SBE composite
///   let members = [
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
///       sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16)),
///   ];
///   let types = [
///       sbe::Encoding::Composite(sbe::CompositeType::new("messageHeader").with_members(&members)),
///   ];
///   let messages = [sbe::Message::new("Ping", 1)];
///
///   // The schema the value is encoded with (schemaId 91, version 2)
///   let schema = sbe::MessageSchema::new(91, 2)
///       .with_types(&types)
///       .with_messages(&messages);
///
///   // Create a fixed-size stack-allocated buffer
///   let mut buf = [0u8; 8];
///
///   // Serialize the message (the header is written for us)
///   let written = serde_sbe::to_slice(&Ping, &schema, &mut buf)?;
///   assert_eq!(written, 8);
///   assert_eq!(buf, [0x00, 0x00, 0x01, 0x00, 0x5B, 0x00, 0x02, 0x00]);
///   Ok(())
/// }
/// ```
pub fn to_slice<T>(value: &T, schema: &sbe::MessageSchema<'_>, buf: &mut [u8]) -> SbeResult<usize>
where
    T: serde::Serialize,
{
    let original_len = buf.len();

    // Keep a local slice referring to the still-unwritten part of `buf`. The `&mut [u8]` sink
    // implementation advances it as bytes get written, so its final length tells us how many
    // bytes were consumed.
    let mut remaining: &mut [u8] = buf;
    {
        let mut serializer = SbeSerializer::new(schema, &mut remaining);
        value.serialize(&mut serializer)?;
    }

    Ok(original_len - remaining.len())
}