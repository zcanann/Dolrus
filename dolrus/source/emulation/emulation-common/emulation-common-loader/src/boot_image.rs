use common_filesystem::VirtualPath;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadTarget {
    Firmware,
    OpticalDisc,
    Cartridge,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BootImage {
    load_target: LoadTarget,
    source_path: VirtualPath,
}

impl BootImage {
    pub(crate) fn new(
        load_target: LoadTarget,
        source_path: VirtualPath,
    ) -> Self {
        Self { load_target, source_path }
    }

    pub const fn load_target(&self) -> LoadTarget {
        self.load_target
    }

    pub const fn source_path(&self) -> &VirtualPath {
        &self.source_path
    }
}

#[cfg(test)]
mod tests {
    use common_filesystem::VirtualPath;

    use super::{BootImage, LoadTarget};

    #[test]
    fn stores_loader_target_and_path() {
        let boot_image = BootImage::new(LoadTarget::OpticalDisc, VirtualPath::new("boot.iso"));

        assert_eq!(boot_image.load_target(), LoadTarget::OpticalDisc);
        assert_eq!(boot_image.source_path().as_str(), "boot.iso");
    }
}
