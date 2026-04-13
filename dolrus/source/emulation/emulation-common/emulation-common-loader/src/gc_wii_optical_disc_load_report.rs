use emulation_common_disc::{DiscHeader, DiscLayout};

use crate::BootImage;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiOpticalDiscLoadReport {
    boot_image: BootImage,
    disc_layout: DiscLayout,
    disc_header: DiscHeader,
    disc_byte_count: usize,
}

impl GcWiiOpticalDiscLoadReport {
    pub(crate) fn new(
        boot_image: BootImage,
        disc_layout: DiscLayout,
        disc_header: DiscHeader,
        disc_byte_count: usize,
    ) -> Self {
        Self {
            boot_image,
            disc_layout,
            disc_header,
            disc_byte_count,
        }
    }

    pub const fn boot_image(&self) -> &BootImage {
        &self.boot_image
    }

    pub const fn disc_layout(&self) -> &DiscLayout {
        &self.disc_layout
    }

    pub const fn disc_header(&self) -> &DiscHeader {
        &self.disc_header
    }

    pub const fn disc_byte_count(&self) -> usize {
        self.disc_byte_count
    }
}
