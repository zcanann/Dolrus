use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::GbaFirmwareImageKind;

pub const GBA_FIRMWARE_BIOS_BYTE_COUNT: usize = 0x0000_4000;

pub const GBA_OFFICIAL_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
pub const GBA_DS_BIOS_CHECKSUM: u32 = 0xBAAE_1880;
pub const GBA_DEBUG_BIOS_CHECKSUM: u32 = 0x242C_EF81;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaFirmware {
    bios_bytes: [u8; GBA_FIRMWARE_BIOS_BYTE_COUNT],
    bios_checksum: Option<u32>,
    bios_image_kind: Option<GbaFirmwareImageKind>,
}

impl Default for GbaFirmware {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaFirmware {
    pub fn new() -> Self {
        Self {
            bios_bytes: [0; GBA_FIRMWARE_BIOS_BYTE_COUNT],
            bios_checksum: None,
            bios_image_kind: None,
        }
    }

    pub fn bios_loaded(&self) -> bool {
        self.bios_checksum.is_some()
    }

    pub const fn bios_checksum(&self) -> Option<u32> {
        self.bios_checksum
    }

    pub const fn bios_image_kind(&self) -> Option<GbaFirmwareImageKind> {
        self.bios_image_kind
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if bios_bytes.len() != GBA_FIRMWARE_BIOS_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba firmware BIOS expects exactly {GBA_FIRMWARE_BIOS_BYTE_COUNT} bytes but received {}",
                bios_bytes.len()
            )));
        }

        self.bios_bytes.copy_from_slice(bios_bytes);

        let bios_checksum = Self::compute_checksum(bios_bytes)?;
        self.bios_checksum = Some(bios_checksum);
        self.bios_image_kind = Some(GbaFirmwareImageKind::from_checksum(bios_checksum));
        Ok(())
    }

    pub fn compute_checksum(bios_bytes: &[u8]) -> Result<u32, DolrusError> {
        if bios_bytes.len() != GBA_FIRMWARE_BIOS_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba firmware BIOS checksum requires exactly {GBA_FIRMWARE_BIOS_BYTE_COUNT} bytes but received {}",
                bios_bytes.len()
            )));
        }

        let mut checksum = 0u32;
        for word_bytes in bios_bytes.chunks_exact(4) {
            checksum = checksum.wrapping_add(u32::from_le_bytes([word_bytes[0], word_bytes[1], word_bytes[2], word_bytes[3]]));
        }

        Ok(checksum)
    }

    pub fn read_bios_u8(
        &self,
        local_address: u32,
    ) -> Result<u8, DolrusError> {
        self.bios_bytes
            .get(local_address as usize)
            .copied()
            .ok_or_else(|| out_of_range_error(local_address))
    }
}

impl BusDevice for GbaFirmware {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_bios_u8(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        _value: u8,
    ) -> Result<(), DolrusError> {
        Err(DolrusError::new(format!("gba firmware BIOS is read-only at local address 0x{address:08X}")))
    }
}

fn out_of_range_error(local_address: u32) -> DolrusError {
    DolrusError::new(format!("gba firmware BIOS local address 0x{local_address:08X} is out of range"))
}
