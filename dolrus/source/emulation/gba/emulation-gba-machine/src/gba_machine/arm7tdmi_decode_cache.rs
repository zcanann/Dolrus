use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmOpcodeFamily, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbOpcodeFamily, classify_arm7tdmi_arm_opcode_family, classify_arm7tdmi_thumb_opcode_family,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;
use emulation_gba_memory::GbaMemoryMap;

use super::GbaMachine;

const GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES: u32 = 1024;
const GBA_EWRAM_BYTE_COUNT: u32 = 0x0004_0000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_IWRAM_BYTE_COUNT: u32 = 0x0000_8000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_ROM_LOCAL_BASE_ADDRESS: u32 = 0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum DecodedHandlerKind {
    #[default]
    Unknown,
    ArmBranch,
    ArmProgramStatusTransfer,
    ArmSingleDataSwap,
    ArmHalfwordSignedDataTransfer,
    ArmMultiply,
    ArmBlockDataTransfer,
    ArmSingleDataTransfer,
    ArmException,
    ArmDataProcessingRegister,
    ArmDataProcessingImmediate,
    ThumbDataProcessing,
    ThumbRegisterOperation,
    ThumbLoadStore,
    ThumbAddressOperation,
    ThumbBlockDataTransfer,
    ThumbBranch,
    ThumbException,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct DecodedInstructionFlags {
    raw_bits: u8,
}

impl DecodedInstructionFlags {
    const BLOCK_DATA_TRANSFER_BIT: u8 = 1 << 0;

    const fn from_handler_kind(handler_kind: DecodedHandlerKind) -> Self {
        let mut raw_bits = 0;
        if matches!(
            handler_kind,
            DecodedHandlerKind::ArmBlockDataTransfer | DecodedHandlerKind::ThumbBlockDataTransfer
        ) {
            raw_bits |= Self::BLOCK_DATA_TRANSFER_BIT;
        }

        Self { raw_bits }
    }

    pub(super) const fn is_block_data_transfer(self) -> bool {
        self.raw_bits & Self::BLOCK_DATA_TRANSFER_BIT != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct CachedDecodedInstruction {
    pub(super) raw_opcode_bits: u32,
    pub(super) handler_kind: DecodedHandlerKind,
    pub(super) flags: DecodedInstructionFlags,
}

#[derive(Debug)]
struct Arm7tdmiDecodeLane {
    execution_mode: ArmExecutionMode,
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
        execution_mode: ArmExecutionMode,
        base_address: u32,
        region_byte_len: u32,
        instruction_width_bytes: u8,
    ) -> Self {
        let page_count = region_byte_len.div_ceil(GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES) as usize;
        Self {
            execution_mode,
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

    fn invalidate_local_address_range(
        &mut self,
        local_address: u32,
        byte_count: u32,
    ) {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return;
        };
        let Some(last_byte_offset) = address_offset
            .checked_add(byte_count.saturating_sub(1))
            .map(|end_offset| end_offset.min(self.region_byte_len.saturating_sub(1)))
        else {
            return;
        };

        let first_page_index = (address_offset / self.page_size_bytes) as usize;
        let last_page_index = (last_byte_offset / self.page_size_bytes) as usize;
        for page_index in first_page_index..=last_page_index {
            let next_generation = self.page_memory_generations[page_index].wrapping_add(1);
            self.page_memory_generations[page_index] = if next_generation == 0 { 1 } else { next_generation };
        }
    }

    fn cached_decoded_instruction(
        &mut self,
        local_address: u32,
        mut build_opcode_bits_for_local_address: impl FnMut(u32) -> Result<u32, DolrusError>,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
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

        Ok(Some(CachedDecodedInstruction {
            raw_opcode_bits: self.raw_opcode_bits[slot_index],
            handler_kind: self.handler_kinds[slot_index],
            flags: self.flags[slot_index],
        }))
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
            let raw_opcode_bits = build_opcode_bits_for_local_address(local_address)?;
            let handler_kind = classify_handler_kind(self.execution_mode, raw_opcode_bits)?;
            self.raw_opcode_bits[slot_index] = raw_opcode_bits;
            self.handler_kinds[slot_index] = handler_kind;
            self.flags[slot_index] = DecodedInstructionFlags::from_handler_kind(handler_kind);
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
                ArmExecutionMode::Thumb,
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8,
            ),
            thumb_iwram: Arm7tdmiDecodeLane::new(
                ArmExecutionMode::Thumb,
                0,
                GBA_IWRAM_BYTE_COUNT,
                Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8,
            ),
            thumb_ewram: Arm7tdmiDecodeLane::new(
                ArmExecutionMode::Thumb,
                0,
                GBA_EWRAM_BYTE_COUNT,
                Arm7tdmiMemoryAccessWidth::Halfword.byte_count() as u8,
            ),
            arm_rom: Arm7tdmiDecodeLane::new(
                ArmExecutionMode::Arm,
                GBA_ROM_LOCAL_BASE_ADDRESS,
                GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32,
                Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8,
            ),
            arm_iwram: Arm7tdmiDecodeLane::new(
                ArmExecutionMode::Arm,
                0,
                GBA_IWRAM_BYTE_COUNT,
                Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8,
            ),
            arm_ewram: Arm7tdmiDecodeLane::new(
                ArmExecutionMode::Arm,
                0,
                GBA_EWRAM_BYTE_COUNT,
                Arm7tdmiMemoryAccessWidth::Word.byte_count() as u8,
            ),
        }
    }

    fn reset_rom_lanes(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
    }

    pub(super) fn invalidate_work_ram_write(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) {
        let byte_count = access_width.byte_count();
        if let Some(ewram_local_address) = ewram_local_address(address) {
            self.thumb_ewram
                .invalidate_local_address_range(ewram_local_address, byte_count);
            self.arm_ewram
                .invalidate_local_address_range(ewram_local_address, byte_count);
            return;
        }

        if let Some(iwram_local_address) = iwram_local_address(address) {
            self.thumb_iwram
                .invalidate_local_address_range(iwram_local_address, byte_count);
            self.arm_iwram
                .invalidate_local_address_range(iwram_local_address, byte_count);
        }
    }

    pub(super) fn cached_decoded_instruction_for_execution_address(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let access_width = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
            ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
        };
        if let Some(cartridge_local_address) = memory_map.common_visible_rom_local_address(instruction_address)? {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_rom,
                ArmExecutionMode::Thumb => &mut self.thumb_rom,
            };

            return decode_lane.cached_decoded_instruction(cartridge_local_address, |local_address| {
                memory_map.load_common_visible_rom_opcode_bits_for_local_address(local_address, access_width)
            });
        }

        if let Some(ewram_local_address) = ewram_local_address(instruction_address) {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_ewram,
                ArmExecutionMode::Thumb => &mut self.thumb_ewram,
            };

            return decode_lane.cached_decoded_instruction(ewram_local_address, |local_address| {
                memory_map.load_common_mapped_opcode_bits(GBA_EWRAM_START_ADDRESS + local_address, access_width)
            });
        }

        if let Some(iwram_local_address) = iwram_local_address(instruction_address) {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_iwram,
                ArmExecutionMode::Thumb => &mut self.thumb_iwram,
            };

            return decode_lane.cached_decoded_instruction(iwram_local_address, |local_address| {
                memory_map.load_common_mapped_opcode_bits(GBA_IWRAM_START_ADDRESS + local_address, access_width)
            });
        }

        Ok(None)
    }
}

impl GbaMachine {
    pub(super) fn reset_arm7tdmi_rom_decode_cache(&mut self) {
        self.arm7tdmi_decode_cache.reset_rom_lanes();
    }

    pub(super) fn cached_arm7tdmi_decoded_instruction_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        self.arm7tdmi_decode_cache
            .cached_decoded_instruction_for_execution_address(&mut self.memory_map, instruction_address, execution_mode)
    }
}

const fn ewram_local_address(address: u32) -> Option<u32> {
    if (address >> 24) != (GBA_EWRAM_START_ADDRESS >> 24) {
        return None;
    }

    Some(address.wrapping_sub(GBA_EWRAM_START_ADDRESS) % GBA_EWRAM_BYTE_COUNT)
}

const fn iwram_local_address(address: u32) -> Option<u32> {
    if (address >> 24) != (GBA_IWRAM_START_ADDRESS >> 24) {
        return None;
    }

    Some(address.wrapping_sub(GBA_IWRAM_START_ADDRESS) % GBA_IWRAM_BYTE_COUNT)
}

fn classify_handler_kind(
    execution_mode: ArmExecutionMode,
    raw_opcode_bits: u32,
) -> Result<DecodedHandlerKind, DolrusError> {
    match execution_mode {
        ArmExecutionMode::Arm => Ok(classify_arm7tdmi_arm_opcode_family(raw_opcode_bits)?
            .map(DecodedHandlerKind::from)
            .unwrap_or_default()),
        ArmExecutionMode::Thumb => Ok(classify_arm7tdmi_thumb_opcode_family(raw_opcode_bits as u16)
            .map(DecodedHandlerKind::from)
            .unwrap_or_default()),
    }
}

impl From<Arm7tdmiArmOpcodeFamily> for DecodedHandlerKind {
    fn from(value: Arm7tdmiArmOpcodeFamily) -> Self {
        match value {
            Arm7tdmiArmOpcodeFamily::Branch => Self::ArmBranch,
            Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer => Self::ArmProgramStatusTransfer,
            Arm7tdmiArmOpcodeFamily::SingleDataSwap => Self::ArmSingleDataSwap,
            Arm7tdmiArmOpcodeFamily::HalfwordSignedDataTransfer => Self::ArmHalfwordSignedDataTransfer,
            Arm7tdmiArmOpcodeFamily::Multiply => Self::ArmMultiply,
            Arm7tdmiArmOpcodeFamily::BlockDataTransfer => Self::ArmBlockDataTransfer,
            Arm7tdmiArmOpcodeFamily::SingleDataTransfer => Self::ArmSingleDataTransfer,
            Arm7tdmiArmOpcodeFamily::Exception => Self::ArmException,
            Arm7tdmiArmOpcodeFamily::DataProcessingRegister => Self::ArmDataProcessingRegister,
            Arm7tdmiArmOpcodeFamily::DataProcessingImmediate => Self::ArmDataProcessingImmediate,
        }
    }
}

impl From<Arm7tdmiThumbOpcodeFamily> for DecodedHandlerKind {
    fn from(value: Arm7tdmiThumbOpcodeFamily) -> Self {
        match value {
            Arm7tdmiThumbOpcodeFamily::DataProcessing => Self::ThumbDataProcessing,
            Arm7tdmiThumbOpcodeFamily::RegisterOperation => Self::ThumbRegisterOperation,
            Arm7tdmiThumbOpcodeFamily::LoadStore => Self::ThumbLoadStore,
            Arm7tdmiThumbOpcodeFamily::AddressOperation => Self::ThumbAddressOperation,
            Arm7tdmiThumbOpcodeFamily::BlockDataTransfer => Self::ThumbBlockDataTransfer,
            Arm7tdmiThumbOpcodeFamily::Branch => Self::ThumbBranch,
            Arm7tdmiThumbOpcodeFamily::Exception => Self::ThumbException,
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::{DecodedHandlerKind, GbaMachine};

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
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        let first_arm_opcode = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(first_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1234));
        assert_eq!(first_arm_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x5678_1234));

        machine
            .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_entry_word(0x90EF_ABCD))
            .unwrap();

        let second_thumb_opcode = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        let second_arm_opcode = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(second_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_ABCD));
        assert_eq!(second_arm_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x90EF_ABCD));
    }

    #[test]
    fn cached_common_visible_rom_decoded_instruction_stores_handler_kinds_and_flags() {
        let mut machine = GbaMachine::new().unwrap();
        let mut rom_bytes = build_test_cartridge_rom_with_entry_word(0xEA00_0001);
        rom_bytes[0x0004..0x0008].copy_from_slice(&0x46C0_B500u32.to_le_bytes());
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let arm_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();
        let thumb_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0004, ArmExecutionMode::Thumb)
            .unwrap()
            .unwrap();

        assert_eq!(arm_instruction.handler_kind, DecodedHandlerKind::ArmBranch);
        assert!(!arm_instruction.flags.is_block_data_transfer());
        assert_eq!(thumb_instruction.handler_kind, DecodedHandlerKind::ThumbBlockDataTransfer);
        assert!(thumb_instruction.flags.is_block_data_transfer());
    }

    #[test]
    fn cached_common_visible_rom_page_rebuild_tolerates_mode_sensitive_arm_opcodes_elsewhere_in_the_page() {
        let mut machine = GbaMachine::new().unwrap();
        let mut rom_bytes = build_test_cartridge_rom_with_entry_word(0xEA00_0001);
        rom_bytes[0x0258..0x025C].copy_from_slice(&0xE14F_0000u32.to_le_bytes());
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let entry_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();

        assert_eq!(entry_instruction.raw_opcode_bits, 0xEA00_0001);
        assert_eq!(entry_instruction.handler_kind, DecodedHandlerKind::ArmBranch);
    }

    #[test]
    fn cached_work_ram_decoded_instruction_tracks_iwram_and_ewram_writes() {
        let mut machine = GbaMachine::new().unwrap();

        machine
            .with_arm7tdmi_memory(|memory| memory.store_word_value(0x0300_0000, 0xEA00_0001))
            .unwrap();
        machine
            .with_arm7tdmi_memory(|memory| memory.store_halfword_value(0x0200_0000, 0xB500))
            .unwrap();

        let iwram_arm_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0300_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();
        let ewram_thumb_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0200_0000, ArmExecutionMode::Thumb)
            .unwrap()
            .unwrap();

        assert_eq!(iwram_arm_instruction.raw_opcode_bits, 0xEA00_0001);
        assert_eq!(iwram_arm_instruction.handler_kind, DecodedHandlerKind::ArmBranch);
        assert_eq!(ewram_thumb_instruction.raw_opcode_bits, 0x0000_B500);
        assert_eq!(ewram_thumb_instruction.handler_kind, DecodedHandlerKind::ThumbBlockDataTransfer);

        machine
            .with_arm7tdmi_memory(|memory| memory.store_word_value(0x0300_0000, 0xE1A0_0000))
            .unwrap();
        machine
            .load_multiboot_payload_bytes(&0x46C0_B500u32.to_le_bytes())
            .unwrap();

        let updated_iwram_arm_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0300_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();
        let updated_ewram_thumb_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0200_00C0, ArmExecutionMode::Thumb)
            .unwrap()
            .unwrap();

        assert_eq!(updated_iwram_arm_instruction.raw_opcode_bits, 0xE1A0_0000);
        assert_eq!(updated_iwram_arm_instruction.handler_kind, DecodedHandlerKind::ArmDataProcessingRegister);
        assert_eq!(updated_ewram_thumb_instruction.raw_opcode_bits, 0x0000_B500);
        assert_eq!(updated_ewram_thumb_instruction.handler_kind, DecodedHandlerKind::ThumbBlockDataTransfer);
    }
}
