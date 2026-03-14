#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SerializationFormatVersion(u16);

impl SerializationFormatVersion {
    pub fn new(version: u16) -> Self {
        Self(version)
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SerializationSectionHeader {
    pub section_name: String,
    pub format_version: SerializationFormatVersion,
}

impl SerializationSectionHeader {
    pub fn new(
        section_name: impl Into<String>,
        format_version: SerializationFormatVersion,
    ) -> Self {
        Self {
            section_name: section_name.into(),
            format_version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SerializationFormatVersion, SerializationSectionHeader};

    #[test]
    fn stores_section_metadata() {
        let section_header = SerializationSectionHeader::new("gamecube.cpu", SerializationFormatVersion::new(1));

        assert_eq!(section_header.section_name, "gamecube.cpu");
        assert_eq!(section_header.format_version.value(), 1);
    }
}
