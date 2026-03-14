#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VirtualPath {
    raw_path: String,
}

impl VirtualPath {
    pub fn new(raw_path: impl Into<String>) -> Self {
        Self { raw_path: raw_path.into() }
    }

    pub fn as_str(&self) -> &str {
        &self.raw_path
    }
}

#[cfg(test)]
mod tests {
    use super::VirtualPath;

    #[test]
    fn exposes_raw_path() {
        let virtual_path = VirtualPath::new("games/test.gcm");

        assert_eq!(virtual_path.as_str(), "games/test.gcm");
    }
}
