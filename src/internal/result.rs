use crate::internal::error::SbeError;

/// A convenient type alias for a result able to wrap a custom SBE error
pub type SbeResult<T> = core::result::Result<T, SbeError>;