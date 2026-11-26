// The writer is the byte sink used by `SbeSerializer`; a few helpers are still
// unused by the Serde model, so silence `dead_code` until it is complete.
#![allow(dead_code)]

use crate::internal::error::SbeError;
use crate::internal::io::endianness::ByteOrderOps;
use crate::internal::result::SbeResult;
use core::marker::PhantomData;
use embedded_io::Write as Sink;


/// SBE-aware writer wrapping any [`embedded_io::Write`] sink.
///
/// The byte order is selected through the `B` type parameter (one of the
/// uninhabited `LittleEndian` / `BigEndian` marker types). Because `B` is
/// resolved at compile time, every conversion below becomes a direct
/// `to_le_bytes()` / `to_be_bytes()` call: there is no runtime branch and no
/// byte-order value on the wire.
pub struct SbeWriter<B, S>
where
    B: ByteOrderOps,
    S: Sink,
{
    // The embedded sink this writer writes to
    sink: S,

    // `PhantomData<B>` is a zero-sized, compile-time-only marker that "uses"
    // the byte-order type `B` even though no value of `B` is ever stored in
    // the struct (remember `B` is an uninhabited enum and cannot be
    // constructed). It ties `B` to `SbeWriter` so that:
    //
    //   * `SbeWriter<LittleEndian, S>` selects the little-endian conversions
    //   * `SbeWriter<BigEndian, S>`    selects the big-endian conversions
    //
    // and lets calls such as `B::to_uint16(..)` resolve to the right
    // implementation at compile time. It takes no memory at runtime and needs
    // no initialization.
    _byte_order: PhantomData<B>,
}


// ---------------------------------------------------------------------------------
//  F A C T O R I E S
// ---------------------------------------------------------------------------------


#[cfg(feature = "std")]
impl<B, W> SbeWriter<B, embedded_io_adapters::std::FromStd<W>>
where
    B: ByteOrderOps,
    W: std::io::Write,
{
    /// Construct a new SBE writer over the given `std::io::Write` writer,
    /// by internally adapting it through the `embedded-io-adapters` `FromStd` wrapper.
    pub fn new(writer: W) -> Self {
        Self {
            sink: embedded_io_adapters::std::FromStd::new(writer),
            _byte_order: PhantomData,
        }
    }
}


#[cfg(not(feature = "std"))]
impl<B, S> SbeWriter<B, S>
where
    B: ByteOrderOps,
    S: Sink,
{
    /// Construct a new SBE writer over the given [`embedded_io::Write`] sink.
    pub fn new(sink: S) -> Self {
        Self {
            sink,
            _byte_order: PhantomData,
        }
    }
}


impl<B, S> SbeWriter<B, S>
where
    B: ByteOrderOps,
    S: Sink,
{
    // ---------------------------------------------------------------------------------
    //  B A S I C   B U I L D I N G   B L O C K S
    // ---------------------------------------------------------------------------------

    // Writes the whole buffer collapsing the sink associated `S:Error`
    fn write_all(&mut self, buf: &[u8]) -> SbeResult<()> {
        use embedded_io::Error;
        self.sink
            .write_all(buf)
            .map_err(|e| e.kind().into())
    }


    // ---------------------------------------------------------------------------------
    //  W R I T I N G    S C A L A R    V A L U E s 
    // ---------------------------------------------------------------------------------

    /// Write the given Rust `i8` value as an SBE `int8` (one octet).
    pub fn write_int8(&mut self, value: i8) -> SbeResult<()> {
        // A single octet has no byte order.
        self.write_all(&[value as u8])
    }

    /// Write the given Rust `u8` value as an SBE `uint8` (one octet).
    pub fn write_uint8(&mut self, value: u8) -> SbeResult<()> {
        // A single octet has no byte order.
        self.write_all(&[value])
    }

    /// Write the given Rust `char` value as an SBE `char` (one octet).
    ///
    /// Per the specification, the valid values of a `char` are the printable
    /// characters of US-ASCII (`0x20..=0x7E`) plus the NUL control character
    /// (`0x00`), which is the implicit null value. This method enforces that
    /// domain: any other code point — other ASCII control characters, DEL
    /// (`0x7F`) or any non-ASCII character — is rejected with
    /// `SbeError::CharOutOfRange`.
    ///
    /// Like `int8`/`uint8`, a single octet has no byte order, so `B` is not
    /// consulted.
    pub fn write_char(&mut self, value: char) -> SbeResult<()> {
        let code = u32::from(value);
        // Accept the NUL null value and the printable US-ASCII range only.
        if code != 0x00 && !(0x20..=0x7E).contains(&code) {
            return Err(SbeError::CharOutOfRange(code));
        }
        // The accepted codes fit in a single octet, so this cast cannot truncate.
        self.write_all(&[code as u8])
    }

    /// Write the given Rust `i16` value as an SBE `int16` (two octets).
    pub fn write_int16(&mut self, value: i16) -> SbeResult<()> {
        self.write_all(&B::to_int16(value))
    }

    /// Write the given Rust `u16` value as an SBE `uint16` (two octets).
    pub fn write_uint16(&mut self, value: u16) -> SbeResult<()> {
        // `B::to_uint16` is monomorphized to `to_le_bytes()` or `to_be_bytes()`
        // depending on the `B` chosen at compile time.
        self.write_all(&B::to_uint16(value))
    }

    /// Write the given Rust `i32` value as an SBE `int32` (four octets).
    pub fn write_int32(&mut self, value: i32) -> SbeResult<()> {
        self.write_all(&B::to_int32(value))
    }

    /// Write the given Rust `u32` value as an SBE `uint32` (four octets).
    pub fn write_uint32(&mut self, value: u32) -> SbeResult<()> {
        self.write_all(&B::to_uint32(value))
    }

    /// Write the given Rust `i64` value as an SBE `int64` (eight octets).
    pub fn write_int64(&mut self, value: i64) -> SbeResult<()> {
        self.write_all(&B::to_int64(value))
    }

    /// Write the given Rust `u64` value as an SBE `uint64` (eight octets).
    pub fn write_uint64(&mut self, value: u64) -> SbeResult<()> {
        self.write_all(&B::to_uint64(value))
    }

    /// Write the given Rust `f32` value as an SBE `float` (four octets).
    pub fn write_float(&mut self, value: f32) -> SbeResult<()> {
        self.write_all(&B::to_float32(value))
    }

    /// Write the given Rust `f64` value as an SBE `double` (eight octets).
    pub fn write_double(&mut self, value: f64) -> SbeResult<()> {
        self.write_all(&B::to_double(value))
    }

    // ---------------------------------------------------------------------------------
    //  W R I T I N G    V A R I A B L E - L E N G T H    D A T A
    // ---------------------------------------------------------------------------------

    // 0xFFFF is the null length, so 65534 octets is the most we can encode.
    const VARIABLE_DATA_MAX_LEN: usize = (u16::MAX as usize) - 1;

    /// Write the given bytes as SBE variable-length data (`varData`).
    ///
    /// On the wire the payload is preceded by a `uint16` length, written in the
    /// selected byte order, that counts **octets**. The value `0xFFFF` is
    /// reserved as the null length, so the largest encodable payload is 65534
    /// octets; anything longer is rejected with `SbeError::VarDataTooLong`
    /// before a single octet is written.
    pub fn write_variable_data(&mut self, value: &[u8]) -> SbeResult<()> {        
        if value.len() > Self::VARIABLE_DATA_MAX_LEN {
            return Err(SbeError::VarDataTooLong(value.len()));
        }
        // The guard above proves the cast below cannot truncate.
        self.write_uint16(value.len() as u16)?;
        self.write_all(value)
    }

    /// Write the given string as SBE variable-length string data (`varString`).
    ///
    /// SBE recommends UTF-8, and a Rust `str` is always UTF-8, so the payload is
    /// `value.as_bytes()`. The length prefix counts octets, not characters, so a
    /// multi-octet character contributes two or more to the length.
    pub fn write_variable_string(&mut self, value: &str) -> SbeResult<()> {
        self.write_variable_data(value.as_bytes())
    }


    // ---------------------------------------------------------------------------------
    //  W R I T I N G    F I X E D  - L E N G T H    D A T A
    // ---------------------------------------------------------------------------------

    /// Write `bytes` into a fixed-length field of exactly `N` octets.
    ///
    /// The field has no length prefix: its size comes from the schema, so a
    /// short value is **right-padded with zero octets** and a long one is
    /// rejected by the caller before reaching here. The padding buffer lives on
    /// the stack, so nothing is allocated.
    fn write_padded<const N: usize>(&mut self, bytes: &[u8]) -> SbeResult<()> {
        // Precondition: `bytes.len() <= N`; the public wrappers enforce it.
        let mut buf = [0u8; N];
        buf[..bytes.len()].copy_from_slice(bytes);
        self.write_all(&buf)
    }

    /// Write the given string as SBE fixed-length string data (a `String` with
    /// a `length="N"` schema attribute).
    ///
    /// The field occupies exactly `N` octets with no length prefix: a shorter
    /// value is right-padded with NUL (`0x00`), which also marks the end of the
    /// text, since no ASCII character is NUL. A value longer than `N` is
    /// rejected with `SbeError::FixedFieldTooLong` before a single octet is
    /// written.
    pub fn write_fixed_string<const N: usize>(&mut self, value: &str) -> SbeResult<()> {
        let bytes = value.as_bytes();
        if bytes.len() > N {
            return Err(SbeError::FixedFieldTooLong { len: bytes.len(), max: N });
        }
        self.write_padded::<N>(bytes)
    }

    /// Write the given bytes as SBE fixed-length data (an octet array, i.e. a
    /// `uint8` field with a `length="N"` schema attribute).
    ///
    /// Structurally identical to `write_fixed_string` -- exactly `N` octets
    /// with no length prefix -- but the payload is raw octets rather than text,
    /// so the spec neither constrains it to a character set nor gives the
    /// padding a terminator meaning. A shorter value is zero-filled and a
    /// longer one is rejected with `SbeError::FixedFieldTooLong`, matching the
    /// string writer.
    pub fn write_fixed_data<const N: usize>(&mut self, value: &[u8]) -> SbeResult<()> {
        if value.len() > N {
            return Err(SbeError::FixedFieldTooLong { len: value.len(), max: N });
        }
        self.write_padded::<N>(value)
    }
}




// ======================================================================
//   U  N  I  T     T  E   S  T
// ======================================================================

// These tests deliberately do *not* re-check the byte layout of every scalar:
// that is the `ByteOrderOps` contract, covered exhaustively (and for the decode
// direction too) by `endianness::tests`. What is unique to the writer is the
// plumbing around the conversion, so the tests below assert:
//
//   * the writer delegates to the `B` chosen at compile time (including the
//     default), rather than hard-coding a byte order;
//   * single-octet types bypass `B` and are written verbatim;
//   * several fields written in sequence land at consecutive offsets;
//   * a failing sink is surfaced as `SbeError::IO`.
//
// Inputs are written as human-readable decimals and the expected bytes in the
// sink in hexadecimal: the reader sees `4660` going in and `[0x34, 0x12]`
// coming out.
//
// Most cases go through the `assert_writes!` helper below, which runs the
// body against an `SbeWriter<_, &mut [u8]>` built directly over a fixed
// buffer. `should_map_sink_error_to_sbe_io_error` keeps using `SbeWriter::new`,
// so under `std` it still exercises the `FromStd` adapter while the macro cases
// deliberately use the raw sink. Run the suite with `--no-default-features`
// (and again with `--features alloc`) to cover every feature-gated path.
#[cfg(test)]
mod tests {
    use super::SbeWriter;
    use crate::internal::error::SbeError;
    use crate::api::{BigEndian, LittleEndian};
    use crate::internal::result::SbeResult;
    use core::marker::PhantomData;

    // -----------------------------------------------------------------
    //  T E S T    H A R N E S S
    // ----------------------------------------------------------------- 

    /// Runs `$body` against an `SbeWriter<$order, &mut [u8]>` backed by a fixed
    /// 64-byte buffer and asserts the exact sequence of bytes that was produced.
    /// Being a macro, the body is expanded in place, so a failing assertion
    /// points at the call site. Arguments are the byte order, the closure that
    /// produces the actual bytes, then the expected bytes.
    macro_rules! assert_writes {
        ($order:ty, |$writer:ident| $body:expr, $expected:expr $(,)?) => {{
            let mut buf = [0u8; 64];
            assert!(
                $expected.len() <= 64,
                "the expected encoding ({} bytes) exceeds the 64-byte helper buffer",
                $expected.len()
            );
            // Struct-literal construction keeps `sink` a plain `&mut [u8]` in
            // both `std` and `no_std` builds, so `sink.len()` below yields the
            // number of bytes still unwritten. (Going through `SbeWriter::new`
            // would wrap the sink in `FromStd` under `std`, which has no
            // `len()`.)
            let mut writer = SbeWriter::<$order, &mut [u8]> {
                sink: &mut buf[..],
                _byte_order: PhantomData,
            };
            let run = |$writer: &mut SbeWriter<$order, &mut [u8]>| -> SbeResult<()> { $body };
            run(&mut writer).expect(concat!(
                "the write operation should succeed (",
                stringify!($body),
                ")"
            ));
            let written = 64 - writer.sink.len();
            assert_eq!(&buf[..written], &$expected[..]);
        }};
    }


    // -----------------------------------------------------------------
    //  T E S T   C A S E S   -   P R I M I T I V E   T Y P E S
    // -----------------------------------------------------------------

    #[test]
    fn should_write_uint16_in_the_selected_byte_order() {
        // 4660 == 0x1234
        assert_writes!(
            LittleEndian, 
            |w| w.write_uint16(4660), 
            [0x34, 0x12]);
        assert_writes!(
            BigEndian, 
            |w| w.write_uint16(4660), 
            [0x12, 0x34]);
    }

    #[test]
    fn should_write_int16_in_the_selected_byte_order() {
        // 4660 == 0x1234
        assert_writes!(
            LittleEndian, 
            |w| w.write_int16(4660), 
            [0x34, 0x12]);
        assert_writes!(
            BigEndian, 
            |w| w.write_int16(4660), 
            [0x12, 0x34]);
    }

    #[test]
    fn should_write_int32_in_the_selected_byte_order() {
        // 305419896 == 0x1234_5678
        assert_writes!(
            LittleEndian, 
            |w| w.write_int32(305419896), 
            [0x78, 0x56, 0x34, 0x12]);
        assert_writes!(
            BigEndian, 
            |w| w.write_int32(305419896), 
            [0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn should_write_uint32_in_the_selected_byte_order() {
        // 305419896 == 0x1234_5678
        assert_writes!(
            LittleEndian, 
            |w| w.write_uint32(305419896), 
            [0x78, 0x56, 0x34, 0x12]);
        assert_writes!(
            BigEndian, 
            |w| w.write_uint32(305419896), 
            [0x12, 0x34, 0x56, 0x78]);
    }

    #[test]
    fn should_write_int64_in_the_selected_byte_order() {
        // 72623859790382856 == 0x0102_0304_0506_0708
        assert_writes!(
            LittleEndian,
            |w| w.write_int64(72623859790382856),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_writes!(
            BigEndian,
            |w| w.write_int64(72623859790382856),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
    }

    #[test]
    fn should_write_uint64_in_the_selected_byte_order() {
        // 72623859790382856 == 0x0102_0304_0506_0708
        assert_writes!(
            LittleEndian,
            |w| w.write_uint64(72623859790382856),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
        assert_writes!(
            BigEndian,
            |w| w.write_uint64(72623859790382856),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
    }

    #[test]
    fn should_write_single_octet_types_without_byte_order() {
        // 8-bit types have no byte order: `B` must not affect them, so the
        // little- and big-endian writers produce the very same bytes.
        assert_writes!(
            LittleEndian, 
            |w| {
                w.write_int8(-1)?;   // -1 == 0xFF
                w.write_uint8(48)?;  // 48 == 0x30
                Ok(())
            }, 
            [0xFF, 0x30]);

        assert_writes!(
            BigEndian, 
            |w| {
                w.write_int8(-1)?;
                w.write_uint8(48)?;
                Ok(())
            }, 
            [0xFF, 0x30]);
    }

    #[test]
    fn should_write_char_as_a_single_us_ascii_octet() {
        // An SBE `char` is exactly one octet. "A" is ASCII 65 == 0x41 (the
        // specification's own worked example). A single octet has no byte
        // order, so both writers must produce the same byte.
        assert_writes!(LittleEndian, |w| w.write_char('A'), [0x41]);
        assert_writes!(BigEndian, |w| w.write_char('A'), [0x41]);

        // The most common use of `char` is as an enum backing type, e.g. the
        // digit '1' == ASCII 0x31.
        assert_writes!(LittleEndian, |w| w.write_char('1'), [0x31]);

        // The boundaries of the printable US-ASCII range are accepted.
        assert_writes!(LittleEndian, |w| w.write_char(' '), [0x20]); // 0x20
        assert_writes!(LittleEndian, |w| w.write_char('~'), [0x7E]); // 0x7E

        // The implicit null value is the NUL control character, code 0x00.
        assert_writes!(LittleEndian, |w| w.write_char('\0'), [0x00]);
    }

    #[test]
    fn should_write_chars_back_to_back_without_byte_order() {
        // Consecutive `char`s land at consecutive octets, unaffected by `B`.
        assert_writes!(
            LittleEndian,
            |w| {
                w.write_char('A')?; // 0x41
                w.write_char('Z')?; // 0x5A
                Ok(())
            },
            [0x41, 0x5A]
        );
        assert_writes!(
            BigEndian,
            |w| {
                w.write_char('A')?;
                w.write_char('Z')?;
                Ok(())
            },
            [0x41, 0x5A]
        );
    }

    #[test]
    fn should_reject_chars_outside_the_sbe_char_domain() {
        // Everything except the NUL null value (0x00) and printable US-ASCII
        // (0x20..=0x7E) must be rejected: other ASCII control characters, DEL
        // (0x7F) and any non-ASCII code point.
        let invalid: [(char, u32); 4] = [
            ('\u{0001}', 0x0001), // SOH, an ASCII control character
            ('\u{001F}', 0x001F), // last control character before space (0x20)
            ('\u{007F}', 0x007F), // DEL
            ('\u{00E9}', 0x00E9), // 'é', a non-ASCII code point
        ];

        for (ch, code) in invalid {
            let mut buf = [0u8; 4];
            let err = {
                let mut w: SbeWriter<LittleEndian, _> = SbeWriter::new(&mut buf[..]);
                w.write_char(ch).unwrap_err()
            };

            assert!(
                matches!(err, SbeError::CharOutOfRange(c) if c == code),
                "char U+{code:04X} should be rejected with CharOutOfRange"
            );
            // A rejected character must not leave any trace in the sink.
            assert_eq!(buf, [0u8; 4], "a rejected char must write nothing");
        }
    }

    #[test]
    fn should_write_fields_sequentially_at_consecutive_offsets() {
        // A fixed layout covering every SBE primitive type, in API order:
        // int8 | uint8 | char | int16 | uint16 | int32 | uint32 | int64 |
        // uint64 | float | double. The little-endian wire image is the eleven
        // fields back to back: each occupies exactly the slot implied by the
        // widths declared before it, for a total of 43 octets.
        assert_writes!(
            LittleEndian, 
            |w| {
                w.write_int8(-1)?;                      // -1 == 0xFF
                w.write_uint8(171)?;                    // 171 == 0xAB
                w.write_char('A')?;                     // 'A' == 0x41
                w.write_int16(-2)?;                     // -2 == 0xFFFE
                w.write_uint16(4660)?;                  // 4660 == 0x1234
                w.write_int32(305419896)?;              // 305419896 == 0x1234_5678
                w.write_uint32(3735928559)?;            // 3735928559 == 0xDEAD_BEEF
                w.write_int64(-1)?;                     // -1 == 0xFFFF_FFFF_FFFF_FFFF
                w.write_uint64(0x0123_4567_89AB_CDEF)?; // 0x0123_4567_89AB_CDEF
                w.write_float(1.0)?;                    // 1.0f32 == 0x3F80_0000
                w.write_double(1.0)?;                   // 1.0f64 == 0x3FF0_0000_0000_0000
                Ok(())
            }, 
            [
                0xFF,                                           // int8   -1
                0xAB,                                           // uint8  171
                0x41,                                           // char   'A'
                0xFE, 0xFF,                                     // int16  -2
                0x34, 0x12,                                     // uint16 4660
                0x78, 0x56, 0x34, 0x12,                         // int32  305419896
                0xEF, 0xBE, 0xAD, 0xDE,                         // uint32 3735928559
                0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // int64  -1
                0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23, 0x01, // uint64 0x0123_4567_89AB_CDEF
                0x00, 0x00, 0x80, 0x3F,                         // float  1.0
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF0, 0x3F, // double 1.0
            ]);
    }

    #[test]
    fn should_map_sink_error_to_sbe_io_error() {
        // A one-octet buffer cannot hold a `uint16`, so the sink rejects the
        // write with `WriteZero`. This works identically under `std` (where the
        // `&mut [u8]` is wrapped in `FromStd`) and under `no_std`.
        let mut tiny = [0u8; 1];
        let mut w: SbeWriter<LittleEndian, _> = SbeWriter::new(&mut tiny[..]);

        let err = w.write_uint16(4660).unwrap_err();

        // The sink's error is collapsed into our error type.
        assert!(matches!(
            err,
            SbeError::IO(embedded_io::ErrorKind::WriteZero)
        ));
    }

    // -----------------------------------------------------------------
    //  T E S T   C A S E S   -   V A R I A B L E - L E N G T H   D A T A
    // -----------------------------------------------------------------

    #[test]
    fn should_write_variable_data_with_a_uint16_length_prefix() {
        // "hi" is two octets: a uint16 length of 2, then the bytes. The prefix
        // honours the selected byte order; the payload does not.
        assert_writes!(
            LittleEndian,
            |w| w.write_variable_data(b"hi"),
            [0x02, 0x00, b'h', b'i']
        );
        assert_writes!(
            BigEndian,
            |w| w.write_variable_data(b"hi"),
            [0x00, 0x02, b'h', b'i']
        );
    }

    #[test]
    fn should_write_empty_var_data_as_a_zero_length_prefix() {
        // An empty value is length 0 (two zero octets), never the 0xFFFF null
        // length. It is empty in both byte orders.
        assert_writes!(LittleEndian, |w| w.write_variable_data(b""), [0x00, 0x00]);
        assert_writes!(BigEndian, |w| w.write_variable_data(b""), [0x00, 0x00]);
    }

    #[test]
    fn should_write_variable_string_as_utf8_after_the_length() {
        // 'é' (U+00E9) is two octets in UTF-8, 0xC3 0xA9, so the length prefix
        // is 2: the length counts octets, not characters.
        assert_writes!(
            LittleEndian,
            |w| w.write_variable_string("\u{00E9}"),
            [0x02, 0x00, 0xC3, 0xA9]
        );
    }

    #[test]
    fn should_reject_var_data_longer_than_the_uint16_maximum() {
        // 0xFFFF is the null length, so the largest encodable payload is 65534
        // octets; a 65535-octet payload must be rejected before any write.
        let payload = [0u8; 65_535];
        let mut buf = [0u8; 8];
        let err = {
            let mut w: SbeWriter<LittleEndian, _> = SbeWriter::new(&mut buf[..]);
            w.write_variable_data(&payload).unwrap_err()
        };
        assert_eq!(err, SbeError::VarDataTooLong(65_535));
        assert_eq!(buf, [0u8; 8], "a rejected var-data must write nothing");
    }

    // -----------------------------------------------------------------
    //  T E S T   C A S E S   -   F I X E D - L E N G T H   D A T A
    // -----------------------------------------------------------------

    #[test]
    fn should_right_pad_fixed_string_with_nul_octets() {
        // "AAPL" is four octets; the field is fixed at eight, so the tail is
        // filled with NUL. Padding is byte-order independent.
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_string::<8>("AAPL"),
            [0x41, 0x41, 0x50, 0x4C, 0x00, 0x00, 0x00, 0x00]
        );
        assert_writes!(
            BigEndian,
            |w| w.write_fixed_string::<8>("AAPL"),
            [0x41, 0x41, 0x50, 0x4C, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_write_a_fixed_string_that_fills_the_field_exactly() {
        // Exactly four octets into a four-octet field: no padding is added.
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_string::<4>("AAPL"),
            [0x41, 0x41, 0x50, 0x4C]
        );
    }

    #[test]
    fn should_write_an_empty_fixed_string_as_all_nul() {
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_string::<4>(""),
            [0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_count_fixed_string_padding_in_octets() {
        // 'é' (U+00E9) is two UTF-8 octets, 0xC3 0xA9; the field is fixed at
        // three, so one NUL pad remains. Padding follows the octet length, not
        // the character count.
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_string::<3>("\u{00E9}"),
            [0xC3, 0xA9, 0x00]
        );
    }

    #[test]
    fn should_reject_a_fixed_string_longer_than_the_field() {
        // "hi!" is three octets but the field is fixed at two: reject before
        // writing anything rather than truncate.
        let mut buf = [0u8; 8];
        let err = {
            let mut w: SbeWriter<LittleEndian, _> = SbeWriter::new(&mut buf[..]);
            w.write_fixed_string::<2>("hi!").unwrap_err()
        };
        assert_eq!(err, SbeError::FixedFieldTooLong { len: 3, max: 2 });
        assert_eq!(buf, [0u8; 8], "a rejected fixed string must write nothing");
    }

    #[test]
    fn should_right_pad_fixed_data_with_zero_octets() {
        // Two octets into a six-octet field: zero-fill the tail. Raw data has
        // no terminator semantics, so the padding is just zeros.
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_data::<6>(&[0xDE, 0xAD]),
            [0xDE, 0xAD, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_write_fixed_data_that_fills_the_field_exactly() {
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_data::<2>(&[0xDE, 0xAD]),
            [0xDE, 0xAD]
        );
    }

    #[test]
    fn should_write_empty_fixed_data_as_all_zero() {
        assert_writes!(
            LittleEndian,
            |w| w.write_fixed_data::<4>(&[]),
            [0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn should_reject_fixed_data_longer_than_the_field() {
        // A three-octet payload into a two-octet field is rejected before any
        // write, leaving the sink untouched.
        let mut buf = [0u8; 8];
        let err = {
            let mut w: SbeWriter<LittleEndian, _> = SbeWriter::new(&mut buf[..]);
            w.write_fixed_data::<2>(&[1, 2, 3]).unwrap_err()
        };
        assert_eq!(err, SbeError::FixedFieldTooLong { len: 3, max: 2 });
        assert_eq!(buf, [0u8; 8], "a rejected fixed data must write nothing");
    }
}
