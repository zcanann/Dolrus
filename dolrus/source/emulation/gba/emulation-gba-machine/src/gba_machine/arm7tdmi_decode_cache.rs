use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;

use super::GbaMachine;

const GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES: u32 = 1024;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;
const GBA_ROM_LOCAL_BASE_ADDRESS: u32 = 0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum DecodedHandlerKind {
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct DecodedInstructionFlags {
    raw_bits: u8,
}

#[derive(Debug)]
struct Arm7tdmiDecodeLane {
    base_address: u32,
    region_byte_len: u32,
    instruction_width_bytes: u8,
    page_size_bytes: u32,
    slots_per_page: u32,
    page_memory_generations: Vec<u32>,
    page_decoded_generations: Vec<u32>,
    page_first_slot_indices: Vec<u32>,
    raw_opcode_bits: Vec<u32>,
    handler_kinds: Vec<DecodedHandlerKind>,
    flags: Vec<DecodedInstructionFlags>,
    valid_tags: Vec<u32>,
}

impl Arm7tdmiDecodeLane {
    const UNALLOCATED_PAGE_SLOT_INDEX: u32 = u32::MAX;

    fn new(
        base_address: u32,
        region_byte_len: u32,
        instruction_width_bytes: u8,
    ) -> Self {
        let page_count = region_byte_len.div_ceil(GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES) as usize;
        Self {
            base_address,
            region_byte_len,
            instruction_width_bytes,
            page_size_bytes: GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES,
            slots_per_page: GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES / u32::from(instruction_width_bytes),
            page_memory_generations: vec![1; page_count],
            page_decoded_generations: vec![0; page_count],
            page_first_slot_indices: vec![Self::UNALLOCATED_PAGE_SLOT_INDEX; page_count],
            raw_opcode_bits: Vec::new(),
            handler_kinds: Vec::new(),
            flags: Vec::new(),
            valid_tags: Vec::new(),
        }
    }

    fn reset(&mut self) {
        self.page_memory_generations.fill(1);
        self.page_decoded_generations.fill(0);
        self.page_first_slot_indices
            .fill(Self::UNALLOCATED_PAGE_SLOT_INDEX);
        self.raw_opcode_bits.clear();
        self.handler_kinds.clear();
        self.flags.clear();
        self.valid_tags.clear();
    }

    fn cached_opcode_bits(
        &mut self,
        local_address: u32,
        mut build_opcode_bits_for_local_address: impl FnMut(u32) -> Result<u32, DolrusError>,
    ) -> Result<Option<u32>, DolrusError> {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(None);
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        if self.page_decoded_generations[page_index] != self.page_memory_generations[page_index] {
            self.rebuild_page(page_index, &mut build_opcode_bits_for_local_address)?;
        }

        let slot_index = self.slot_index_for_address_offset(page_index, address_offset)?;
        if self.valid_tags[slot_index] != self.page_decoded_generations[page_index] {
            return Ok(None);
        }

        Ok(Some(self.raw_opcode_bits[slot_index]))
    }

    fn rebuild_page(
        &mut self,
        page_index: usize,
        build_opcode_bits_for_local_address: &mut impl FnMut(u32) -> Result<u32, DolrusError>,
    ) -> Result<(), DolrusError> {
        let first_slot_index = self.ensure_page_slot_storage(page_index)?;
        let page_start_local_address = self
            .base_address
            .checked_add((page_index as u32) * self.page_size_bytes)
            .ok_or_else(|| DolrusError::new("ARM7TDMI decode cache page local address overflowed"))?;
        let slot_count = self.slots_per_page as usize;
        let page_generation = self.page_memory_generations[page_index];

        for slot_index_in_page in 0..slot_count {
            let local_address = page_start_local_address
                .checked_add((slot_index_in_page as u32) * u32::from(self.instruction_width_bytes))
                .ok_or_else(|| DolrusError::new("ARM7TDMI decode cache slot local address overflowed"))?;
            let slot_index = first_slot_index + slot_index_in_page;
            self.raw_opcode_bits[slot_index] = build_opcode_bits_for_local_address(local_address)?;
            self.handler_kinds[slot_index] = DecodedHandlerKind::Unknown;
            self.flags[slot_index] = DecodedInstructionFlags::default();
            self.valid_tags[slot_index] = page_generation;
        }

        self.page_decoded_generations[page_index] = page_generation;
        Ok(())
    }

    fn ensure_page_slot_storage(
        &mut self,
        page_index: usize,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index != Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Ok(first_slot_index as usize);
        }

        let first_slot_index = self.raw_opcode_bits.len();
        let slot_count = self.slots_per_page as usize;
        let next_slot_len = first_slot_index
            .checked_add(slot_count)
            .ok_or_else(|| DolrusError::new("ARM7TDMI decode cache slot storage length overflowed"))?;

        self.raw_opcode_bits.resize(next_slot_len, 0);
        self.handler_kinds
            .resize(next_slot_len, DecodedHandlerKind::default());
        self.flags
            .resize(next_slot_len, DecodedInstructionFlags::default());
        self.valid_tags.resize(next_slot_len, 0);
        self.page_first_slot_indices[page_index] = first_slot_index as u32;
        Ok(first_slot_index)
    }

    fn local_address_offset(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = local_address.checked_sub(self.base_address)?;
        if address_offset >= self.region_byte_len {
            return None;
        }

        Some(address_offset)
    }

    fn slot_index_for_address_offset(
        &self,
        page_index: usize,
        address_offset: u32,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Err(DolrusError::new("ARM7TDMI decode cache page slot storage was not allocated before slot lookup"));
        }

        let slot_index_in_page = ((address_offset % self.page_size_bytes) / u32::from(self.instruction_width_bytes)) as usize;
        (first_slot_index as usize)
            .checked_add(slot_index_in_page)
            .ok_or_else(|| DolrusError::new("ARM7TDMI decode cache slot index overflowed"))
    }
}

#[allow(dead_code)]
#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiDecodeCache {
    thumb_rom: Arm7tdmiDecodeLane,
    thumb_iwram: Arm7tdmiDecodeLane,
    thumb_ewram: Arm7tdmiDecodeLane,
    arm_rom: Arm7tdmiDecodeLane,
    arm_iwram: Arm7tdmiDecodeLane,
    arm_ewram: Arm7tdmiDecodeLane,
}

impl GbaMachineArm7tdmiDecodeCache {
    pub(super) fn new() -> Self {
        Self {
            thumb_rom: Arm7tdmiDecodeLane::new(
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8,
            ),
            thumb_iwram: Arm7tdmiDecodeLane::new(0, GBA_IWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8),
            thumb_ewram: Arm7tdmiDecodeLane::new(0, GBA_EWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8),
            arm_rom: Arm7tdmiDecodeLane::new(
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8,
            ),
            arm_iwram: Arm7tdmiDecodeLane::new(0, GBA_IWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8),
            arm_ewram: Arm7tdmiDecodeLane::new(0, GBA_EWRAM_BYTE_COUNT, Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8),
        }
    }

    fn reset_rom_lanes(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
    }
}

impl GbaMachine {
    pub(super) fn reset_arm7tdmi_rom_decode_cache(&mut self) {
        self.arm7tdmi_decode_cache.reset_rom_lanes();
    }

    pub(super) fn cached_common_visible_rom_opcode_bits(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<u32>, DolrusError> {
        let Some(cartridge_local_address) = self
            .memory_map
            .common_visible_rom_local_address(instruction_address)?
        else {
            return Ok(None);
        };

        let access_width = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
            ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
        };
        let decode_lane = match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm7tdmi_decode_cache.arm_rom,
            ArmExecutionMode::Thumb => &mut self.arm7tdmi_decode_cache.thumb_rom,
        };
        let memory_map = &mut self.memory_map;

        decode_lane.cached_opcode_bits(cartridge_local_address, |local_address| {
            memory_map.load_common_visible_rom_opcode_bits_for_local_address(local_address, access_width)
        })
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::GbaMachine;

    fn build_test_cartridge_rom_with_entry_word(entry_word: u32) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x0002_0000];

        rom_bytes[0x0000..0x0004].copy_from_slice(&entry_word.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

        rom_bytes
    }

    fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }

    #[test]
    fn cached_common_visible_rom_opcode_bits_reset_when_reloading_cartridge_rom() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_entry_word(0x5678_1234))
            .unwrap();

        let first_thumb_opcode = machine
            .cached_common_visible_rom_opcode_bits(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        let first_arm_opcode = machine
            .cached_common_visible_rom_opcode_bits(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(first_thumb_opcode, Some(0x0000_1234));
        assert_eq!(first_arm_opcode, Some(0x5678_1234));

        machine
            .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_entry_word(0x90EF_ABCD))
            .unwrap();

        let second_thumb_opcode = machine
            .cached_common_visible_rom_opcode_bits(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        let second_arm_opcode = machine
            .cached_common_visible_rom_opcode_bits(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(second_thumb_opcode, Some(0x0000_ABCD));
        assert_eq!(second_arm_opcode, Some(0x90EF_ABCD));
    }
}
