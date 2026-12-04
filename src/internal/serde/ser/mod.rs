#![allow(dead_code)]
// The serializer is being filled in one Serde model type at a time: most
// `Serializer` methods are still `todo!()`. Silence `dead_code` until the
// remaining Serde model types are implemented.

use crate::internal::error::SbeError;
use crate::internal::io::encoder::SbeEncoder;
use crate::sbe::MessageSchema;
use embedded_io::Write as Sink;
use serde::ser;


/// The SBE serializer
///
/// It borrows the [`MessageSchema`] it serializes with: an SBE message carries no
/// structural information on the wire, so the schema the sender used is what gives
/// meaning to the header and body octets. Keeping a reference to it lets the
/// serializer resolve the header layout and the message templates while it
/// serializes.
///
/// The byte order is not a type parameter: it is read at construction from
/// [`MessageSchema::byte_order`] and handed to the [`SbeEncoder`], so a single
/// `SbeSerializer` type can emit either convention.
pub struct SbeSerializer<'a, S> 
where 
    S: Sink   
{
    // The schema driving the serialization, borrowed for the serializer's lifetime
    schema: &'a MessageSchema<'a>,
    encoder: SbeEncoder<S>
}


#[cfg(feature = "std")]
impl<'a, W> SbeSerializer<'a, embedded_io_adapters::std::FromStd<W>> 
where 
    W: std::io::Write
{
    pub fn new(schema: &'a MessageSchema<'a>, writer: W) -> Self 
    {
        Self {
            schema,
            encoder: SbeEncoder::new(writer, schema.byte_order)
        }
    }
}


#[cfg(not(feature = "std"))]
impl<'a, S> SbeSerializer<'a, S> 
where 
    S: Sink
{
    pub fn new(schema: &'a MessageSchema<'a>, sink: S) -> Self 
    {
        Self { 
            schema,
            encoder: SbeEncoder::new(sink, schema.byte_order) 
        }
    }
}



// Implementing `Serializer` for the exclusive reference (rather than for the
// value) mirrors Serde's recommended pattern: every `serialize_*` method takes
// `self` by value, so a by-value `Serializer` would be consumed on each call.
// With `Self = &mut SbeSerializer`, `self` is a cheap `Copy` borrow that can be
// reused and reborrowed, which is what lets the idiomatic entry point
// `value.serialize(&mut serializer)` drive a whole encoding and still leave the
// serializer usable afterwards (e.g. to flush it).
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
        // SBE carries no wire marker for a unit value: `()` is "nothing" and
        // produces zero octets. (Absence is a schema-level concern, never a
        // marker on the wire.)
        Ok(())
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        // Like `unit`, an absent optional value produces zero octets. An explicit
        // marker would make `None` indistinguishable from `Some('\0')` or
        // `Some(false)`, so we emit nothing.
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
        // over `uint8`, where false == 0x00 and true == 0x01. A single octet
        // has no byte order, so the byte order is never consulted.
        self.encoder.encode_uint8(value as u8)
    }

    fn serialize_i8(self, value: i8) -> Result<Self::Ok, Self::Error> {
        // A single octet has no byte order, so the byte order is never consulted.
        self.encoder.encode_int8(value)
    }

    fn serialize_i16(self, value: i16) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_int16(value)
    }

    fn serialize_i32(self, value: i32) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_int32(value)
    }

    fn serialize_i64(self, value: i64) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_int64(value)
    }

    // SBE 1.0 defines no 128-bit integer primitive (`int64` is the widest
    // signed type), so reject with the shared unsupported-type error. Nothing
    // is encoded to the sink.
    fn serialize_i128(self, _value: i128) -> Result<Self::Ok, Self::Error> {
        Err(SbeError::UnsupportedType("i128"))
    }

    fn serialize_u8(self, value: u8) -> Result<Self::Ok, Self::Error> {
        // A single octet has no byte order, so the byte order is never consulted.
        self.encoder.encode_uint8(value)
    }

    fn serialize_u16(self, value: u16) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_uint16(value)
    }

    fn serialize_u32(self, value: u32) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_uint32(value)
    }

    fn serialize_u64(self, value: u64) -> Result<Self::Ok, Self::Error> {
        self.encoder.encode_uint64(value)
    }

    // SBE 1.0 defines no 128-bit integer primitive (`uint64` is the widest
    // unsigned type), so reject with the shared unsupported-type error.
    fn serialize_u128(self, _value: u128) -> Result<Self::Ok, Self::Error> {
        Err(SbeError::UnsupportedType("u128"))
    }

    fn serialize_f32(self, value: f32) -> Result<Self::Ok, Self::Error> {
        // SBE `float` is IEEE-754 binary32, matching Rust's `f32` bit-for-bit.
        self.encoder.encode_float(value)
    }

    fn serialize_f64(self, value: f64) -> Result<Self::Ok, Self::Error> {
        // SBE `double` is IEEE-754 binary64, matching Rust's `f64` bit-for-bit.
        self.encoder.encode_double(value)
    }

    fn serialize_char(self, value: char) -> Result<Self::Ok, Self::Error> {
        // SBE `char` is a single US-ASCII octet (NUL or 0x20..=0x7E); the encoder
        // rejects anything outside that domain. A single octet has no byte order.
        self.encoder.encode_char(value)
    }

    fn serialize_str(self, value: &str) -> Result<Self::Ok, Self::Error> {
        // A schema-less `&str` maps to a `varString`: a `uint16` length prefix
        // in the schema's byte order followed by the UTF-8 octets. SBE recommends
        // UTF-8 and a Rust `str` is always UTF-8, so the encoding is faithful.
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


    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        todo!("Implement serialize_unit_struct")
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
    use crate::sbe::ByteOrder::{BigEndian, LittleEndian};
    use serde::ser::Serializer as _;

    // -----------------------------------------------------------------
    //  T E S T    H A R N E S S
    // ----------------------------------------------------------------- 

    /// A minimal schema for the scalar tests below, carrying the byte order
    /// each case exercises.
    ///
    /// None of them consult any other schema field, but `SbeSerializer::new`
    /// requires a schema and reads its [`ByteOrder`](crate::sbe::ByteOrder)
    /// to configure the encoder, so each case builds one from the standard
    /// defaults with the requested order.
    fn dummy_schema(
        byte_order: crate::sbe::ByteOrder,
    ) -> crate::sbe::MessageSchema<'static> {
        crate::sbe::MessageSchema::new(0, 0).with_byte_order(byte_order)
    }

    /// Serializes through `$method($($arg),*)` on a fresh `SbeSerializer`
    /// configured with the given byte order, backed by a 16-byte buffer, then
    /// asserts the produced byte prefix.
    ///
    /// `$order` is a `ByteOrder` value; the `_` in `SbeSerializer::<_>`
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
                let mut serializer = SbeSerializer::<_>::new(&schema, &mut buf[..]);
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
                let mut serializer = SbeSerializer::<_>::new(&schema, &mut buf[..]);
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

    // -----------------------------------------------------------------
    //  T E S T   C A S E S  
    // -----------------------------------------------------------------

    #[test]
    fn should_serialize_unit_as_zero_octets() {
        // SBE has no unit marker: `()` must not produce any octets. Byte order
        // is irrelevant because nothing is encoded.
        let mut buf = [0u8; 4];
        {
            let schema = dummy_schema(LittleEndian);
            let mut serializer = SbeSerializer::<_>::new(&schema, &mut buf[..]);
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
            let schema = dummy_schema(LittleEndian);
            let mut serializer = SbeSerializer::<_>::new(&schema, &mut buf[..]);
            (&mut serializer)
                .serialize_none()
                .expect("serialize_none should succeed");
        }
        assert_eq!(buf, [0u8; 4], "None must not produce any octets");
    }

    #[test]
    fn should_serialize_some_by_delegating_to_the_inner_value() {
        // `Some(x)` re-enters `serialize` on `x`, so the bytes are exactly `x`'s.
        assert_serializes!(LittleEndian, serialize_some(&42u8), [0x2A]); // uint8 42
        assert_serializes!(LittleEndian, serialize_some(&'A'), [0x41]); // char 'A'

        // Byte order is honoured through the re-entrant call.
        assert_serializes!(BigEndian, serialize_some(&4660u16), [0x12, 0x34]); // uint16 4660

        // Options are transparent: nested `Some`s collapse to the inner value.
        assert_serializes!(LittleEndian, serialize_some(&Some(Some(42u8))), [0x2A]);

        // `Some(())` re-enters to `serialize_unit`, so it encodes nothing.
        let mut buf = [0u8; 4];
        {
            let schema = dummy_schema(LittleEndian);
            let mut serializer = SbeSerializer::<_>::new(&schema, &mut buf[..]);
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
        assert_serializes!(LittleEndian, serialize_bool(false), [0x00]);
        assert_serializes!(BigEndian, serialize_bool(false), [0x00]);
    }

    #[test]
    fn should_serialize_true_as_one() {
        // SBE boolean true == 0x01. A single octet has no byte order, so both
        // orders produce the same byte.
        assert_serializes!(LittleEndian, serialize_bool(true), [0x01]);
        assert_serializes!(BigEndian, serialize_bool(true), [0x01]);
    }

    #[test]
    fn should_serialize_i8_verbatim() {
        // int8 is a single octet: -1 == 0xFF, identical for both byte orders.
        assert_serializes!(LittleEndian, serialize_i8(-1), [0xFF]);
        assert_serializes!(BigEndian, serialize_i8(-1), [0xFF]);
    }

    #[test]
    fn should_serialize_u8_verbatim() {
        // uint8 is a single octet: 171 == 0xAB, identical for both byte orders.
        assert_serializes!(LittleEndian, serialize_u8(171), [0xAB]);
        assert_serializes!(BigEndian, serialize_u8(171), [0xAB]);
    }

    #[test]
    fn should_serialize_i16_in_the_selected_byte_order() {
        // int16: -2 == 0xFFFE.
        assert_serializes!(LittleEndian, serialize_i16(-2), [0xFE, 0xFF]);
        assert_serializes!(BigEndian, serialize_i16(-2), [0xFF, 0xFE]);
    }

    #[test]
    fn should_serialize_u16_in_the_selected_byte_order() {
        // uint16: 4660 == 0x1234.
        assert_serializes!(LittleEndian, serialize_u16(4660), [0x34, 0x12]);
        assert_serializes!(BigEndian, serialize_u16(4660), [0x12, 0x34]);
    }

    #[test]
    fn should_serialize_i32_in_the_selected_byte_order() {
        // int32: 305419896 == 0x1234_5678.
        assert_serializes!(
            LittleEndian,
            serialize_i32(305419896),
            [0x78, 0x56, 0x34, 0x12]
        );
        assert_serializes!(
            BigEndian,
            serialize_i32(305419896),
            [0x12, 0x34, 0x56, 0x78]
        );
    }

    #[test]
    fn should_serialize_u32_in_the_selected_byte_order() {
        // uint32: 3735928559 == 0xDEAD_BEEF.
        assert_serializes!(
            LittleEndian,
            serialize_u32(3735928559),
            [0xEF, 0xBE, 0xAD, 0xDE]
        );
        assert_serializes!(
            BigEndian,
            serialize_u32(3735928559),
            [0xDE, 0xAD, 0xBE, 0xEF]
        );
    }

    #[test]
    fn should_serialize_i64_in_the_selected_byte_order() {
        // int64: 0x0102_0304_0506_0708.
        assert_serializes!(
            LittleEndian,
            serialize_i64(0x0102_0304_0506_0708),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_serializes!(
            BigEndian,
            serialize_i64(0x0102_0304_0506_0708),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
    }

    #[test]
    fn should_serialize_u64_in_the_selected_byte_order() {
        // uint64: 0x0123_4567_89AB_CDEF.
        assert_serializes!(
            LittleEndian,
            serialize_u64(0x0123_4567_89AB_CDEF),
            [0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01]
        );
        assert_serializes!(
            BigEndian,
            serialize_u64(0x0123_4567_89AB_CDEF),
            [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF]
        );
    }

    #[test]
    fn should_serialize_f32_in_the_selected_byte_order() {
        // float: 1.0f32 has the IEEE-754 bit pattern 0x3F80_0000.
        assert_serializes!(LittleEndian, serialize_f32(1.0), [0x00, 0x00, 0x80, 0x3F]);
        assert_serializes!(BigEndian, serialize_f32(1.0), [0x3F, 0x80, 0x00, 0x00]);
    }

    #[test]
    fn should_serialize_f64_in_the_selected_byte_order() {
        // double: 1.0f64 has the IEEE-754 bit pattern 0x3FF0_0000_0000_0000.
        assert_serializes!(
            LittleEndian,
            serialize_f64(1.0),
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF0, 0x3F]
        );
        assert_serializes!(
            BigEndian,
            serialize_f64(1.0),
            [0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_serialize_char_as_a_single_us_ascii_octet() {
        // An SBE `char` is exactly one octet, so it has no byte order: both
        // orders produce the same byte. 'A' == ASCII 65 == 0x41.
        assert_serializes!(LittleEndian, serialize_char('A'), [0x41]);
        assert_serializes!(BigEndian, serialize_char('A'), [0x41]);

        // A digit, the most common use of `char` as an enum backing type.
        assert_serializes!(LittleEndian, serialize_char('1'), [0x31]);

        // The boundaries of the printable US-ASCII range.
        assert_serializes!(LittleEndian, serialize_char(' '), [0x20]);
        assert_serializes!(LittleEndian, serialize_char('~'), [0x7E]);

        // The implicit null value is the NUL control character, 0x00.
        assert_serializes!(LittleEndian, serialize_char('\0'), [0x00]);
    }

    #[test]
    fn should_reject_chars_outside_the_sbe_char_domain() {
        // Like the encoder, the serializer must reject anything outside NUL or
        // printable US-ASCII before encoding a single byte.
        assert_serialization_err!(
            LittleEndian,
            serialize_char('\u{0001}'),
            SbeError::CharOutOfRange(c) if c == 0x0001 // SOH, an ASCII control character
        );
        assert_serialization_err!(
            LittleEndian,
            serialize_char('\u{001F}'),
            SbeError::CharOutOfRange(c) if c == 0x001F // last control before space (0x20)
        );
        assert_serialization_err!(
            LittleEndian,
            serialize_char('\u{007F}'),
            SbeError::CharOutOfRange(c) if c == 0x007F // DEL
        );
        assert_serialization_err!(
            LittleEndian,
            serialize_char('\u{00E9}'),
            SbeError::CharOutOfRange(c) if c == 0x00E9 // 'é', a non-ASCII code point
        );
    }

    #[test]
    fn should_reject_serialize_i128_without_encoding() {
        // SBE has no 128-bit primitive, so i128 is rejected before any encoding.
        assert_serialization_err!(
            LittleEndian,
            serialize_i128(i128::MAX),
            SbeError::UnsupportedType(t) if t == "i128"
        );
    }

    #[test]
    fn should_reject_serialize_u128_without_encoding() {
        // SBE has no 128-bit primitive, so u128 is rejected before any encoding.
        assert_serialization_err!(
            LittleEndian,
            serialize_u128(u128::MAX),
            SbeError::UnsupportedType(t) if t == "u128"
        );
    }

    #[test]
    fn should_serialize_str_as_a_variable_length_string() {
        // "hi" -> uint16 length 2, then 'h' 'i'. The prefix follows the
        // configured byte order.
        assert_serializes!(LittleEndian, serialize_str("hi"), [0x02, 0x00, b'h', b'i']);
        assert_serializes!(BigEndian, serialize_str("hi"), [0x00, 0x02, b'h', b'i']);
    }

    #[test]
    fn should_serialize_empty_str_as_a_zero_length_prefixed_string() {
        // The empty string is length 0, not the 0xFFFF null length.
        assert_serializes!(LittleEndian, serialize_str(""), [0x00, 0x00]);
        assert_serializes!(BigEndian, serialize_str(""), [0x00, 0x00]);
    }

    #[test]
    fn should_serialize_str_as_utf8_octets_not_characters() {
        // 'é' (U+00E9) is two UTF-8 octets, so the length prefix is 2.
        assert_serializes!(
            LittleEndian,
            serialize_str("\u{00E9}"),
            [0x02, 0x00, 0xC3, 0xA9]
        );
    }
}

