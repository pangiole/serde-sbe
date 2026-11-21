//! Byte-order strategies for SBE.
//!
//! SBE messages carry no markers or tags on the wire: a value's meaning comes
//! entirely from the schema, and the schema declares the byte order once
//! (little-endian by default). Because that order is fixed *before* the program
//! is compiled, we express it as a **type** rather than as runtime state.
//!
//! Selecting the order at compile time lets the compiler monomorphize every
//! conversion down to a direct `to_le_bytes()` / `to_be_bytes()` call, with no
//! stored field, no `match` and no branch at runtime.

/// Strategy trait for a byte order: how a primitive maps to/from wire bytes.
///
/// It is implemented by the zero-sized marker types [`BigEndian`] and
/// [`LittleEndian`]. A writer/reader becomes generic over `B: ByteOrder`, so
/// the concrete conversions are chosen at compile time.
///
/// Note that 8-bit types (`i8`/`u8`) are intentionally absent: a single byte
/// has no byte order.
pub trait ByteOrder {
    // --- Encoding: value -> wire bytes ---------------------------------

    fn to_int16(v: i16) -> [u8; 2];
    fn to_uint16(v: u16) -> [u8; 2];
    fn to_int32(v: i32) -> [u8; 4];
    fn to_uint32(v: u32) -> [u8; 4];
    fn to_int64(v: i64) -> [u8; 8];
    fn to_uint64(v: u64) -> [u8; 8];
    fn to_float32(v: f32) -> [u8; 4];
    fn to_double(v: f64) -> [u8; 8];

    // --- Decoding: wire bytes -> value ---------------------------------

    fn from_int16(b: [u8; 2]) -> i16;
    fn from_uint16(b: [u8; 2]) -> u16;
    fn from_int32(b: [u8; 4]) -> i32;
    fn from_uint32(b: [u8; 4]) -> u32;
    fn from_int64(b: [u8; 8]) -> i64;
    fn from_uint64(b: [u8; 8]) -> u64;
    fn from_float32(b: [u8; 4]) -> f32;
    fn from_float64(b: [u8; 8]) -> f64;
}

/// Big-endian ("network") byte order.
///
/// An *uninhabited* enum: it has no variants and therefore can never be
/// constructed. It is used purely as a type-level marker to select the
/// big-endian implementation of [`ByteOrder`] at compile time.
pub enum BigEndian {}

impl ByteOrder for BigEndian {
    fn to_int16(v: i16) -> [u8; 2] { v.to_be_bytes() }
    fn to_uint16(v: u16) -> [u8; 2] { v.to_be_bytes() }
    fn to_int32(v: i32) -> [u8; 4] { v.to_be_bytes() }
    fn to_uint32(v: u32) -> [u8; 4] { v.to_be_bytes() }
    fn to_int64(v: i64) -> [u8; 8] { v.to_be_bytes() }
    fn to_uint64(v: u64) -> [u8; 8] { v.to_be_bytes() }
    fn to_float32(v: f32) -> [u8; 4] { v.to_be_bytes() }
    fn to_double(v: f64) -> [u8; 8] { v.to_be_bytes() }

    fn from_int16(b: [u8; 2]) -> i16 { i16::from_be_bytes(b) }
    fn from_uint16(b: [u8; 2]) -> u16 { u16::from_be_bytes(b) }
    fn from_int32(b: [u8; 4]) -> i32 { i32::from_be_bytes(b) }
    fn from_uint32(b: [u8; 4]) -> u32 { u32::from_be_bytes(b) }
    fn from_int64(b: [u8; 8]) -> i64 { i64::from_be_bytes(b) }
    fn from_uint64(b: [u8; 8]) -> u64 { u64::from_be_bytes(b) }
    fn from_float32(b: [u8; 4]) -> f32 { f32::from_be_bytes(b) }
    fn from_float64(b: [u8; 8]) -> f64 { f64::from_be_bytes(b) }
}


/// Little-endian byte order, which is SBE's default.
///
/// An *uninhabited* enum: it has no variants and therefore can never be
/// constructed. It is used purely as a type-level marker to select the
/// little-endian implementation of [`ByteOrder`] at compile time.
pub enum LittleEndian {}

impl ByteOrder for LittleEndian {
    fn to_int16(v: i16) -> [u8; 2] { v.to_le_bytes() }
    fn to_uint16(v: u16) -> [u8; 2] { v.to_le_bytes() }
    fn to_int32(v: i32) -> [u8; 4] { v.to_le_bytes() }
    fn to_uint32(v: u32) -> [u8; 4] { v.to_le_bytes() }
    fn to_int64(v: i64) -> [u8; 8] { v.to_le_bytes() }
    fn to_uint64(v: u64) -> [u8; 8] { v.to_le_bytes() }
    fn to_float32(v: f32) -> [u8; 4] { v.to_le_bytes() }
    fn to_double(v: f64) -> [u8; 8] { v.to_le_bytes() }

    fn from_int16(b: [u8; 2]) -> i16 { i16::from_le_bytes(b) }
    fn from_uint16(b: [u8; 2]) -> u16 { u16::from_le_bytes(b) }
    fn from_int32(b: [u8; 4]) -> i32 { i32::from_le_bytes(b) }
    fn from_uint32(b: [u8; 4]) -> u32 { u32::from_le_bytes(b) }
    fn from_int64(b: [u8; 8]) -> i64 { i64::from_le_bytes(b) }
    fn from_uint64(b: [u8; 8]) -> u64 { u64::from_le_bytes(b) }
    fn from_float32(b: [u8; 4]) -> f32 { f32::from_le_bytes(b) }
    fn from_float64(b: [u8; 8]) -> f64 { f64::from_le_bytes(b) }
}

#[cfg(test)]
mod tests {
    use super::{BigEndian, ByteOrder, LittleEndian};

    // ---------------------------------------------------------------------
    //  K N O W N   B Y T E   S E Q U E N C E S
    // ---------------------------------------------------------------------

    #[test]
    fn should_to_int16_in_both_orders() {
        // 0x1234 == 4660
        assert_eq!(BigEndian::to_int16(0x1234), [0x12, 0x34]);
        assert_eq!(LittleEndian::to_int16(0x1234), [0x34, 0x12]);
    }

    #[test]
    fn should_to_uint16_in_both_orders() {
        // 0x1234 == 4660
        assert_eq!(BigEndian::to_uint16(0x1234), [0x12, 0x34]);
        assert_eq!(LittleEndian::to_uint16(0x1234), [0x34, 0x12]);
    }

    #[test]
    fn should_to_int32_in_both_orders() {
        // 0x12345678
        assert_eq!(BigEndian::to_int32(0x1234_5678), [0x12, 0x34, 0x56, 0x78]);
        assert_eq!(LittleEndian::to_int32(0x1234_5678), [0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn should_to_uint32_in_both_orders() {
        // 0x12345678
        assert_eq!(BigEndian::to_uint32(0x1234_5678), [0x12, 0x34, 0x56, 0x78]);
        assert_eq!(LittleEndian::to_uint32(0x1234_5678), [0x78, 0x56, 0x34, 0x12]);
    }

    #[test]
    fn should_to_int64_in_both_orders() {
        // 0x0102030405060708
        let v = 0x0102_0304_0506_0708_i64;
        assert_eq!(
            BigEndian::to_int64(v),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
        assert_eq!(
            LittleEndian::to_int64(v),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
    }

    #[test]
    fn should_to_uint64_in_both_orders() {
        // 0x0102030405060708
        let v = 0x0102_0304_0506_0708_u64;
        assert_eq!(
            BigEndian::to_uint64(v),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
        assert_eq!(
            LittleEndian::to_uint64(v),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
    }

    #[test]
    fn should_to_float32_in_both_orders() {
        // 1.0f32 has the IEEE-754 bit pattern 0x3F800000
        assert_eq!(BigEndian::to_float32(1.0), [0x3F, 0x80, 0x00, 0x00]);
        assert_eq!(LittleEndian::to_float32(1.0), [0x00, 0x00, 0x80, 0x3F]);
    }

    #[test]
    fn should_to_double_in_both_orders() {
        // 1.0f64 has the IEEE-754 bit pattern 0x3FF0000000000000
        assert_eq!(
            BigEndian::to_double(1.0),
            [0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            LittleEndian::to_double(1.0),
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF0, 0x3F]
        );
    }


    // ---------------------------------------------------------------------
    //  R O U N D - T R I P   ( from_* is the inverse of to_* )
    // ---------------------------------------------------------------------

    fn assert_round_trip_i16<B: ByteOrder>() {
        for v in [0i16, 1, -1, 0x1234, -0x1234, i16::MIN, i16::MAX] {
            assert_eq!(B::from_int16(B::to_int16(v)), v);
        }
    }

    fn assert_round_trip_u16<B: ByteOrder>() {
        for v in [0u16, 1, 0x1234, 0xABCD, u16::MAX] {
            assert_eq!(B::from_uint16(B::to_uint16(v)), v);
        }
    }

    fn assert_round_trip_i32<B: ByteOrder>() {
        for v in [0i32, 1, -1, 0x1234_5678, -0x1234_5678, i32::MIN, i32::MAX] {
            assert_eq!(B::from_int32(B::to_int32(v)), v);
        }
    }

    fn assert_round_trip_u32<B: ByteOrder>() {
        for v in [0u32, 1, 0x1234_5678, 0xDEAD_BEEF, u32::MAX] {
            assert_eq!(B::from_uint32(B::to_uint32(v)), v);
        }
    }

    fn assert_round_trip_i64<B: ByteOrder>() {
        for v in [
            0i64,
            1,
            -1,
            0x0102_0304_0506_0708,
            -0x0102_0304_0506_0708,
            i64::MIN,
            i64::MAX,
        ] {
            assert_eq!(B::from_int64(B::to_int64(v)), v);
        }
    }

    fn assert_round_trip_u64<B: ByteOrder>() {
        for v in [0u64, 1, 0x0102_0304_0506_0708, 0xDEAD_BEEF_DEAD_BEEF, u64::MAX] {
            assert_eq!(B::from_uint64(B::to_uint64(v)), v);
        }
    }

    // Compare bit patterns rather than float equality so that values such as
    // -0.0 and the infinities are checked exactly.
    fn assert_round_trip_float32<B: ByteOrder>() {
        for v in [
            0.0f32,
            -0.0,
            1.0,
            -1.5,
            f32::MIN,
            f32::MAX,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert_eq!(B::from_float32(B::to_float32(v)).to_bits(), v.to_bits());
        }
    }

    fn assert_round_trip_f64<B: ByteOrder>() {
        for v in [
            0.0f64,
            -0.0,
            1.0,
            -1.5,
            f64::MIN,
            f64::MAX,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(B::from_float64(B::to_double(v)).to_bits(), v.to_bits());
        }
    }

    #[test]
    fn should_round_trip_i16() {
        assert_round_trip_i16::<BigEndian>();
        assert_round_trip_i16::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_u16() {
        assert_round_trip_u16::<BigEndian>();
        assert_round_trip_u16::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_i32() {
        assert_round_trip_i32::<BigEndian>();
        assert_round_trip_i32::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_u32() {
        assert_round_trip_u32::<BigEndian>();
        assert_round_trip_u32::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_i64() {
        assert_round_trip_i64::<BigEndian>();
        assert_round_trip_i64::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_u64() {
        assert_round_trip_u64::<BigEndian>();
        assert_round_trip_u64::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_float32() {
        assert_round_trip_float32::<BigEndian>();
        assert_round_trip_float32::<LittleEndian>();
    }

    #[test]
    fn should_round_trip_f64() {
        assert_round_trip_f64::<BigEndian>();
        assert_round_trip_f64::<LittleEndian>();
    }
}

