use emulation_gba_cartridge::GbaCartridgeRomLoadPlan;
use emulation_gba_machine::GbaMachineArm7tdmiStaticPreparedImageIdentity;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaProgramLoadRequest<'a> {
    bios_bytes: Option<&'a [u8]>,
    cartridge_rom_bytes: Option<&'a [u8]>,
    cartridge_rom_load_plan: Option<&'a GbaCartridgeRomLoadPlan>,
    cartridge_rom_static_prepared_image_identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    cartridge_save_bytes: Option<&'a [u8]>,
    queued_e_reader_scan_card_bytes: Vec<&'a [u8]>,
    multiboot_ewram_payload_bytes: Option<&'a [u8]>,
}

impl<'a> GbaProgramLoadRequest<'a> {
    pub fn new() -> Self {
        Self {
            bios_bytes: None,
            cartridge_rom_bytes: None,
            cartridge_rom_load_plan: None,
            cartridge_rom_static_prepared_image_identity: None,
            cartridge_save_bytes: None,
            queued_e_reader_scan_card_bytes: Vec::new(),
            multiboot_ewram_payload_bytes: None,
        }
    }

    pub fn with_bios_bytes(
        self,
        bios_bytes: &'a [u8],
    ) -> Self {
        Self {
            bios_bytes: Some(bios_bytes),
            ..self
        }
    }

    pub fn with_cartridge_rom_bytes(
        self,
        cartridge_rom_bytes: &'a [u8],
    ) -> Self {
        Self {
            cartridge_rom_bytes: Some(cartridge_rom_bytes),
            cartridge_rom_load_plan: None,
            cartridge_rom_static_prepared_image_identity: None,
            ..self
        }
    }

    pub fn with_cartridge_rom_load_plan(
        self,
        cartridge_rom_load_plan: &'a GbaCartridgeRomLoadPlan,
    ) -> Self {
        Self {
            cartridge_rom_bytes: None,
            cartridge_rom_load_plan: Some(cartridge_rom_load_plan),
            cartridge_rom_static_prepared_image_identity: None,
            ..self
        }
    }

    pub fn with_cartridge_rom_load_plan_and_static_prepared_image_identity(
        self,
        cartridge_rom_load_plan: &'a GbaCartridgeRomLoadPlan,
        static_prepared_image_identity: GbaMachineArm7tdmiStaticPreparedImageIdentity,
    ) -> Self {
        Self {
            cartridge_rom_bytes: None,
            cartridge_rom_load_plan: Some(cartridge_rom_load_plan),
            cartridge_rom_static_prepared_image_identity: Some(static_prepared_image_identity),
            ..self
        }
    }

    pub fn with_cartridge_save_bytes(
        self,
        cartridge_save_bytes: &'a [u8],
    ) -> Self {
        Self {
            cartridge_save_bytes: Some(cartridge_save_bytes),
            ..self
        }
    }

    pub fn with_queued_e_reader_scan_card_bytes(
        mut self,
        queued_e_reader_scan_card_bytes: &[&'a [u8]],
    ) -> Self {
        self.queued_e_reader_scan_card_bytes = queued_e_reader_scan_card_bytes.to_vec();
        self
    }

    pub fn with_multiboot_ewram_payload_bytes(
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

    pub const fn cartridge_rom_load_plan(&self) -> Option<&'a GbaCartridgeRomLoadPlan> {
        self.cartridge_rom_load_plan
    }

    pub const fn cartridge_rom_static_prepared_image_identity(&self) -> Option<GbaMachineArm7tdmiStaticPreparedImageIdentity> {
        self.cartridge_rom_static_prepared_image_identity
    }

    pub const fn has_cartridge_rom_media(&self) -> bool {
        self.cartridge_rom_bytes.is_some() || self.cartridge_rom_load_plan.is_some()
    }

    pub const fn cartridge_save_bytes(&self) -> Option<&'a [u8]> {
        self.cartridge_save_bytes
    }

    pub fn queued_e_reader_scan_card_bytes(&self) -> &[&'a [u8]] {
        &self.queued_e_reader_scan_card_bytes
    }

    pub const fn multiboot_ewram_payload_bytes(&self) -> Option<&'a [u8]> {
        self.multiboot_ewram_payload_bytes
    }

    pub fn has_boot_media(&self) -> bool {
        self.bios_bytes.is_some() || self.has_cartridge_rom_media() || self.multiboot_ewram_payload_bytes.is_some()
    }
}
