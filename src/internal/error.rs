
use core::fmt;
use thiserror::Error;
use crate::sbe;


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
    /// invalid type.
    #[error("Invalid type: {0}")]
    InvalidType(&'static str),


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


    /// A message name that could not be resolved against the schema.
    ///
    /// Every top-level SBE value must be a message declared in the schema, so a
    /// name with no matching `<sbe:message>` template cannot be encoded. The
    /// payload is the unresolved message name.
    #[error("no message template named {0:?} is defined in the schema")]
    UndefinedMessage(&'static str),


    /// A bare primitive value was offered as the top-level serializable type.
    ///
    /// SBE 1.0 has no "primitive message": every top-level transmission is a
    /// `<message>` preceded by the standard message header. A bare scalar (such
    /// as `i32` or `bool`) is therefore rejected before any octet is written.
    /// The payload names the Rust type that was offered.
    #[error("invalid message type: {0}")]
    InvalidMessageType(&'static str),


    /// The schema defines no encoding that can serve as the message header.
    ///
    /// `MessageSchema::header_type` names the composite that defines the
    /// message header layout (conventionally named `messageHeader`), and an
    /// encoding of that name must be declared under `MessageSchema::types`.
    #[error("the schema does not define the message header")]
    UndefinedHeader,


    /// A member of a composite type is not supported for the intended use.
    ///
    /// For example, a member intended to be used as a message-header field
    /// that is not named after the six standard ones, or that is not a single
    /// inline unsigned integer. The payload names the offending member.
    #[cfg(feature = "alloc")]
    #[error("composite member {0:?} is not supported for the intended use")]
    UnsupportedMember(alloc::string::String),

    /// A member of a composite type is not supported for the intended use.
    ///
    /// In `no_std` builds without `alloc`, the member name cannot be retained,
    /// so only the fact that a member is unsupported is kept.
    #[cfg(not(feature = "alloc"))]
    #[error("composite member is not supported for the intended use")]
    UnsupportedMember,


    /// A value does not fit the width the schema defined for it.
    ///
    /// For example, the SBE 1.0 standard requires every message-header field
    /// (such as `blockLength`, `templateId`, `schemaId`, etc.) to be defined
    /// as an unsigned integers; if a `blockLength` value is 300, it would
    /// exceed the maximum of `uint8`, and it couldn't be encoded without
    /// silent truncation, so it is rejected before any octet is written.
    #[error("value {value} does not fit the declared {primitive:?} member")]
    ValueOutOfRange {
        /// The value the field must carry.
        value: u64,
        /// The declared primitive width the value must fit.
        primitive: sbe::PrimitiveType,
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



impl SbeError {
    /// Builds an [`SbeError::UnsupportedMember`] for the named composite member.
    ///
    /// The member name is retained only when `alloc` is available; in strict
    /// `no_std` builds the name cannot be stored, so it is dropped and only the
    /// fact that a member is unsupported is kept.
    pub(crate) fn unsupported_member(name: &str) -> Self {
        #[cfg(feature = "alloc")] {
            SbeError::UnsupportedMember(alloc::string::String::from(name))
        }
        #[cfg(not(feature = "alloc"))] {
            let _ = name;
            SbeError::UnsupportedMember
        }
    }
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
    // Every test below renders the error, which needs `alloc`.
    #[cfg(feature = "alloc")]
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
    fn should_display_sbe_error_invalid_type() {
        use crate::alloc::string::ToString;
        // The same variant reports any Rust type SBE cannot encode.
        let e = SbeError::InvalidType("i128");
        assert_eq!(
            e.to_string(),
            "Invalid type: i128"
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

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_undefined_message() {
        use crate::alloc::string::ToString;
        // The name is rendered with quotes so it stands out in the message.
        let e = SbeError::UndefinedMessage("Ping");
        assert_eq!(
            e.to_string(),
            "no message template named \"Ping\" is defined in the schema"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_invalid_message_type() {
        use crate::alloc::string::ToString;
        // A bare scalar offered as the top-level value names the Rust type.
        let e = SbeError::InvalidMessageType("i32");
        assert_eq!(
            e.to_string(),
            "invalid message type: i32"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_undefined_header_type() {
        use crate::alloc::string::ToString;
        // The schema names no composite that can act as the message header.
        let e = SbeError::UndefinedHeader;
        assert_eq!(
            e.to_string(),
            "the schema does not define the message header"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_unsupported_member() {
        use crate::alloc::string::ToString;
        // A composite member that cannot be used as intended; the name is kept.
        let e = SbeError::unsupported_member("version");
        assert_eq!(
            e.to_string(),
            "composite member \"version\" is not supported for the intended use"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn should_display_sbe_error_header_value_out_of_range() {
        use crate::alloc::string::ToString;
        use crate::sbe;
        // A 300-octet block length declared as uint8.
        let e = SbeError::ValueOutOfRange {
            value: 300,
            primitive: sbe::PrimitiveType::UInt8,
        };
        assert_eq!(
            e.to_string(),
            "value 300 does not fit the declared UInt8 member"
        );
    }
}