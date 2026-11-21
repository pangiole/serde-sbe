
use core::fmt;
use thiserror::Error;


/// An error that can occur during serializing to 
/// (or deserializing from) Simple Binary Encoding
// #[derive(Debug)]
#[non_exhaustive]
#[derive(Debug, Error)]
pub enum SbeError {
    
    #[error("Field '{field_name}' has length {actual_len} which exceeds maximum of {max_len}")]
    // A field exceeded maximum length was encountered
    FieldLengthExceeded {
        field_name: &'static str,
        max_len: usize,
        actual_len: usize,
    },

    #[error("Character {0:#04X} is not a valid SBE char (NUL or printable US-ASCII 0x20..=0x7E)")]
    // A `char` value outside the SBE char domain (NUL or printable US-ASCII) was encountered
    CharOutOfRange(u32),
    
    // UnexpectedEof {
    //     required: usize,
    //     remaining: usize,
    // },
    
    // InvalidHeader {
    //     template_id: u16,
    //     schema_id: u16,
    // },
    
    // InvalidEnumValue {
    //     value: u64,
    //     type_name: &'static str,
    // },
    
    // GroupBlockOverflow {
    //     count: u16,
    // },

    // thiserror crate understands Utf8Error is an inner source error
    //InvalidUtf8(Utf8Error),

    /// IO error cause by embedded reads/writes operations
    #[error("IO error: {0}")]
    IO(#[from] embedded_io::ErrorKind),
    

    #[cfg(feature = "alloc")]
    #[error("{0}")]
    Custom(alloc::string::String),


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
}