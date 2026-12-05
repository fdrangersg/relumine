use core::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SimError {
    /// The data bytes are not valid JSON, do not match the schema, or contain
    /// out-of-range values. The message names the offending field.
    InvalidData(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::InvalidData(message) => write!(f, "invalid data: {message}"),
        }
    }
}

impl std::error::Error for SimError {}
