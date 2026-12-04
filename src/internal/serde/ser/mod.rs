#![allow(dead_code)]
// The serializer is being filled in one Serde model type at a time: most
// `Serializer` methods are still `todo!()`. Silence `dead_code` until the
// remaining Serde model types are implemented.

use crate::internal::error::SbeError;
use crate::internal::result::SbeResult;
use crate::internal::io::encoder::SbeEncoder;
use crate::internal::schema::SchemaView;
use crate::sbe;
use embedded_io::Write as Sink;
use serde::ser;


/// The SBE serializer
///
/// It holds a [`SchemaView`] over the [`sbe::MessageSchema`] it serializes with: an
/// SBE message carries no structural information on the wire, so the schema the
/// sender used is what gives meaning to the header and body octets. The view
/// borrows that schema and lets the serializer resolve the header layout and the
/// message templates while it serializes.
pub struct SbeSerializer<'a, S> 
where 
    S: Sink   
{
    // The schema view driving the serialization, borrowed for the serializer's lifetime
    schema: SchemaView<'a>,

    // The encoder
    encoder: SbeEncoder<'a, S>,

    // Whether the current message's header has already been written. Set once by
    // `begin_message`; every leaf scalar/unit method (as called by the Serde framework)
    // requires it, so a bare primitive offered as the top-level value is rejected
    // before any octet is produced.
    header_serialized: bool
}


#[cfg(feature = "std")]
impl<'a, W> SbeSerializer<'a, embedded_io_adapters::std::FromStd<W>> 
where 
    W: std::io::Write
{
    pub fn new(schema: &'a sbe::MessageSchema<'a>, writer: W) -> Self 
    {
        Self {
            schema: SchemaView::new(schema),
            encoder: SbeEncoder::new(schema, writer),
            header_serialized: false
        }
    }
}


#[cfg(not(feature = "std"))]
impl<'a, S> SbeSerializer<'a, S> 
where 
    S: Sink
{
    pub fn new(schema: &'a sbe::MessageSchema<'a>, sink: S) -> Self 
    {
        Self { 
            schema: SchemaView::new(schema),
            encoder: SbeEncoder::new(schema, sink),
            header_serialized: false
        }
    }
}



impl<'a, S> SbeSerializer<'a, S>
where
    S: Sink,
{
    // ---------------------------------------------------------------------------------
    //   M E S S A G E    H E A D E R    H E L P E R S
    // ---------------------------------------------------------------------------------
    
    /// Reject a bare leaf value unless a message header has already been serialized.
    ///
    /// SBE 1.0 has no "primitive message": a top-level value must be a message
    /// (a struct or unit struct) whose header the serializer writes on entry.
    /// The leaf scalar/unit methods are meaningful only inside a message body, so
    /// they fail with [`SbeError::InvalidMessageType`] — before writing anything —
    /// when called as the top-level value. `value_type` names the Rust type
    /// offered.
    fn require_header_serialized(&self, value_type: &'static str) -> SbeResult<()> {
        if self.header_serialized {
            Ok(())
        } else {
            Err(SbeError::InvalidMessageType(value_type))
        }
    }

    /// Serialize the message header for the given named message, unless one has
    /// already been serialized.
    ///
    /// Resolves `name` against the schema's message templates and, the first time,
    /// encodes the `messageHeader` as defined by the schema. This is the single choke
    /// point that flips the `header_serialized` flag, so a message's header is
    /// produced exactly once even if the entry point is re-entered (as it normally
    /// happens when the Serde framework drives the serialization process).
    fn serialize_header(&mut self, name: &'static str) -> SbeResult<()> {
        if self.header_serialized {
            return Ok(());
        }
        let message = self.schema.message(name)?;
        self.encoder.encode_header(message)?;
        self.header_serialized = true;
        Ok(())
    }
}


// Implementing `Serializer` for the exclusive reference (rather than for the
// value) mirrors Serde's recommended pattern: every `serialize_*` method takes
// `self` by value, so a by-value `Serializer` would be consumed on each call.
// With `Self = &mut SbeSerializer`, `self` is a cheap `Copy` borrow that can be
// reused and reborrowed, which is what lets the idiomatic entry point
// `value.serialize(&mut serializer)` drive a whole encoding and still leave the
// serializer usable afterward (e.g. to flush it).
//
// The borrow lifetime is elided on purpose: a single anonymous lifetime fully
// describes the self type, so no explicit `'a` parameter is needed.
impl<'a, S> ser::Serializer for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;


    // ---------------------------------------------------------------------------------
    //   S E R D E    M O D E L    S C A L A R    T Y P E S
    // ---------------------------------------------------------------------------------

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        // A unit value is not a message: as the top-level value it is rejected,
        // because SBE has no primitive message. Inside a message body it produces
        // zero octets
        self.require_header_serialized("unit")?;
        Ok(())
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        // Like `unit`, an absent optional value is meaningful only inside a message
        // body, where it produces zero octets.
        self.require_header_serialized("none")?;
        Ok(())
    }

    fn serialize_some<T>(self, value: &T) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + ser::Serialize,
    {
        // Re-entrant: `Some(x)` is just `x`; nothing is added or removed.
        value.serialize(self)
    }

    fn serialize_bool(self, value: bool) -> Result<Self::Ok, Self::Error> {
        // SBE has no boolean primitive: a bool is the predefined `booleanEnum`
        // over `uint8`, where false == 0x00 and true == 0x01.
        self.require_header_serialized("bool")?;
        self.encoder.encode_uint8(value as u8)
    }

    fn serialize_i8(self, value: i8) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("i8")?;
        self.encoder.encode_int8(value)
    }

    fn serialize_i16(self, value: i16) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("i16")?;
        self.encoder.encode_int16(value)
    }

    fn serialize_i32(self, value: i32) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("i32")?;
        self.encoder.encode_int32(value)
    }

    fn serialize_i64(self, value: i64) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("i64")?;
        self.encoder.encode_int64(value)
    }

    // SBE 1.0 defines no 128-bit integer primitive (`int64` is the widest
    // signed type), so reject with the shared invalid-type error. As with
    // every leaf, a bare `i128` at the top level is rejected first.
    fn serialize_i128(self, _value: i128) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("i128")?;
        Err(SbeError::InvalidType("i128"))
    }

    fn serialize_u8(self, value: u8) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("u8")?;
        self.encoder.encode_uint8(value)
    }

    fn serialize_u16(self, value: u16) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("u16")?;
        self.encoder.encode_uint16(value)
    }

    fn serialize_u32(self, value: u32) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("u32")?;
        self.encoder.encode_uint32(value)
    }

    fn serialize_u64(self, value: u64) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("u64")?;
        self.encoder.encode_uint64(value)
    }

    // SBE 1.0 defines no 128-bit integer primitive (`uint64` is the widest
    // unsigned type), so reject with the shared invalid-type error. As with
    // every leaf, a bare `u128` at the top level is rejected first.
    fn serialize_u128(self, _value: u128) -> Result<Self::Ok, Self::Error> {
        self.require_header_serialized("u128")?;
        Err(SbeError::InvalidType("u128"))
    }

    fn serialize_f32(self, value: f32) -> Result<Self::Ok, Self::Error> {
        // SBE `float` is IEEE-754 binary32, matching Rust's `f32` bit-for-bit.
        self.require_header_serialized("f32")?;
        self.encoder.encode_float(value)
    }

    fn serialize_f64(self, value: f64) -> Result<Self::Ok, Self::Error> {
        // SBE `double` is IEEE-754 binary64, matching Rust's `f64` bit-for-bit.
        self.require_header_serialized("f64")?;
        self.encoder.encode_double(value)
    }

    fn serialize_char(self, value: char) -> Result<Self::Ok, Self::Error> {
        // SBE `char` is a single US-ASCII octet (NUL or 0x20..=0x7E); the encoder
        // rejects anything outside that domain.
        self.require_header_serialized("char")?;
        self.encoder.encode_char(value)
    }

    fn serialize_str(self, value: &str) -> Result<Self::Ok, Self::Error> {
        // A schema-less `&str` maps to a `varString`: a `uint16` length prefix
        // in the schema's byte order followed by the UTF-8 octets. SBE recommends
        // UTF-8 and a Rust `str` is always UTF-8, so the encoding is faithful.
        self.require_header_serialized("str")?;
        self.encoder.encode_variable_string(value)
    }

    // `serde` only gives `collect_str` a default body when `alloc`/`std` is on
    // (the default formats into an owned `String`). In the strict `no_std`
    // build it is therefore a required method, so we stub it alongside the
    // other string encoders.
    fn collect_str<T>(self, _value: &T) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + core::fmt::Display,
    {
        todo!("Implement collect_str")
    }

    fn serialize_bytes(self, _value: &[u8]) -> Result<Self::Ok, Self::Error> {
        todo!("Implement serialize_bytes")
    }

    // ---------------------------------------------------------------------------------
    //   S E R D E    M O D E L    C O M P O U N D    T Y P E S
    // ---------------------------------------------------------------------------------

    // Temporarily point all compound serializers to Self or a dummy type 
    // so you can implement them later one by one.
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;


    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        todo!("Implement serialize_seq")
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        todo!("Implement serialize_tuple")
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<Self::Ok, Self::Error> {
        // A unit struct is the natural Rust representation of an SBE message with
        // an empty (zero blockLength) body: entering it writes the message
        // header, resolved from the schema by name.
        self.serialize_header(name)
    }

    fn serialize_newtype_struct<T>(
        self,
        _name: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + ser::Serialize,
    {
        todo!("Implement serialize_newtype_struct")
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        todo!("Implement serialize_tuple_struct")
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        todo!("Implement serialize_struct")
    }


    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        todo!("Implement serialize_unit_variant")
    }

    fn serialize_newtype_variant<T>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + ser::Serialize,
    {
        todo!("Implement serialize_newtype_variant")
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        todo!("Implement serialize_tuple_variant")
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        todo!("Implement serialize_struct_variant")
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        todo!("Implement serialize_map")
    }
}


// Temporary dummy trait implementations for `Self` so compound stubs typecheck
impl<'a, S> ser::SerializeSeq for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_element<T: ?Sized + ser::Serialize>(&mut self, __value: &T) -> Result<(), Self::Error> { 
        todo!() 
    }
    fn end(self) -> Result<Self::Ok, Self::Error> { 
        todo!() 
    }
}


impl<'a, S> ser::SerializeStruct for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_field<T: ?Sized + ser::Serialize>(&mut self, _key: &'static str, __value: &T) -> Result<(), Self::Error> { todo!() }
    fn end(self) -> Result<Self::Ok, Self::Error> { todo!() }
}

impl<'a, S> ser::SerializeStructVariant for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_field<T: ?Sized + ser::Serialize>(&mut self, _key: &'static str, __value: &T) -> Result<(), Self::Error> { todo!() }
    fn end(self) -> Result<Self::Ok, Self::Error> { todo!() }
}


impl<'a, S> ser::SerializeTuple for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_element<T: ?Sized + ser::Serialize>(&mut self, __value: &T) -> Result<(), Self::Error> { 
        todo!() 
    }
    fn end(self) -> Result<Self::Ok, Self::Error> { 
        todo!() 
    }
}

impl<'a, S> ser::SerializeTupleStruct for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_field<T: ?Sized + ser::Serialize>(&mut self, __value: &T) -> Result<(), Self::Error> { todo!() }
    fn end(self) -> Result<Self::Ok, Self::Error> { todo!() }
}

impl<'a, S> ser::SerializeTupleVariant for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
 {
    type Ok = ();
    type Error = SbeError;
    fn serialize_field<T: ?Sized + ser::Serialize>(&mut self, __value: &T) -> Result<(), Self::Error> { todo!() }
    fn end(self) -> Result<Self::Ok, Self::Error> { todo!() }
}


impl<'a, S> ser::SerializeMap for &mut SbeSerializer<'a, S> 
where 
    S: Sink,
{
    type Ok = ();
    type Error = SbeError;
    fn serialize_key<T: ?Sized + ser::Serialize>(&mut self, _key: &T) -> Result<(), Self::Error> { todo!() }
    fn serialize_value<T: ?Sized + ser::Serialize>(&mut self, __value: &T) -> Result<(), Self::Error> { todo!() }
    fn end(self) -> Result<Self::Ok, Self::Error> { todo!() }
}

// ---------------------------------

// use crate::internal::result::SbeResult;

// #[cfg(feature = "std")]
// pub fn to_writer<W, T>(write: &mut W, value: &T) -> SbeResult<()>
// where
//     W: std::io::Write,
//     T: serde::Serialize
// {
//     let mut serializer = SbeSerializer::new(write);
//     value.serialize(&mut serializer)?;
//     // TODO serializer.flush()
//     Ok(())
// }



#[cfg(test)]
mod tests {
    use super::SbeSerializer;
    use crate::internal::error::SbeError;
    use crate::sbe;
    use serde::ser::Serializer as _;

    // -----------------------------------------------------------------
    //  T E S T    H A R N E S S
    // ----------------------------------------------------------------- 

    /// A minimal schema for the scalar tests below, carrying the byte order
    /// each case exercises.
    ///
    /// None of them consult any other schema field, but `SbeSerializer::new`
    /// requires a schema and reads its [`sbe::ByteOrder`](crate::sbe::ByteOrder)
    /// to configure the encoder, so each case builds one from the standard
    /// defaults with the requested order.
    fn dummy_schema(
        byte_order: sbe::ByteOrder,
    ) -> sbe::MessageSchema<'static> {
        sbe::MessageSchema::new(0, 0).with_byte_order(byte_order)
    }

    /// A schema declaring the conventional `messageHeader` composite under
    /// `<types>`, selected by the default `header_type`. `schemaId` is 91 and
    /// `version` is 2, matching the header tests below.
    ///
    /// The schema borrows only `'static` data here; the caller adds the message
    /// templates with [`sbe::MessageSchema::with_messages`].
    ///
    /// [`sbe::MessageSchema::with_messages`]: crate::sbe::MessageSchema::with_messages
    fn header_schema<'a>(byte_order: sbe::ByteOrder) -> sbe::MessageSchema<'a> {
        // The conventional four `uint16` members, in wire order.
        const MEMBERS: &[sbe::CompositeMember<'static>] = &[
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16)),
        ];
        // `CompositeType::new` is not `const`, so build it with a struct literal
        // in a `const` item to keep the catalogue `'static`.
        const TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Composite(sbe::CompositeType {
            name: "messageHeader",
            members: MEMBERS,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        })];
        sbe::MessageSchema::new(91, 2)
            .with_byte_order(byte_order)
            .with_types(TYPES)
    }

    /// Serializes through `$method($($arg),*)` on a fresh `SbeSerializer`
    /// configured with the given byte order, backed by a 16-byte buffer, then
    /// asserts the produced byte prefix.
    ///
    /// `$order` is a `ByteOrder` value; the `_` in `SbeSerializer`
    /// is intentional: it lets inference pick the sink type so this helper works
    /// under `std` (where `new` wraps the `&mut [u8]` in `FromStd`) and under
    /// `no_std` (a plain `&mut [u8]`).
    macro_rules! assert_serializes {
        ($order:expr, $method:ident($($arg:expr),*), $expected:expr $(,)?) => {{
            let mut buf = [0u8; 16];
            assert!(
                $expected.len() <= 16,
                "the expected encoding ({} bytes) exceeds the 16-byte helper buffer",
                $expected.len()
            );
            {
                let schema = dummy_schema($order);
                let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
                // The leaf methods below are only reachable inside a message body,
                // so mark the header as already written. The header bytes
                // themselves are covered by the message-entry tests.
                serializer.header_serialized = true;
                (&mut serializer)
                    .$method($($arg),*)
                    .expect(concat!(
                        "the serialization should succeed (",
                        stringify!($method),
                        ")"
                    ));
            }
            assert_eq!(&buf[..$expected.len()], &$expected[..]);
        }};
    }

    /// Serializes through `$method($($arg),*)` on a fresh `SbeSerializer`
    /// backed by a zeroed 16-byte buffer, asserts it fails with an error
    /// matching `$pattern` (optionally guarded by `if $guard`), and asserts the
    /// rejected value left the sink untouched.
    ///
    /// This captures the invariant shared by every validation-rejection path:
    /// the serializer checks the value *before* encoding, so a rejected value
    /// must not produce a partial encoding.
    macro_rules! assert_serialization_err {
        ($order:expr, $method:ident($($arg:expr),*), $pattern:pat $(if $guard:expr)? $(,)?) => {{
            let mut buf = [0u8; 16];
            let err = {
                let schema = dummy_schema($order);
                let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
                // Value-level rejections (an invalid char, a 128-bit integer, …)
                // happen inside a message body, so mark the header as written to
                // reach the encoder's own validation.
                serializer.header_serialized = true;
                (&mut serializer)
                    .$method($($arg),*)
                    .expect_err(concat!(
                        "the serialization should fail (",
                        stringify!($method),
                        ")"
                    ))
            };
            assert!(
                matches!(err, $pattern $(if $guard)?),
                concat!(
                    "the error from ",
                    stringify!($method),
                    " should match the expected variant (",
                    stringify!($pattern),
                    ")"
                )
            );
            assert_eq!(buf, [0u8; 16], "a rejected value must encode nothing");
        }};
    }

    /// Serializes through `$method($($arg),*)` on a *fresh* serializer that has
    /// **not** entered a message, asserts the leaf guard rejects the bare value
    /// with an error matching `$pattern` (optionally guarded by `if $guard`), and
    /// asserts nothing reached the sink.
    ///
    /// This captures the "no primitive message" contract: a bare scalar/unit/
    /// none offered as the top-level value is rejected before any octet is
    /// written.
    macro_rules! assert_rejected_before_message {
        ($order:expr, $method:ident($($arg:expr),*), $pattern:pat $(if $guard:expr)? $(,)?) => {{
            let mut buf = [0u8; 16];
            let err = {
                let schema = dummy_schema($order);
                let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
                (&mut serializer)
                    .$method($($arg),*)
                    .expect_err("a bare value must be rejected before any message")
            };
            assert!(
                matches!(err, $pattern $(if $guard)?),
                "the error from {} should match the expected variant ({})",
                stringify!($method),
                stringify!($pattern)
            );
            assert_eq!(buf, [0u8; 16], "a rejected bare value must encode nothing");
        }};
    }

    // -----------------------------------------------------------------
    //  T E S T   C A S E S  
    // -----------------------------------------------------------------

    #[test]
    fn should_serialize_unit_as_zero_octets() {
        // SBE has no unit marker: `()` must not produce any octets. Byte order
        // is irrelevant because nothing is encoded.
        let mut buf = [0u8; 4];
        {
            let schema = dummy_schema(sbe::ByteOrder::LittleEndian);
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            serializer.header_serialized = true;
            (&mut serializer)
                .serialize_unit()
                .expect("serialize_unit should succeed");
        }
        assert_eq!(buf, [0u8; 4], "a unit value must not produce any octets");
    }

    #[test]
    fn should_serialize_none_as_zero_octets() {
        // An absent optional value is represented by zero octets.
        let mut buf = [0u8; 4];
        {
            let schema = dummy_schema(sbe::ByteOrder::LittleEndian);
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            serializer.header_serialized = true;
            (&mut serializer)
                .serialize_none()
                .expect("serialize_none should succeed");
        }
        assert_eq!(buf, [0u8; 4], "None must not produce any octets");
    }

    #[test]
    fn should_serialize_some_by_delegating_to_the_inner_value() {
        // `Some(x)` re-enters `serialize` on `x`, so the bytes are exactly `x`'s.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_some(&42u8), [0x2A]); // uint8 42
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_some(&'A'), [0x41]); // char 'A'

        // Byte order is honoured through the re-entrant call.
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_some(&4660u16), [0x12, 0x34]); // uint16 4660

        // Options are transparent: nested `Some`s collapse to the inner value.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_some(&Some(Some(42u8))), [0x2A]);

        // `Some(())` re-enters to `serialize_unit`, so it encodes nothing.
        let mut buf = [0u8; 4];
        {
            let schema = dummy_schema(sbe::ByteOrder::LittleEndian);
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            serializer.header_serialized = true;
            (&mut serializer)
                .serialize_some(&())
                .expect("serialize_some(()) should succeed");
        }
        assert_eq!(buf, [0u8; 4], "Some(()) must not produce any octets");
    }

    #[test]
    fn should_serialize_false_as_zero() {
        // SBE boolean false == 0x00. A single octet has no byte order, so both
        // orders produce the same byte.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_bool(false), [0x00]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_bool(false), [0x00]);
    }

    #[test]
    fn should_serialize_true_as_one() {
        // SBE boolean true == 0x01. A single octet has no byte order, so both
        // orders produce the same byte.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_bool(true), [0x01]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_bool(true), [0x01]);
    }

    #[test]
    fn should_serialize_i8_verbatim() {
        // int8 is a single octet: -1 == 0xFF, identical for both byte orders.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_i8(-1), [0xFF]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_i8(-1), [0xFF]);
    }

    #[test]
    fn should_serialize_u8_verbatim() {
        // uint8 is a single octet: 171 == 0xAB, identical for both byte orders.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_u8(171), [0xAB]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_u8(171), [0xAB]);
    }

    #[test]
    fn should_serialize_i16_in_the_selected_byte_order() {
        // int16: -2 == 0xFFFE.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_i16(-2), [0xFE, 0xFF]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_i16(-2), [0xFF, 0xFE]);
    }

    #[test]
    fn should_serialize_u16_in_the_selected_byte_order() {
        // uint16: 4660 == 0x1234.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_u16(4660), [0x34, 0x12]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_u16(4660), [0x12, 0x34]);
    }

    #[test]
    fn should_serialize_i32_in_the_selected_byte_order() {
        // int32: 305419896 == 0x1234_5678.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_i32(305419896),
            [0x78, 0x56, 0x34, 0x12]
        );
        assert_serializes!(
            sbe::ByteOrder::BigEndian,
            serialize_i32(305419896),
            [0x12, 0x34, 0x56, 0x78]
        );
    }

    #[test]
    fn should_serialize_u32_in_the_selected_byte_order() {
        // uint32: 3735928559 == 0xDEAD_BEEF.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_u32(3735928559),
            [0xEF, 0xBE, 0xAD, 0xDE]
        );
        assert_serializes!(
            sbe::ByteOrder::BigEndian,
            serialize_u32(3735928559),
            [0xDE, 0xAD, 0xBE, 0xEF]
        );
    }

    #[test]
    fn should_serialize_i64_in_the_selected_byte_order() {
        // int64: 0x0102_0304_0506_0708.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_i64(0x0102_0304_0506_0708),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_serializes!(
            sbe::ByteOrder::BigEndian,
            serialize_i64(0x0102_0304_0506_0708),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
    }

    #[test]
    fn should_serialize_u64_in_the_selected_byte_order() {
        // uint64: 0x0123_4567_89AB_CDEF.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_u64(0x0123_4567_89AB_CDEF),
            [0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01]
        );
        assert_serializes!(
            sbe::ByteOrder::BigEndian,
            serialize_u64(0x0123_4567_89AB_CDEF),
            [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF]
        );
    }

    #[test]
    fn should_serialize_f32_in_the_selected_byte_order() {
        // float: 1.0f32 has the IEEE-754 bit pattern 0x3F80_0000.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_f32(1.0), [0x00, 0x00, 0x80, 0x3F]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_f32(1.0), [0x3F, 0x80, 0x00, 0x00]);
    }

    #[test]
    fn should_serialize_f64_in_the_selected_byte_order() {
        // double: 1.0f64 has the IEEE-754 bit pattern 0x3FF0_0000_0000_0000.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_f64(1.0),
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF0, 0x3F]
        );
        assert_serializes!(
            sbe::ByteOrder::BigEndian,
            serialize_f64(1.0),
            [0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_serialize_char_as_a_single_us_ascii_octet() {
        // An SBE `char` is exactly one octet, so it has no byte order: both
        // orders produce the same byte. 'A' == ASCII 65 == 0x41.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_char('A'), [0x41]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_char('A'), [0x41]);

        // A digit, the most common use of `char` as an enum backing type.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_char('1'), [0x31]);

        // The boundaries of the printable US-ASCII range.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_char(' '), [0x20]);
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_char('~'), [0x7E]);

        // The implicit null value is the NUL control character, 0x00.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_char('\0'), [0x00]);
    }

    #[test]
    fn should_reject_chars_outside_the_sbe_char_domain() {
        // Like the encoder, the serializer must reject anything outside NUL or
        // printable US-ASCII before encoding a single byte.
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_char('\u{0001}'),
            SbeError::CharOutOfRange(c) if c == 0x0001 // SOH, an ASCII control character
        );
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_char('\u{001F}'),
            SbeError::CharOutOfRange(c) if c == 0x001F // last control before space (0x20)
        );
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_char('\u{007F}'),
            SbeError::CharOutOfRange(c) if c == 0x007F // DEL
        );
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_char('\u{00E9}'),
            SbeError::CharOutOfRange(c) if c == 0x00E9 // 'é', a non-ASCII code point
        );
    }

    #[test]
    fn should_reject_serialize_i128_without_encoding() {
        // SBE has no 128-bit primitive, so i128 is rejected before any encoding.
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_i128(i128::MAX),
            SbeError::InvalidType(t) if t == "i128"
        );
    }

    #[test]
    fn should_reject_serialize_u128_without_encoding() {
        // SBE has no 128-bit primitive, so u128 is rejected before any encoding.
        assert_serialization_err!(
            sbe::ByteOrder::LittleEndian,
            serialize_u128(u128::MAX),
            SbeError::InvalidType(t) if t == "u128"
        );
    }

    #[test]
    fn should_serialize_str_as_a_variable_length_string() {
        // "hi" -> uint16 length 2, then 'h' 'i'. The prefix follows the
        // configured byte order.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_str("hi"), [0x02, 0x00, b'h', b'i']);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_str("hi"), [0x00, 0x02, b'h', b'i']);
    }

    #[test]
    fn should_serialize_empty_str_as_a_zero_length_prefixed_string() {
        // The empty string is length 0, not the 0xFFFF null length.
        assert_serializes!(sbe::ByteOrder::LittleEndian, serialize_str(""), [0x00, 0x00]);
        assert_serializes!(sbe::ByteOrder::BigEndian, serialize_str(""), [0x00, 0x00]);
    }

    #[test]
    fn should_serialize_str_as_utf8_octets_not_characters() {
        // 'é' (U+00E9) is two UTF-8 octets, so the length prefix is 2.
        assert_serializes!(
            sbe::ByteOrder::LittleEndian,
            serialize_str("\u{00E9}"),
            [0x02, 0x00, 0xC3, 0xA9]
        );
    }

    #[test]
    fn should_write_the_message_header_when_entering_a_unit_struct() {
        // A "Ping" template: templateId 1, zero blockLength.
        let messages = [sbe::Message::new("Ping", 1)];
        let schema = header_schema(sbe::ByteOrder::LittleEndian).with_messages(&messages);

        let mut buf = [0u8; 16];
        {
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            (&mut serializer)
                .serialize_unit_struct("Ping")
                .expect("entering an SBE message should write its header");
        }
        assert_eq!(
            &buf[..8],
            &[0x00, 0x00, 0x01, 0x00, 0x5B, 0x00, 0x02, 0x00],
            "the header is blockLength, templateId, schemaId, version"
        );
        assert_eq!(&buf[8..], &[0u8; 8], "a zero-blockLength body adds no octets");
    }

    #[test]
    fn should_write_the_message_header_only_once() {
        let messages = [sbe::Message::new("Ping", 1)];
        let schema = header_schema(sbe::ByteOrder::LittleEndian).with_messages(&messages);

        let mut buf = [0u8; 16];
        {
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            (&mut serializer).serialize_unit_struct("Ping").unwrap();
            // Re-entering the same message must not write a second header.
            (&mut serializer).serialize_unit_struct("Ping").unwrap();
        }
        assert_eq!(&buf[..8], &[0x00, 0x00, 0x01, 0x00, 0x5B, 0x00, 0x02, 0x00]);
        assert_eq!(&buf[8..], &[0u8; 8], "the header must be written exactly once");
    }

    #[test]
    fn should_reject_a_unit_struct_that_is_not_in_the_schema() {
        let mut buf = [0u8; 16];
        let err = {
            let schema = dummy_schema(sbe::ByteOrder::LittleEndian);
            let mut serializer = SbeSerializer::new(&schema, &mut buf[..]);
            (&mut serializer)
                .serialize_unit_struct("Nope")
                .expect_err("an undeclared message name must be rejected")
        };
        assert!(
            matches!(err, SbeError::UndefinedMessage(name) if name == "Nope"),
            "the error should name the undeclared message"
        );
        assert_eq!(buf, [0u8; 16], "an undeclared message must encode nothing");
    }

    #[test]
    fn should_reject_a_bare_scalar_before_writing_anything() {
        // No message has been entered, so every leaf method must reject the bare
        // value with InvalidMessageType naming the Rust type.
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_unit(),
            SbeError::InvalidMessageType(t) if t == "unit"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_none(),
            SbeError::InvalidMessageType(t) if t == "none"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_bool(true),
            SbeError::InvalidMessageType(t) if t == "bool"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_i32(1),
            SbeError::InvalidMessageType(t) if t == "i32"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_u64(1),
            SbeError::InvalidMessageType(t) if t == "u64"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_char('A'),
            SbeError::InvalidMessageType(t) if t == "char"
        );
        assert_rejected_before_message!(
            sbe::ByteOrder::LittleEndian,
            serialize_str("hi"),
            SbeError::InvalidMessageType(t) if t == "str"
        );
    }
}

