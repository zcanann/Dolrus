#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaProgramLoadRequest<'a> {
    bios_bytes: Option<&'a [u8]>,
    cartridge_rom_bytes: Option<&'a [u8]>,
    cartridge_save_bytes: Option<&'a [u8]>,
    queued_e_reader_scan_card_bytes: &'a [&'a [u8]],
    multiboot_ewram_payload_bytes: Option<&'a [u8]>,
}

impl<'a> GbaProgramLoadRequest<'a> {
    pub const fn new() -> Self {
        Self {
            bios_bytes: None,
            cartridge_rom_bytes: None,
            cartridge_save_bytes: None,
            queued_e_reader_scan_card_bytes: &[],
            multiboot_ewram_payload_bytes: None,
        }
    }

    pub const fn with_bios_bytes(
        self,
        bios_bytes: &'a [u8],
    ) -> Self {
        Self {
            bios_bytes: Some(bios_bytes),
            ..self
        }
    }

    pub const fn with_cartridge_rom_bytes(
        self,
        cartridge_rom_bytes: &'a [u8],
    ) -> Self {
        Self {
            cartridge_rom_bytes: Some(cartridge_rom_bytes),
            ..self
        }
    }

    pub const fn with_cartridge_save_bytes(
        self,
        cartridge_save_bytes: &'a [u8],
    ) -> Self {
        Self {
            cartridge_save_bytes: Some(cartridge_save_bytes),
            ..self
        }
    }

    pub const fn with_queued_e_reader_scan_card_bytes(
        self,
        queued_e_reader_scan_card_bytes: &'a [&'a [u8]],
    ) -> Self {
        Self {
            queued_e_reader_scan_card_bytes,
            ..self
        }
    }

    pub const fn with_multiboot_ewram_payload_bytes(
        self,
        multiboot_ewram_payload_bytes: &'a [u8],
    ) -> Self {
        Self {
            multiboot_ewram_payload_bytes: Some(multiboot_ewram_payload_bytes),
            ..self
        }
    }

    pub const fn bios_bytes(&self) -> Option<&'a [u8]> {
        self.bios_bytes
    }

    pub const fn cartridge_rom_bytes(&self) -> Option<&'a [u8]> {
        self.cartridge_rom_bytes
    }

    pub const fn cartridge_save_bytes(&self) -> Option<&'a [u8]> {
        self.cartridge_save_bytes
    }

    pub const fn queued_e_reader_scan_card_bytes(&self) -> &'a [&'a [u8]] {
        self.queued_e_reader_scan_card_bytes
    }

    pub const fn multiboot_ewram_payload_bytes(&self) -> Option<&'a [u8]> {
        self.multiboot_ewram_payload_bytes
    }

    pub const fn has_boot_media(&self) -> bool {
        self.bios_bytes.is_some() || self.cartridge_rom_bytes.is_some() || self.multiboot_ewram_payload_bytes.is_some()
    }
}
