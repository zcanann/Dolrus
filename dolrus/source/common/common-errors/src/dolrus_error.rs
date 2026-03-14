use core::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DolrusError {
    message: String,
}

impl DolrusError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for DolrusError {
    fn fmt(
        &self,
        formatter: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for DolrusError {}
