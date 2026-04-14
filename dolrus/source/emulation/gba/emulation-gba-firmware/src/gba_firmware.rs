use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::GbaFirmwareImageKind;
use crate::gba_hle_bios::read_hle_bios_u8;

pub const GBA_FIRMWARE_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_FIRMWARE_BIOS_ADDRESS_MASK: u32 = (GBA_FIRMWARE_BIOS_BYTE_COUNT - 1) as u32;
pub const GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD: u32 = 0x2004_2004;
pub const GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD: u32 = 0xE25E_F004;
pub const GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD: u32 = 0xE55E_C002;

pub const GBA_OFFICIAL_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
pub const GBA_DS_BIOS_CHECKSUM: u32 = 0xBAAE_1880;
pub const GBA_DEBUG_BIOS_CHECKSUM: u32 = 0x242C_EF81;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaFirmware {
    bios_bytes: [u8; GBA_FIRMWARE_BIOS_BYTE_COUNT],
    bios_checksum: Option<u32>,
    bios_image_kind: Option<GbaFirmwareImageKind>,
    bios_prefetch_word: u32,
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
            bios_prefetch_word: 0,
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
        self.bios_prefetch_word = 0;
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
        Ok(self
            .bios_bytes
            .get(local_address as usize)
            .copied()
            .ok_or_else(|| out_of_range_error(local_address))?)
    }

    pub fn latch_sequential_prefetch_word(
        &mut self,
        instruction_address: u32,
        instruction_width_bytes: u32,
    ) -> Result<(), DolrusError> {
        let prefetched_address = instruction_address.wrapping_add(instruction_width_bytes) & GBA_FIRMWARE_BIOS_ADDRESS_MASK;
        self.bios_prefetch_word = match instruction_width_bytes {
            2 => u32::from(self.read_execution_bios_halfword_wrapped(prefetched_address)),
            4 => self.read_execution_bios_word_wrapped(prefetched_address),
            _ => {
                return Err(DolrusError::new(format!(
                    "gba firmware BIOS prefetch only supports 2-byte or 4-byte instruction widths but received {instruction_width_bytes}"
                )));
            }
        };
        Ok(())
    }

    pub fn latch_hle_software_interrupt_prefetch_word(&mut self) {
        self.bios_prefetch_word = GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD;
    }

    pub fn latch_prefetch_word(
        &mut self,
        bios_prefetch_word: u32,
    ) {
        self.bios_prefetch_word = bios_prefetch_word;
    }

    pub fn read_cpu_visible_u8(
        &self,
        local_address: u32,
        cpu_executing_in_bios: bool,
    ) -> Result<u8, DolrusError> {
        validate_local_address(local_address, 0)?;
        if cpu_executing_in_bios {
            return Ok(self.read_execution_bios_u8(local_address));
        }

        Ok((self.bios_prefetch_word >> ((local_address & 0x3) * 8)) as u8)
    }

    pub fn read_cpu_visible_halfword_aligned(
        &self,
        aligned_local_address: u32,
        cpu_executing_in_bios: bool,
    ) -> Result<u16, DolrusError> {
        validate_local_address(aligned_local_address, 1)?;
        if cpu_executing_in_bios {
            return Ok(self.read_execution_bios_halfword_aligned(aligned_local_address));
        }

        Ok(((self.bios_prefetch_word >> ((aligned_local_address & 0x2) * 8)) & 0xFFFF) as u16)
    }

    pub fn read_cpu_visible_word_aligned(
        &self,
        aligned_local_address: u32,
        cpu_executing_in_bios: bool,
    ) -> Result<u32, DolrusError> {
        validate_local_address(aligned_local_address, 3)?;
        if cpu_executing_in_bios {
            return Ok(self.read_execution_bios_word_aligned(aligned_local_address));
        }

        Ok(self.bios_prefetch_word)
    }

    fn read_execution_bios_u8(
        &self,
        local_address: u32,
    ) -> u8 {
        if self.bios_loaded() {
            return self.bios_bytes[local_address as usize];
        }

        read_hle_bios_u8(local_address)
    }

    fn read_execution_bios_halfword_aligned(
        &self,
        aligned_local_address: u32,
    ) -> u16 {
        let lower_byte = self.read_execution_bios_u8(aligned_local_address);
        let upper_byte = self.read_execution_bios_u8(aligned_local_address + 1);

        u16::from_le_bytes([lower_byte, upper_byte])
    }

    fn read_execution_bios_word_aligned(
        &self,
        aligned_local_address: u32,
    ) -> u32 {
        let byte_0 = self.read_execution_bios_u8(aligned_local_address);
        let byte_1 = self.read_execution_bios_u8(aligned_local_address + 1);
        let byte_2 = self.read_execution_bios_u8(aligned_local_address + 2);
        let byte_3 = self.read_execution_bios_u8(aligned_local_address + 3);

        u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3])
    }

    fn read_execution_bios_halfword_wrapped(
        &self,
        local_address: u32,
    ) -> u16 {
        let wrapped_address = local_address & GBA_FIRMWARE_BIOS_ADDRESS_MASK;
        let lower_byte = self.read_execution_bios_u8(wrapped_address);
        let upper_byte = self.read_execution_bios_u8((wrapped_address + 1) & GBA_FIRMWARE_BIOS_ADDRESS_MASK);

        u16::from_le_bytes([lower_byte, upper_byte])
    }

    fn read_execution_bios_word_wrapped(
        &self,
        local_address: u32,
    ) -> u32 {
        let wrapped_address = local_address & GBA_FIRMWARE_BIOS_ADDRESS_MASK;
        let byte_0 = self.read_execution_bios_u8(wrapped_address);
        let byte_1 = self.read_execution_bios_u8((wrapped_address + 1) & GBA_FIRMWARE_BIOS_ADDRESS_MASK);
        let byte_2 = self.read_execution_bios_u8((wrapped_address + 2) & GBA_FIRMWARE_BIOS_ADDRESS_MASK);
        let byte_3 = self.read_execution_bios_u8((wrapped_address + 3) & GBA_FIRMWARE_BIOS_ADDRESS_MASK);

        u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3])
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

fn validate_local_address(
    local_address: u32,
    trailing_byte_count: u32,
) -> Result<(), DolrusError> {
    let last_address = local_address
        .checked_add(trailing_byte_count)
        .ok_or_else(|| out_of_range_error(local_address))?;
    if last_address >= GBA_FIRMWARE_BIOS_BYTE_COUNT as u32 {
        return Err(out_of_range_error(local_address));
    }

    Ok(())
}
