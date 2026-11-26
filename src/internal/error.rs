
use core::fmt;
use thiserror::Error;


/// An error that can occur during serializing to 
/// (or deserializing from) Simple Binary Encoding
// #[derive(Debug)]
#[non_exhaustive]
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SbeError {
    
    /// A `char` value outside the SBE `char` domain was encountered.
    ///
    /// SBE `char` accepts only NUL (`0x00`) or printable US-ASCII
    /// (`0x20..=0x7E`).
    #[error("Character {0:#04X} is not a valid SBE char (NUL or printable US-ASCII 0x20..=0x7E)")]
    CharOutOfRange(u32),


    /// A Rust type was offered to the serializer that SBE cannot encode.
    ///
    /// For example `i128`/`u128`, for which SBE 1.0 defines no 128-bit
    /// primitive. The payload is a human-readable description of the
    /// unsupported type.
    #[error("SBE has no primitive encoding for {0}")]
    UnsupportedType(&'static str),


    /// A variable-length payload (`varString`/`varData`) whose length does not
    /// fit the `uint16` length prefix.
    ///
    /// `0xFFFF` is the reserved null length, so at most 65534 octets are
    /// encodable. The payload is the offending length in octets.
    #[error("variable-length data of {0} octets exceeds the SBE uint16 length maximum (65534)")]
    VarDataTooLong(usize),


    /// A value that does not fit a fixed-length SBE field.
    ///
    /// This covers a `String` with a `length="N"` schema attribute, or a
    /// fixed-length octet array. The schema fixes the field to exactly `max`
    /// octets and pads shorter content, so longer content is rejected rather
    /// than silently truncated.
    #[error("value of {len} octets exceeds the fixed field length of {max} octets")]
    FixedFieldTooLong {
        /// The offending length, in octets.
        len: usize,
        /// The fixed field length, in octets.
        max: usize,
    },


    /// An I/O error reported by the underlying `embedded-io` sink.
    #[error("IO error: {0}")]
    IO(#[from] embedded_io::ErrorKind),


    /// A custom error produced by a downstream `serde` implementation.
    ///
    /// This form is used when `alloc` is available and retains the message.
    #[cfg(feature = "alloc")]
    #[error("{0}")]
    Custom(alloc::string::String),


    /// A custom error produced by a downstream `serde` implementation.
    ///
    /// In `no_std` builds without `alloc`, the original message cannot be
    /// retained, so only the fact that a custom error occurred is kept.
    #[cfg(not(feature = "alloc"))]
    #[error("Custom")]
    Custom
}



impl serde::ser::Error for SbeError {
    #[cfg(feature = "alloc")]
    fn custom<T: fmt::Display>(msg: T) -> Self {
        use alloc::string::ToString;
        SbeError::Custom(msg.to_string())
    }

    #[cfg(not(feature = "alloc"))]
    fn custom<T: fmt::Display>(_msg: T) -> Self {
        SbeError::Custom
    }
}



impl serde::de::Error for SbeError {
    fn custom<T: fmt::Display>(msg: T) -> SbeError {
        #[cfg(feature = "alloc")] {
            SbeError::Custom(alloc::string::ToString::to_string(&msg))
        }
        #[cfg(not(feature = "alloc"))] {
            let _ = msg;
            SbeError::Custom
        }
    }
}


#[cfg(test)]
mod test {
    use super::SbeError;
    

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_io() {
        use crate::alloc::string::ToString;
        let e = SbeError::IO(embedded_io::ErrorKind::BrokenPipe);
        assert_eq!(e.to_string(), "IO error: BrokenPipe");
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_char_out_of_range() {
        use crate::alloc::string::ToString;
        // 0x00E9 == 'é' (U+00E9), outside the printable US-ASCII range.
        let e = SbeError::CharOutOfRange(0x00E9);
        assert_eq!(
            e.to_string(),
            "Character 0xE9 is not a valid SBE char (NUL or printable US-ASCII 0x20..=0x7E)"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_unsupported_type() {
        use crate::alloc::string::ToString;
        // The same variant reports any Rust type SBE cannot encode.
        let e = SbeError::UnsupportedType("i128");
        assert_eq!(
            e.to_string(),
            "SBE has no primitive encoding for i128"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_var_data_too_long() {
        use crate::alloc::string::ToString;
        // 65535 is exactly the reserved null length (`0xFFFF`).
        let e = SbeError::VarDataTooLong(65_535);
        assert_eq!(
            e.to_string(),
            "variable-length data of 65535 octets exceeds the SBE uint16 length maximum (65534)"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_fixed_field_too_long() {
        use crate::alloc::string::ToString;
        // A 3-octet value offered to a field fixed at 2 octets.
        let e = SbeError::FixedFieldTooLong { len: 3, max: 2 };
        assert_eq!(
            e.to_string(),
            "value of 3 octets exceeds the fixed field length of 2 octets"
        );
    }
}