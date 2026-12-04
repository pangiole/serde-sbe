//! Byte-order conversions for SBE.
//!
//! SBE messages carry no markers or tags on the wire: a value's meaning comes
//! entirely from the schema, and the schema declares the byte order once
//! (little-endian by default). The schema is exchanged out of band, so the order
//! is not known until the program runs: it arrives as a plain value,
//! [`sbe::ByteOrder`], and every multibyte conversion below is a single
//! `match` on that value.
//!
//! Keeping the conversions here (rather than on the public schema type) keeps the
//! wire format out of the schema model: [`sbe::ByteOrder`] stays a plain data
//! enum, and the encoder/decoder ask it to translate values.

use crate::sbe;

// The `from_*` decode half is exercised only by the round-trip tests until the
// deserializer (`internal::serde::de`) is implemented, so silence `dead_code`.
//
// `from_*` takes `self` on purpose: the receiver is the byte order that selects
// the decoding, not the value being decoded, so clippy's "no self" convention
// for `from_*` constructors does not apply here.
#[allow(dead_code, clippy::wrong_self_convention)]
impl sbe::ByteOrder {

    // ----------------------------------------------------------------------
    //   E N C O D I N G
    // ----------------------------------------------------------------------

    pub(crate) fn to_int16(self, v: i16) -> [u8; 2] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_uint16(self, v: u16) -> [u8; 2] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_int32(self, v: i32) -> [u8; 4] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_uint32(self, v: u32) -> [u8; 4] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_int64(self, v: i64) -> [u8; 8] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_uint64(self, v: u64) -> [u8; 8] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_float32(self, v: f32) -> [u8; 4] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }

    pub(crate) fn to_double(self, v: f64) -> [u8; 8] {
        match self {
            sbe::ByteOrder::LittleEndian => v.to_le_bytes(),
            sbe::ByteOrder::BigEndian => v.to_be_bytes(),
        }
    }


    // ----------------------------------------------------------------------
    //   D E C O D I N G
    // ----------------------------------------------------------------------

    pub(crate) fn from_int16(self, b: [u8; 2]) -> i16 {
        match self {
            sbe::ByteOrder::LittleEndian => i16::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => i16::from_be_bytes(b),
        }
    }

    pub(crate) fn from_uint16(self, b: [u8; 2]) -> u16 {
        match self {
            sbe::ByteOrder::LittleEndian => u16::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => u16::from_be_bytes(b),
        }
    }

    pub(crate) fn from_int32(self, b: [u8; 4]) -> i32 {
        match self {
            sbe::ByteOrder::LittleEndian => i32::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => i32::from_be_bytes(b),
        }
    }

    pub(crate) fn from_uint32(self, b: [u8; 4]) -> u32 {
        match self {
            sbe::ByteOrder::LittleEndian => u32::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => u32::from_be_bytes(b),
        }
    }

    pub(crate) fn from_int64(self, b: [u8; 8]) -> i64 {
        match self {
            sbe::ByteOrder::LittleEndian => i64::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => i64::from_be_bytes(b),
        }
    }

    pub(crate) fn from_uint64(self, b: [u8; 8]) -> u64 {
        match self {
            sbe::ByteOrder::LittleEndian => u64::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => u64::from_be_bytes(b),
        }
    }

    pub(crate) fn from_float32(self, b: [u8; 4]) -> f32 {
        match self {
            sbe::ByteOrder::LittleEndian => f32::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => f32::from_be_bytes(b),
        }
    }

    pub(crate) fn from_float64(self, b: [u8; 8]) -> f64 {
        match self {
            sbe::ByteOrder::LittleEndian => f64::from_le_bytes(b),
            sbe::ByteOrder::BigEndian => f64::from_be_bytes(b),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::sbe;

    // ---------------------------------------------------------------------
    //  K N O W N   B Y T E   S E Q U E N C E S
    // ---------------------------------------------------------------------

    #[test]
    fn should_to_int16_in_both_orders() {
        // 0x1234 == 4660
        assert_eq!(sbe::ByteOrder::BigEndian.to_int16(0x1234), [0x12, 0x34]);
        assert_eq!(sbe::ByteOrder::LittleEndian.to_int16(0x1234), [0x34, 0x12]);
    }

    #[test]
    fn should_to_uint16_in_both_orders() {
        // 0x1234 == 4660
        assert_eq!(sbe::ByteOrder::BigEndian.to_uint16(0x1234), [0x12, 0x34]);
        assert_eq!(sbe::ByteOrder::LittleEndian.to_uint16(0x1234), [0x34, 0x12]);
    }

    #[test]
    fn should_to_int32_in_both_orders() {
        // 0x12345678
        assert_eq!(
            sbe::ByteOrder::BigEndian.to_int32(0x1234_5678),
            [0x12, 0x34, 0x56, 0x78]
        );
        assert_eq!(
            sbe::ByteOrder::LittleEndian.to_int32(0x1234_5678),
            [0x78, 0x56, 0x34, 0x12]
        );
    }

    #[test]
    fn should_to_uint32_in_both_orders() {
        // 0x12345678
        assert_eq!(
            sbe::ByteOrder::BigEndian.to_uint32(0x1234_5678),
            [0x12, 0x34, 0x56, 0x78]
        );
        assert_eq!(
            sbe::ByteOrder::LittleEndian.to_uint32(0x1234_5678),
            [0x78, 0x56, 0x34, 0x12]
        );
    }

    #[test]
    fn should_to_int64_in_both_orders() {
        // 0x0102030405060708
        let v = 0x0102_0304_0506_0708_i64;
        assert_eq!(
            sbe::ByteOrder::BigEndian.to_int64(v),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
        assert_eq!(
            sbe::ByteOrder::LittleEndian.to_int64(v),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
    }

    #[test]
    fn should_to_uint64_in_both_orders() {
        // 0x0102030405060708
        let v = 0x0102_0304_0506_0708_u64;
        assert_eq!(
            sbe::ByteOrder::BigEndian.to_uint64(v),
            [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
        assert_eq!(
            sbe::ByteOrder::LittleEndian.to_uint64(v),
            [0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]
        );
    }

    #[test]
    fn should_to_float32_in_both_orders() {
        // 1.0f32 has the IEEE-754 bit pattern 0x3F800000
        assert_eq!(sbe::ByteOrder::BigEndian.to_float32(1.0), [0x3F, 0x80, 0x00, 0x00]);
        assert_eq!(sbe::ByteOrder::LittleEndian.to_float32(1.0), [0x00, 0x00, 0x80, 0x3F]);
    }

    #[test]
    fn should_to_double_in_both_orders() {
        // 1.0f64 has the IEEE-754 bit pattern 0x3FF0000000000000
        assert_eq!(
            sbe::ByteOrder::BigEndian.to_double(1.0),
            [0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            sbe::ByteOrder::LittleEndian.to_double(1.0),
            [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF0, 0x3F]
        );
    }


    // ---------------------------------------------------------------------
    //  R O U N D - T R I P   ( from_* is the inverse of to_* )
    // ---------------------------------------------------------------------

    fn assert_round_trip_i16(order: sbe::ByteOrder) {
        for v in [0i16, 1, -1, 0x1234, -0x1234, i16::MIN, i16::MAX] {
            assert_eq!(order.from_int16(order.to_int16(v)), v);
        }
    }

    fn assert_round_trip_u16(order: sbe::ByteOrder) {
        for v in [0u16, 1, 0x1234, 0xABCD, u16::MAX] {
            assert_eq!(order.from_uint16(order.to_uint16(v)), v);
        }
    }

    fn assert_round_trip_i32(order: sbe::ByteOrder) {
        for v in [0i32, 1, -1, 0x1234_5678, -0x1234_5678, i32::MIN, i32::MAX] {
            assert_eq!(order.from_int32(order.to_int32(v)), v);
        }
    }

    fn assert_round_trip_u32(order: sbe::ByteOrder) {
        for v in [0u32, 1, 0x1234_5678, 0xDEAD_BEEF, u32::MAX] {
            assert_eq!(order.from_uint32(order.to_uint32(v)), v);
        }
    }

    fn assert_round_trip_i64(order: sbe::ByteOrder) {
        for v in [
            0i64,
            1,
            -1,
            0x0102_0304_0506_0708,
            -0x0102_0304_0506_0708,
            i64::MIN,
            i64::MAX,
        ] {
            assert_eq!(order.from_int64(order.to_int64(v)), v);
        }
    }

    fn assert_round_trip_u64(order: sbe::ByteOrder) {
        for v in [0u64, 1, 0x0102_0304_0506_0708, 0xDEAD_BEEF_DEAD_BEEF, u64::MAX] {
            assert_eq!(order.from_uint64(order.to_uint64(v)), v);
        }
    }

    // Compare bit patterns rather than float equality so that values such as
    // -0.0 and the infinities are checked exactly.
    fn assert_round_trip_float32(order: sbe::ByteOrder) {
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
            assert_eq!(order.from_float32(order.to_float32(v)).to_bits(), v.to_bits());
        }
    }

    fn assert_round_trip_f64(order: sbe::ByteOrder) {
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
            assert_eq!(order.from_float64(order.to_double(v)).to_bits(), v.to_bits());
        }
    }

    #[test]
    fn should_round_trip_i16() {
        assert_round_trip_i16(sbe::ByteOrder::BigEndian);
        assert_round_trip_i16(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_u16() {
        assert_round_trip_u16(sbe::ByteOrder::BigEndian);
        assert_round_trip_u16(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_i32() {
        assert_round_trip_i32(sbe::ByteOrder::BigEndian);
        assert_round_trip_i32(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_u32() {
        assert_round_trip_u32(sbe::ByteOrder::BigEndian);
        assert_round_trip_u32(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_i64() {
        assert_round_trip_i64(sbe::ByteOrder::BigEndian);
        assert_round_trip_i64(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_u64() {
        assert_round_trip_u64(sbe::ByteOrder::BigEndian);
        assert_round_trip_u64(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_float32() {
        assert_round_trip_float32(sbe::ByteOrder::BigEndian);
        assert_round_trip_float32(sbe::ByteOrder::LittleEndian);
    }

    #[test]
    fn should_round_trip_f64() {
        assert_round_trip_f64(sbe::ByteOrder::BigEndian);
        assert_round_trip_f64(sbe::ByteOrder::LittleEndian);
    }
}
