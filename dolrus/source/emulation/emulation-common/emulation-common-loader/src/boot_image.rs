use common_filesystem::virtual_path::VirtualPath;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadTarget {
    Firmware,
    OpticalDisc,
    Cartridge,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BootImage {
    pub load_target: LoadTarget,
    pub source_path: VirtualPath,
}

impl BootImage {
    pub fn new(
        load_target: LoadTarget,
        source_path: VirtualPath,
    ) -> Self {
        Self { load_target, source_path }
    }
}

#[cfg(test)]
mod tests {
    use common_filesystem::virtual_path::VirtualPath;

    use super::{BootImage, LoadTarget};

    #[test]
    fn stores_loader_target_and_path() {
        let boot_image = BootImage::new(LoadTarget::OpticalDisc, VirtualPath::new("boot.iso"));

        assert_eq!(boot_image.load_target, LoadTarget::OpticalDisc);
        assert_eq!(boot_image.source_path.as_str(), "boot.iso");
    }
}
