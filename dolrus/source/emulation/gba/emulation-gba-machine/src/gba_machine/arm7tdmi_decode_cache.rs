use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiArmOpcodeFamily, Arm7tdmiArmSingleDataTransferOpcode,
    Arm7tdmiDecodedArmBlockDataTransferOpcode, Arm7tdmiDecodedThumbBlockDataTransferOpcode, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferOpcode,
    Arm7tdmiThumbBlockDataTransferRegisterWalkPlan, Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, Arm7tdmiThumbOpcodeFamily,
    classify_arm7tdmi_arm_opcode_family, classify_arm7tdmi_thumb_opcode_family, decode_arm7tdmi_arm_block_data_transfer_opcode,
    decode_arm7tdmi_arm_single_data_transfer_opcode, decode_arm7tdmi_thumb_block_data_transfer_opcode, decode_arm7tdmi_thumb_load_store_opcode,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_cartridge::GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT;
use emulation_gba_firmware::GbaFirmwareHleSoftwareInterrupt;
use emulation_gba_memory::GbaMemoryMap;
use std::sync::{Arc, RwLock};

use super::GbaMachine;

const GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES: u32 = 1024;
const GBA_ARM7TDMI_INITIAL_ROM_DECODE_RESERVE_BYTE_COUNT: u32 = 0x0001_0000;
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
    const WRITES_PROGRAM_COUNTER_BIT: u8 = 1 << 1;
    const CONTROL_TRANSFER_BIT: u8 = 1 << 2;
    const HLE_SOFTWARE_INTERRUPT_CANDIDATE_BIT: u8 = 1 << 3;
    const SLOW_PATH_REQUIRED_BIT: u8 = 1 << 4;
    const READ_ONLY_MEMORY_RUNTIME_PROOF_CANDIDATE_BIT: u8 = 1 << 5;

    fn new(
        execution_mode: ArmExecutionMode,
        raw_opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
    ) -> Self {
        let mut raw_bits = 0;
        if matches!(
            handler_kind,
            DecodedHandlerKind::ArmBlockDataTransfer | DecodedHandlerKind::ThumbBlockDataTransfer
        ) {
            raw_bits |= Self::BLOCK_DATA_TRANSFER_BIT;
        }
        if writes_program_counter_candidate(execution_mode, raw_opcode_bits, handler_kind) {
            raw_bits |= Self::WRITES_PROGRAM_COUNTER_BIT;
        }
        if control_transfer_candidate(execution_mode, raw_opcode_bits, handler_kind) {
            raw_bits |= Self::CONTROL_TRANSFER_BIT;
        }
        if hle_software_interrupt_candidate(execution_mode, raw_opcode_bits) {
            raw_bits |= Self::HLE_SOFTWARE_INTERRUPT_CANDIDATE_BIT;
        }
        if slow_path_required(handler_kind) {
            raw_bits |= Self::SLOW_PATH_REQUIRED_BIT;
        }
        if read_only_memory_runtime_proof_candidate(execution_mode, raw_opcode_bits, handler_kind) {
            raw_bits |= Self::READ_ONLY_MEMORY_RUNTIME_PROOF_CANDIDATE_BIT;
        }

        Self { raw_bits }
    }

    pub(super) const fn is_block_data_transfer(self) -> bool {
        self.raw_bits & Self::BLOCK_DATA_TRANSFER_BIT != 0
    }

    pub(super) const fn writes_program_counter_candidate(self) -> bool {
        self.raw_bits & Self::WRITES_PROGRAM_COUNTER_BIT != 0
    }

    pub(super) const fn control_transfer_candidate(self) -> bool {
        self.raw_bits & Self::CONTROL_TRANSFER_BIT != 0
    }

    pub(super) const fn hle_software_interrupt_candidate(self) -> bool {
        self.raw_bits & Self::HLE_SOFTWARE_INTERRUPT_CANDIDATE_BIT != 0
    }

    pub(super) const fn slow_path_required(self) -> bool {
        self.raw_bits & Self::SLOW_PATH_REQUIRED_BIT != 0
    }

    pub(super) const fn read_only_memory_runtime_proof_candidate(self) -> bool {
        self.raw_bits & Self::READ_ONLY_MEMORY_RUNTIME_PROOF_CANDIDATE_BIT != 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum DecodedTimingKind {
    #[default]
    Ordinary,
    BranchOrControlTransfer,
    Multiply,
    SingleMemoryAccess,
    BlockMemoryAccess,
    Exception,
}

impl DecodedTimingKind {
    const fn from_handler_kind(handler_kind: DecodedHandlerKind) -> Self {
        match handler_kind {
            DecodedHandlerKind::ArmBranch | DecodedHandlerKind::ThumbBranch => Self::BranchOrControlTransfer,
            DecodedHandlerKind::ArmMultiply => Self::Multiply,
            DecodedHandlerKind::ArmSingleDataSwap
            | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
            | DecodedHandlerKind::ArmSingleDataTransfer
            | DecodedHandlerKind::ThumbLoadStore => Self::SingleMemoryAccess,
            DecodedHandlerKind::ArmBlockDataTransfer | DecodedHandlerKind::ThumbBlockDataTransfer => Self::BlockMemoryAccess,
            DecodedHandlerKind::ArmException | DecodedHandlerKind::ThumbException => Self::Exception,
            _ => Self::Ordinary,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum DecodedMemoryKind {
    #[default]
    RegisterOnly,
    SingleMemoryAccess,
    BlockMemoryAccess,
}

impl DecodedMemoryKind {
    const fn from_handler_kind(handler_kind: DecodedHandlerKind) -> Self {
        match handler_kind {
            DecodedHandlerKind::ArmSingleDataSwap
            | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
            | DecodedHandlerKind::ArmSingleDataTransfer
            | DecodedHandlerKind::ThumbLoadStore => Self::SingleMemoryAccess,
            DecodedHandlerKind::ArmBlockDataTransfer | DecodedHandlerKind::ThumbBlockDataTransfer => Self::BlockMemoryAccess,
            _ => Self::RegisterOnly,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct CachedDecodedInstruction {
    pub(super) raw_opcode_bits: u32,
    pub(super) handler_kind: DecodedHandlerKind,
    pub(super) flags: DecodedInstructionFlags,
    pub(super) timing_kind: DecodedTimingKind,
    pub(super) memory_kind: DecodedMemoryKind,
    pub(super) arm_block_data_transfer_opcode: DecodedArmBlockDataTransferOpcode,
    pub(super) thumb_block_data_transfer_opcode: DecodedThumbBlockDataTransferOpcode,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct DecodedArmBlockDataTransferOpcode {
    raw_bits: u64,
    register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
}

impl DecodedArmBlockDataTransferOpcode {
    const INVALID_RAW_BITS: u64 = 0;
    const VALID_BIT: u64 = 1;
    const LOAD_BIT: u64 = 1 << 1;
    const BASE_REGISTER_INDEX_SHIFT: u64 = 2;
    const BASE_REGISTER_INDEX_MASK: u64 = 0x0F << Self::BASE_REGISTER_INDEX_SHIFT;
    const REGISTER_LIST_SHIFT: u64 = 6;
    const REGISTER_LIST_MASK: u64 = 0xFFFF << Self::REGISTER_LIST_SHIFT;
    const INCREMENT_ADDRESS_BIT: u64 = 1 << 22;
    const PRE_INDEX_BIT: u64 = 1 << 23;
    const SPECIAL_REGISTER_BANK_BIT: u64 = 1 << 24;
    const WRITEBACK_BIT: u64 = 1 << 25;
    const TRANSFERRED_WORD_COUNT_SHIFT: u64 = 26;
    const TRANSFERRED_WORD_COUNT_MASK: u64 = 0x1F << Self::TRANSFERRED_WORD_COUNT_SHIFT;
    const LOADS_PROGRAM_COUNTER_BIT: u64 = 1 << 31;
    const LOAD_SKIPS_BASE_WRITEBACK_BIT: u64 = 1 << 32;

    fn from_decoded_opcode(opcode: Option<Arm7tdmiArmBlockDataTransferOpcode>) -> Self {
        let Some(opcode) = opcode else {
            return Self {
                raw_bits: Self::INVALID_RAW_BITS,
                register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan::default(),
            };
        };

        let decoded_opcode = Arm7tdmiDecodedArmBlockDataTransferOpcode::new(opcode);
        let (load, base_register_index, register_list, increment_address, pre_index, special_register_bank, writeback) = match opcode {
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            } => (
                true,
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            ),
            Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            } => (
                false,
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            ),
        };

        let mut raw_bits = Self::VALID_BIT;
        if load {
            raw_bits |= Self::LOAD_BIT;
        }
        raw_bits |= ((base_register_index as u64) << Self::BASE_REGISTER_INDEX_SHIFT) & Self::BASE_REGISTER_INDEX_MASK;
        raw_bits |= (u64::from(register_list) << Self::REGISTER_LIST_SHIFT) & Self::REGISTER_LIST_MASK;
        if increment_address {
            raw_bits |= Self::INCREMENT_ADDRESS_BIT;
        }
        if pre_index {
            raw_bits |= Self::PRE_INDEX_BIT;
        }
        if special_register_bank {
            raw_bits |= Self::SPECIAL_REGISTER_BANK_BIT;
        }
        if writeback {
            raw_bits |= Self::WRITEBACK_BIT;
        }
        raw_bits |= (u64::from(decoded_opcode.transferred_word_count()) << Self::TRANSFERRED_WORD_COUNT_SHIFT) & Self::TRANSFERRED_WORD_COUNT_MASK;
        if decoded_opcode.loads_program_counter() {
            raw_bits |= Self::LOADS_PROGRAM_COUNTER_BIT;
        }
        if decoded_opcode.load_skips_base_writeback() {
            raw_bits |= Self::LOAD_SKIPS_BASE_WRITEBACK_BIT;
        }

        Self {
            raw_bits,
            register_walk_plan: decoded_opcode.register_walk_plan(),
        }
    }

    fn from_cached_instruction(
        execution_mode: ArmExecutionMode,
        raw_opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
    ) -> Self {
        if execution_mode != ArmExecutionMode::Arm || handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
            return Self::default();
        }

        Self::from_decoded_opcode(decode_arm7tdmi_arm_block_data_transfer_opcode(raw_opcode_bits))
    }

    pub(super) fn decoded_opcode(self) -> Option<Arm7tdmiDecodedArmBlockDataTransferOpcode> {
        if self.raw_bits & Self::VALID_BIT == 0 {
            return None;
        }

        let base_register_index = ((self.raw_bits & Self::BASE_REGISTER_INDEX_MASK) >> Self::BASE_REGISTER_INDEX_SHIFT) as usize;
        let register_list = ((self.raw_bits & Self::REGISTER_LIST_MASK) >> Self::REGISTER_LIST_SHIFT) as u16;
        let increment_address = self.raw_bits & Self::INCREMENT_ADDRESS_BIT != 0;
        let pre_index = self.raw_bits & Self::PRE_INDEX_BIT != 0;
        let special_register_bank = self.raw_bits & Self::SPECIAL_REGISTER_BANK_BIT != 0;
        let writeback = self.raw_bits & Self::WRITEBACK_BIT != 0;

        let opcode = if self.raw_bits & Self::LOAD_BIT != 0 {
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            }
        } else {
            Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
                special_register_bank,
                writeback,
            }
        };
        let transferred_word_count = (self.raw_bits & Self::TRANSFERRED_WORD_COUNT_MASK) >> Self::TRANSFERRED_WORD_COUNT_SHIFT;

        Some(Arm7tdmiDecodedArmBlockDataTransferOpcode::from_decoded_parts(
            opcode,
            self.register_walk_plan,
            (transferred_word_count as u32) * 4,
            self.raw_bits & Self::LOADS_PROGRAM_COUNTER_BIT != 0,
            self.raw_bits & Self::LOAD_SKIPS_BASE_WRITEBACK_BIT != 0,
        ))
    }

    pub(super) const fn timing_correction(self) -> Option<(bool, u8)> {
        if self.raw_bits & Self::VALID_BIT == 0 {
            return None;
        }

        let load_operation = self.raw_bits & Self::LOAD_BIT != 0;
        let transferred_word_count = ((self.raw_bits & Self::TRANSFERRED_WORD_COUNT_MASK) >> Self::TRANSFERRED_WORD_COUNT_SHIFT) as u8;
        Some((load_operation, transferred_word_count))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct DecodedThumbBlockDataTransferOpcode {
    raw_bits: u32,
    register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan,
}

impl DecodedThumbBlockDataTransferOpcode {
    const INVALID_RAW_BITS: u32 = 0;
    const VALID_BIT: u32 = 1;
    const LOAD_BIT: u32 = 1 << 1;
    const BASE_REGISTER_INDEX_SHIFT: u32 = 2;
    const BASE_REGISTER_INDEX_MASK: u32 = 0x0F << Self::BASE_REGISTER_INDEX_SHIFT;
    const REGISTER_LIST_SHIFT: u32 = 6;
    const REGISTER_LIST_MASK: u32 = 0xFFFF << Self::REGISTER_LIST_SHIFT;
    const INCREMENT_ADDRESS_BIT: u32 = 1 << 22;
    const PRE_INDEX_BIT: u32 = 1 << 23;
    const TRANSFERRED_WORD_COUNT_SHIFT: u32 = 24;
    const TRANSFERRED_WORD_COUNT_MASK: u32 = 0x1F << Self::TRANSFERRED_WORD_COUNT_SHIFT;
    const LOADS_PROGRAM_COUNTER_BIT: u32 = 1 << 29;
    const LOAD_SKIPS_BASE_WRITEBACK_BIT: u32 = 1 << 30;

    fn from_decoded_opcode(opcode: Option<Arm7tdmiThumbBlockDataTransferOpcode>) -> Self {
        let Some(opcode) = opcode else {
            return Self {
                raw_bits: Self::INVALID_RAW_BITS,
                register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::default(),
            };
        };

        let (load, base_register_index, register_list, increment_address, pre_index) = match opcode {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (true, base_register_index, register_list, increment_address, pre_index),
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            } => (false, base_register_index, register_list, increment_address, pre_index),
        };

        let mut raw_bits = Self::VALID_BIT;
        if load {
            raw_bits |= Self::LOAD_BIT;
        }
        raw_bits |= ((base_register_index as u32) << Self::BASE_REGISTER_INDEX_SHIFT) & Self::BASE_REGISTER_INDEX_MASK;
        raw_bits |= (u32::from(register_list) << Self::REGISTER_LIST_SHIFT) & Self::REGISTER_LIST_MASK;
        if increment_address {
            raw_bits |= Self::INCREMENT_ADDRESS_BIT;
        }
        if pre_index {
            raw_bits |= Self::PRE_INDEX_BIT;
        }
        raw_bits |= (transferred_word_count(register_list) << Self::TRANSFERRED_WORD_COUNT_SHIFT) & Self::TRANSFERRED_WORD_COUNT_MASK;
        if load && (register_list == 0 || register_list & (1 << 15) != 0) {
            raw_bits |= Self::LOADS_PROGRAM_COUNTER_BIT;
        }
        if load && register_list & (1 << base_register_index) != 0 {
            raw_bits |= Self::LOAD_SKIPS_BASE_WRITEBACK_BIT;
        }

        Self {
            raw_bits,
            register_walk_plan: Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(register_list),
        }
    }

    fn from_cached_instruction(
        execution_mode: ArmExecutionMode,
        raw_opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
    ) -> Self {
        if execution_mode != ArmExecutionMode::Thumb || handler_kind != DecodedHandlerKind::ThumbBlockDataTransfer {
            return Self::default();
        }

        Self::from_decoded_opcode(decode_arm7tdmi_thumb_block_data_transfer_opcode(raw_opcode_bits as u16))
    }

    pub(super) fn decoded_opcode(self) -> Option<Arm7tdmiDecodedThumbBlockDataTransferOpcode> {
        if self.raw_bits & Self::VALID_BIT == 0 {
            return None;
        }

        let base_register_index = ((self.raw_bits & Self::BASE_REGISTER_INDEX_MASK) >> Self::BASE_REGISTER_INDEX_SHIFT) as usize;
        let register_list = ((self.raw_bits & Self::REGISTER_LIST_MASK) >> Self::REGISTER_LIST_SHIFT) as u16;
        let increment_address = self.raw_bits & Self::INCREMENT_ADDRESS_BIT != 0;
        let pre_index = self.raw_bits & Self::PRE_INDEX_BIT != 0;

        let opcode = if self.raw_bits & Self::LOAD_BIT != 0 {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            }
        } else {
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address,
                pre_index,
            }
        };
        let transferred_word_count = (self.raw_bits & Self::TRANSFERRED_WORD_COUNT_MASK) >> Self::TRANSFERRED_WORD_COUNT_SHIFT;

        Some(Arm7tdmiDecodedThumbBlockDataTransferOpcode::from_decoded_parts(
            opcode,
            self.register_walk_plan,
            transferred_word_count * 4,
            self.raw_bits & Self::LOADS_PROGRAM_COUNTER_BIT != 0,
            self.raw_bits & Self::LOAD_SKIPS_BASE_WRITEBACK_BIT != 0,
        ))
    }

    pub(super) const fn timing_correction(self) -> Option<(bool, u8)> {
        if self.raw_bits & Self::VALID_BIT == 0 {
            return None;
        }

        let load_operation = self.raw_bits & Self::LOAD_BIT != 0;
        let transferred_word_count = ((self.raw_bits & Self::TRANSFERRED_WORD_COUNT_MASK) >> Self::TRANSFERRED_WORD_COUNT_SHIFT) as u8;
        Some((load_operation, transferred_word_count))
    }
}

const fn transferred_word_count(register_list: u16) -> u32 {
    if register_list == 0 { 16 } else { register_list.count_ones() }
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
    timing_kinds: Vec<DecodedTimingKind>,
    memory_kinds: Vec<DecodedMemoryKind>,
    arm_block_data_transfer_opcodes: Vec<DecodedArmBlockDataTransferOpcode>,
    thumb_block_data_transfer_opcodes: Vec<DecodedThumbBlockDataTransferOpcode>,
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
            timing_kinds: Vec::new(),
            memory_kinds: Vec::new(),
            arm_block_data_transfer_opcodes: Vec::new(),
            thumb_block_data_transfer_opcodes: Vec::new(),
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
        self.timing_kinds.clear();
        self.memory_kinds.clear();
        self.arm_block_data_transfer_opcodes.clear();
        self.thumb_block_data_transfer_opcodes.clear();
        self.valid_tags.clear();
    }

    fn reserve_slot_capacity_for_byte_len(
        &mut self,
        byte_len: u32,
    ) {
        let slot_count = self.slot_count_for_byte_len(byte_len);
        reserve_vec_min_capacity(&mut self.raw_opcode_bits, slot_count);
        reserve_vec_min_capacity(&mut self.handler_kinds, slot_count);
        reserve_vec_min_capacity(&mut self.flags, slot_count);
        reserve_vec_min_capacity(&mut self.timing_kinds, slot_count);
        reserve_vec_min_capacity(&mut self.memory_kinds, slot_count);
        reserve_vec_min_capacity(&mut self.arm_block_data_transfer_opcodes, slot_count);
        reserve_vec_min_capacity(&mut self.thumb_block_data_transfer_opcodes, slot_count);
        reserve_vec_min_capacity(&mut self.valid_tags, slot_count);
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
        shared_lane: Option<&Arm7tdmiSharedRomDecodeLane>,
        shared_rom_page_counters: Option<&mut Arm7tdmiSharedRomDecodePageCounters>,
        mut build_opcode_bits_for_local_address: impl FnMut(u32) -> Result<u32, DolrusError>,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let mut shared_rom_page_counters = shared_rom_page_counters;
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(None);
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        if self.page_decoded_generations[page_index] != self.page_memory_generations[page_index] {
            if let Some(shared_lane) = shared_lane {
                match shared_lane.get_or_build_page(page_index, || {
                    self.rebuild_page(page_index, &mut build_opcode_bits_for_local_address)?;
                    Ok(Arc::new(Arm7tdmiSharedDecodePage::from_local_lane_page(self, page_index)?))
                })? {
                    Some(Arm7tdmiSharedRomDecodePageAccess::Hit(shared_page)) => {
                        self.copy_shared_page_into_local_storage(page_index, &shared_page)?;
                        if let Some(counters) = shared_rom_page_counters.as_deref_mut() {
                            counters.record_hit();
                        }
                    }
                    Some(Arm7tdmiSharedRomDecodePageAccess::Published) => {
                        if let Some(counters) = shared_rom_page_counters.as_deref_mut() {
                            counters.record_publish();
                        }
                    }
                    None => self.rebuild_page(page_index, &mut build_opcode_bits_for_local_address)?,
                }
            } else {
                self.rebuild_page(page_index, &mut build_opcode_bits_for_local_address)?;
            }
        }

        let slot_index = self.slot_index_for_address_offset(page_index, address_offset)?;
        if self.valid_tags[slot_index] != self.page_decoded_generations[page_index] {
            return Ok(None);
        }

        Ok(Some(CachedDecodedInstruction {
            raw_opcode_bits: self.raw_opcode_bits[slot_index],
            handler_kind: self.handler_kinds[slot_index],
            flags: self.flags[slot_index],
            timing_kind: self.timing_kinds[slot_index],
            memory_kind: self.memory_kinds[slot_index],
            arm_block_data_transfer_opcode: self.arm_block_data_transfer_opcodes[slot_index],
            thumb_block_data_transfer_opcode: self.thumb_block_data_transfer_opcodes[slot_index],
        }))
    }

    fn copy_shared_page_into_local_storage(
        &mut self,
        page_index: usize,
        shared_page: &Arm7tdmiSharedDecodePage,
    ) -> Result<(), DolrusError> {
        let first_slot_index = self.ensure_page_slot_storage(page_index)?;
        let slot_count = self.slots_per_page as usize;
        if shared_page.raw_opcode_bits.len() != slot_count
            || shared_page.handler_kinds.len() != slot_count
            || shared_page.flags.len() != slot_count
            || shared_page.timing_kinds.len() != slot_count
            || shared_page.memory_kinds.len() != slot_count
            || shared_page.arm_block_data_transfer_opcodes.len() != slot_count
            || shared_page.thumb_block_data_transfer_opcodes.len() != slot_count
        {
            return Err(DolrusError::new("ARM7TDMI shared ROM decode page slot count did not match local decode lane"));
        }

        let slot_range = first_slot_index..first_slot_index + slot_count;
        self.raw_opcode_bits[slot_range.clone()].copy_from_slice(&shared_page.raw_opcode_bits);
        self.handler_kinds[slot_range.clone()].copy_from_slice(&shared_page.handler_kinds);
        self.flags[slot_range.clone()].copy_from_slice(&shared_page.flags);
        self.timing_kinds[slot_range.clone()].copy_from_slice(&shared_page.timing_kinds);
        self.memory_kinds[slot_range.clone()].copy_from_slice(&shared_page.memory_kinds);
        self.arm_block_data_transfer_opcodes[slot_range.clone()].copy_from_slice(&shared_page.arm_block_data_transfer_opcodes);
        self.thumb_block_data_transfer_opcodes[slot_range.clone()].copy_from_slice(&shared_page.thumb_block_data_transfer_opcodes);

        let page_generation = self.page_memory_generations[page_index];
        self.valid_tags[slot_range].fill(page_generation);
        self.page_decoded_generations[page_index] = page_generation;
        Ok(())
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
            let flags = DecodedInstructionFlags::new(self.execution_mode, raw_opcode_bits, handler_kind);
            let arm_block_data_transfer_opcode = DecodedArmBlockDataTransferOpcode::from_cached_instruction(self.execution_mode, raw_opcode_bits, handler_kind);
            let thumb_block_data_transfer_opcode =
                DecodedThumbBlockDataTransferOpcode::from_cached_instruction(self.execution_mode, raw_opcode_bits, handler_kind);
            self.raw_opcode_bits[slot_index] = raw_opcode_bits;
            self.handler_kinds[slot_index] = handler_kind;
            self.flags[slot_index] = flags;
            self.timing_kinds[slot_index] = DecodedTimingKind::from_handler_kind(handler_kind);
            self.memory_kinds[slot_index] = DecodedMemoryKind::from_handler_kind(handler_kind);
            self.arm_block_data_transfer_opcodes[slot_index] = arm_block_data_transfer_opcode;
            self.thumb_block_data_transfer_opcodes[slot_index] = thumb_block_data_transfer_opcode;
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
        self.timing_kinds
            .resize(next_slot_len, DecodedTimingKind::default());
        self.memory_kinds
            .resize(next_slot_len, DecodedMemoryKind::default());
        self.arm_block_data_transfer_opcodes
            .resize(next_slot_len, DecodedArmBlockDataTransferOpcode::default());
        self.thumb_block_data_transfer_opcodes
            .resize(next_slot_len, DecodedThumbBlockDataTransferOpcode::default());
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

    fn slot_count_for_byte_len(
        &self,
        byte_len: u32,
    ) -> usize {
        let capped_byte_len = byte_len.min(self.region_byte_len);
        if capped_byte_len == 0 {
            return 0;
        }

        let page_count = capped_byte_len.div_ceil(self.page_size_bytes) as usize;
        page_count.saturating_mul(self.slots_per_page as usize)
    }
}

#[derive(Debug)]
struct Arm7tdmiSharedDecodePage {
    raw_opcode_bits: Box<[u32]>,
    handler_kinds: Box<[DecodedHandlerKind]>,
    flags: Box<[DecodedInstructionFlags]>,
    timing_kinds: Box<[DecodedTimingKind]>,
    memory_kinds: Box<[DecodedMemoryKind]>,
    arm_block_data_transfer_opcodes: Box<[DecodedArmBlockDataTransferOpcode]>,
    thumb_block_data_transfer_opcodes: Box<[DecodedThumbBlockDataTransferOpcode]>,
}

impl Arm7tdmiSharedDecodePage {
    fn from_local_lane_page(
        lane: &Arm7tdmiDecodeLane,
        page_index: usize,
    ) -> Result<Self, DolrusError> {
        let first_slot_index = lane.page_first_slot_indices[page_index];
        if first_slot_index == Arm7tdmiDecodeLane::UNALLOCATED_PAGE_SLOT_INDEX {
            return Err(DolrusError::new("ARM7TDMI decode cache page slot storage was not allocated before sharing"));
        }

        let first_slot_index = first_slot_index as usize;
        let slot_count = lane.slots_per_page as usize;
        let slot_range = first_slot_index..first_slot_index + slot_count;
        Ok(Self {
            raw_opcode_bits: lane.raw_opcode_bits[slot_range.clone()].into(),
            handler_kinds: lane.handler_kinds[slot_range.clone()].into(),
            flags: lane.flags[slot_range.clone()].into(),
            timing_kinds: lane.timing_kinds[slot_range.clone()].into(),
            memory_kinds: lane.memory_kinds[slot_range.clone()].into(),
            arm_block_data_transfer_opcodes: lane.arm_block_data_transfer_opcodes[slot_range.clone()].into(),
            thumb_block_data_transfer_opcodes: lane.thumb_block_data_transfer_opcodes[slot_range].into(),
        })
    }
}

#[derive(Debug)]
struct Arm7tdmiSharedRomDecodeLane {
    pages: Vec<RwLock<Option<Arc<Arm7tdmiSharedDecodePage>>>>,
}

enum Arm7tdmiSharedRomDecodePageAccess {
    Hit(Arc<Arm7tdmiSharedDecodePage>),
    Published,
}

impl Arm7tdmiSharedRomDecodeLane {
    fn new() -> Self {
        let page_count = (GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32).div_ceil(GBA_ARM7TDMI_DECODE_CACHE_PAGE_SIZE_BYTES) as usize;
        Self {
            pages: (0..page_count).map(|_| RwLock::new(None)).collect(),
        }
    }

    fn get_or_build_page(
        &self,
        page_index: usize,
        build_page: impl FnOnce() -> Result<Arc<Arm7tdmiSharedDecodePage>, DolrusError>,
    ) -> Result<Option<Arm7tdmiSharedRomDecodePageAccess>, DolrusError> {
        let Some(page_slot) = self.pages.get(page_index) else {
            return Ok(None);
        };
        let read_guard = match page_slot.read() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        if let Some(page) = read_guard.clone() {
            return Ok(Some(Arm7tdmiSharedRomDecodePageAccess::Hit(page)));
        }
        drop(read_guard);

        let mut guard = match page_slot.write() {
            Ok(guard) => guard,
            Err(poisoned_guard) => poisoned_guard.into_inner(),
        };
        if let Some(page) = guard.clone() {
            return Ok(Some(Arm7tdmiSharedRomDecodePageAccess::Hit(page)));
        }

        *guard = Some(build_page()?);
        Ok(Some(Arm7tdmiSharedRomDecodePageAccess::Published))
    }

    #[cfg(test)]
    fn cached_page_count(&self) -> usize {
        self.pages
            .iter()
            .filter(|page_slot| match page_slot.read() {
                Ok(guard) => guard.is_some(),
                Err(poisoned_guard) => poisoned_guard.into_inner().is_some(),
            })
            .count()
    }
}

#[derive(Debug)]
pub struct GbaMachineArm7tdmiSharedRomDecodeCache {
    thumb_rom: Arm7tdmiSharedRomDecodeLane,
    arm_rom: Arm7tdmiSharedRomDecodeLane,
}

impl GbaMachineArm7tdmiSharedRomDecodeCache {
    pub fn new() -> Self {
        Self {
            thumb_rom: Arm7tdmiSharedRomDecodeLane::new(),
            arm_rom: Arm7tdmiSharedRomDecodeLane::new(),
        }
    }
}

impl Default for GbaMachineArm7tdmiSharedRomDecodeCache {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Arm7tdmiSharedRomDecodePageCounters {
    enabled: bool,
    hit_count: u64,
    publish_count: u64,
}

impl Arm7tdmiSharedRomDecodePageCounters {
    fn set_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.enabled = enabled;
    }

    fn reset_counts(&mut self) {
        let enabled = self.enabled;
        *self = Self { enabled, ..Self::default() };
    }

    fn record_hit(&mut self) {
        if self.enabled {
            self.hit_count = self.hit_count.saturating_add(1);
        }
    }

    fn record_publish(&mut self) {
        if self.enabled {
            self.publish_count = self.publish_count.saturating_add(1);
        }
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
    shared_rom: Option<Arc<GbaMachineArm7tdmiSharedRomDecodeCache>>,
    shared_rom_decode_page_counters: Arm7tdmiSharedRomDecodePageCounters,
}

impl GbaMachineArm7tdmiDecodeCache {
    pub(super) fn new() -> Self {
        let mut decode_cache = Self {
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
            shared_rom: None,
            shared_rom_decode_page_counters: Arm7tdmiSharedRomDecodePageCounters::default(),
        };
        decode_cache.reserve_work_ram_lane_slot_capacity();
        decode_cache
    }

    fn reset_rom_lanes(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
        self.shared_rom = None;
    }

    fn reset_rom_lanes_preserving_shared_cache(&mut self) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
    }

    fn set_shared_rom_decode_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
    ) {
        self.thumb_rom.reset();
        self.arm_rom.reset();
        self.shared_rom = Some(shared_rom);
    }

    pub(super) fn set_performance_counters_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.shared_rom_decode_page_counters.set_enabled(enabled);
    }

    pub(super) fn reset_performance_counters(&mut self) {
        self.shared_rom_decode_page_counters.reset_counts();
    }

    pub(super) fn shared_rom_decode_page_counts(&self) -> (u64, u64) {
        (
            self.shared_rom_decode_page_counters.hit_count,
            self.shared_rom_decode_page_counters.publish_count,
        )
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

    pub(super) fn reserve_rom_lane_slot_capacity(
        &mut self,
        visible_rom_byte_count: u32,
    ) {
        let reserved_byte_count = visible_rom_byte_count.min(GBA_ARM7TDMI_INITIAL_ROM_DECODE_RESERVE_BYTE_COUNT);
        self.thumb_rom
            .reserve_slot_capacity_for_byte_len(reserved_byte_count);
        self.arm_rom
            .reserve_slot_capacity_for_byte_len(reserved_byte_count);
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
        if let Some(cartridge_local_address) = memory_map.common_visible_rom_local_address(instruction_address) {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_rom,
                ArmExecutionMode::Thumb => &mut self.thumb_rom,
            };
            let shared_lane = match (self.shared_rom.as_deref(), execution_mode) {
                (Some(shared_rom), ArmExecutionMode::Arm) => Some(&shared_rom.arm_rom),
                (Some(shared_rom), ArmExecutionMode::Thumb) => Some(&shared_rom.thumb_rom),
                (None, _) => None,
            };

            let shared_rom_page_counters = if shared_lane.is_some() {
                Some(&mut self.shared_rom_decode_page_counters)
            } else {
                None
            };
            return decode_lane.cached_decoded_instruction(cartridge_local_address, shared_lane, shared_rom_page_counters, |local_address| {
                memory_map.load_common_visible_rom_opcode_bits_for_local_address(local_address, access_width)
            });
        }

        if let Some(ewram_local_address) = ewram_local_address(instruction_address) {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_ewram,
                ArmExecutionMode::Thumb => &mut self.thumb_ewram,
            };

            return decode_lane.cached_decoded_instruction(ewram_local_address, None, None, |local_address| {
                memory_map.load_common_mapped_opcode_bits(GBA_EWRAM_START_ADDRESS + local_address, access_width)
            });
        }

        if let Some(iwram_local_address) = iwram_local_address(instruction_address) {
            let decode_lane = match execution_mode {
                ArmExecutionMode::Arm => &mut self.arm_iwram,
                ArmExecutionMode::Thumb => &mut self.thumb_iwram,
            };

            return decode_lane.cached_decoded_instruction(iwram_local_address, None, None, |local_address| {
                memory_map.load_common_mapped_opcode_bits(GBA_IWRAM_START_ADDRESS + local_address, access_width)
            });
        }

        Ok(None)
    }

    fn reserve_work_ram_lane_slot_capacity(&mut self) {
        self.thumb_iwram
            .reserve_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT);
        self.arm_iwram
            .reserve_slot_capacity_for_byte_len(GBA_IWRAM_BYTE_COUNT);
        self.thumb_ewram
            .reserve_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT);
        self.arm_ewram
            .reserve_slot_capacity_for_byte_len(GBA_EWRAM_BYTE_COUNT);
    }
}

fn reserve_vec_min_capacity<T>(
    values: &mut Vec<T>,
    min_capacity: usize,
) {
    if values.capacity() < min_capacity {
        values.reserve(min_capacity - values.capacity());
    }
}

impl GbaMachine {
    pub fn set_shared_arm7tdmi_rom_decode_cache(
        &mut self,
        shared_rom: Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
    ) {
        self.arm7tdmi_decode_cache
            .set_shared_rom_decode_cache(shared_rom);
    }

    pub(super) fn reset_arm7tdmi_rom_decode_cache(&mut self) {
        self.arm7tdmi_decode_cache.reset_rom_lanes();
    }

    pub(super) fn reset_arm7tdmi_rom_decode_runtime_state_preserving_shared_cache(&mut self) {
        self.arm7tdmi_decode_cache
            .reset_rom_lanes_preserving_shared_cache();
    }

    pub(super) fn cached_arm7tdmi_decoded_instruction_for_execution_address(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<CachedDecodedInstruction>, DolrusError> {
        let rom_lookup = self
            .memory_map
            .common_visible_rom_local_address(instruction_address)
            .is_some();
        let cached_decoded_instruction = self
            .arm7tdmi_decode_cache
            .cached_decoded_instruction_for_execution_address(&mut self.memory_map, instruction_address, execution_mode)?;
        self.arm7tdmi_performance_counters
            .record_decode_cache_lookup(cached_decoded_instruction.is_some(), rom_lookup);
        Ok(cached_decoded_instruction)
    }
}

const fn ewram_local_address(address: u32) -> Option<u32> {
    if ((address >> 24) & 0xF) != (GBA_EWRAM_START_ADDRESS >> 24) {
        return None;
    }

    Some(address.wrapping_sub(GBA_EWRAM_START_ADDRESS) % GBA_EWRAM_BYTE_COUNT)
}

const fn iwram_local_address(address: u32) -> Option<u32> {
    if ((address >> 24) & 0xF) != (GBA_IWRAM_START_ADDRESS >> 24) {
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

const fn writes_program_counter_candidate(
    execution_mode: ArmExecutionMode,
    raw_opcode_bits: u32,
    handler_kind: DecodedHandlerKind,
) -> bool {
    match handler_kind {
        DecodedHandlerKind::ArmBranch => true,
        DecodedHandlerKind::ArmProgramStatusTransfer => false,
        DecodedHandlerKind::ArmSingleDataSwap => false,
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer | DecodedHandlerKind::ArmSingleDataTransfer => arm_opcode_loads_program_counter(raw_opcode_bits),
        DecodedHandlerKind::ArmMultiply => false,
        DecodedHandlerKind::ArmBlockDataTransfer => arm_block_transfer_loads_program_counter(raw_opcode_bits),
        DecodedHandlerKind::ArmException => true,
        DecodedHandlerKind::ArmDataProcessingRegister | DecodedHandlerKind::ArmDataProcessingImmediate => {
            arm_opcode_destination_register_index(raw_opcode_bits) == 15
        }
        DecodedHandlerKind::ThumbDataProcessing => false,
        DecodedHandlerKind::ThumbRegisterOperation => thumb_register_operation_writes_program_counter(raw_opcode_bits as u16),
        DecodedHandlerKind::ThumbLoadStore => false,
        DecodedHandlerKind::ThumbAddressOperation => false,
        DecodedHandlerKind::ThumbBlockDataTransfer => thumb_block_transfer_loads_program_counter(raw_opcode_bits as u16),
        DecodedHandlerKind::ThumbBranch => true,
        DecodedHandlerKind::ThumbException => true,
        DecodedHandlerKind::Unknown => {
            let _ = execution_mode;
            true
        }
    }
}

const fn control_transfer_candidate(
    execution_mode: ArmExecutionMode,
    raw_opcode_bits: u32,
    handler_kind: DecodedHandlerKind,
) -> bool {
    if matches!(
        handler_kind,
        DecodedHandlerKind::ArmBranch | DecodedHandlerKind::ArmException | DecodedHandlerKind::ThumbBranch | DecodedHandlerKind::ThumbException
    ) {
        return true;
    }

    writes_program_counter_candidate(execution_mode, raw_opcode_bits, handler_kind)
}

const fn hle_software_interrupt_candidate(
    execution_mode: ArmExecutionMode,
    raw_opcode_bits: u32,
) -> bool {
    match execution_mode {
        ArmExecutionMode::Arm => GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(raw_opcode_bits).is_some(),
        ArmExecutionMode::Thumb => GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(raw_opcode_bits as u16).is_some(),
    }
}

const fn slow_path_required(handler_kind: DecodedHandlerKind) -> bool {
    matches!(handler_kind, DecodedHandlerKind::Unknown)
}

fn read_only_memory_runtime_proof_candidate(
    execution_mode: ArmExecutionMode,
    raw_opcode_bits: u32,
    handler_kind: DecodedHandlerKind,
) -> bool {
    match (execution_mode, handler_kind) {
        (ArmExecutionMode::Arm, DecodedHandlerKind::ArmHalfwordSignedDataTransfer) => arm_opcode_is_load(raw_opcode_bits),
        (ArmExecutionMode::Arm, DecodedHandlerKind::ArmBlockDataTransfer) => arm_opcode_is_load(raw_opcode_bits),
        (ArmExecutionMode::Arm, DecodedHandlerKind::ArmSingleDataTransfer) => arm_single_data_transfer_opcode_is_load(raw_opcode_bits),
        (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbBlockDataTransfer) => thumb_block_transfer_opcode_is_load(raw_opcode_bits as u16),
        (ArmExecutionMode::Thumb, DecodedHandlerKind::ThumbLoadStore) => thumb_load_store_opcode_is_load(raw_opcode_bits as u16),
        _ => false,
    }
}

fn arm_single_data_transfer_opcode_is_load(raw_opcode_bits: u32) -> bool {
    matches!(
        decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits),
        Some(Arm7tdmiArmSingleDataTransferOpcode::Load { .. })
    )
}

fn thumb_load_store_opcode_is_load(raw_opcode_bits: u16) -> bool {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => true,
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. } | Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) => {
            thumb_load_store_operation_is_load(operation)
        }
        None => false,
    }
}

const fn thumb_load_store_operation_is_load(operation: Arm7tdmiThumbLoadStoreOperation) -> bool {
    matches!(
        operation,
        Arm7tdmiThumbLoadStoreOperation::LoadWord
            | Arm7tdmiThumbLoadStoreOperation::LoadByte
            | Arm7tdmiThumbLoadStoreOperation::LoadHalfword
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte
            | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
    )
}

const fn arm_opcode_is_load(raw_opcode_bits: u32) -> bool {
    raw_opcode_bits & (1 << 20) != 0
}

const fn thumb_block_transfer_opcode_is_load(raw_opcode_bits: u16) -> bool {
    raw_opcode_bits & (1 << 11) != 0
}

const fn arm_opcode_destination_register_index(raw_opcode_bits: u32) -> u32 {
    (raw_opcode_bits >> 12) & 0xF
}

const fn arm_opcode_loads_program_counter(raw_opcode_bits: u32) -> bool {
    arm_opcode_is_load(raw_opcode_bits) && arm_opcode_destination_register_index(raw_opcode_bits) == 15
}

const fn arm_block_transfer_loads_program_counter(raw_opcode_bits: u32) -> bool {
    let register_list = raw_opcode_bits as u16;
    arm_opcode_is_load(raw_opcode_bits) && (register_list == 0 || register_list & (1 << 15) != 0)
}

const fn thumb_block_transfer_loads_program_counter(raw_opcode_bits: u16) -> bool {
    if !thumb_block_transfer_opcode_is_load(raw_opcode_bits) {
        return false;
    }
    if raw_opcode_bits & 0xFE00 == 0xBC00 {
        return raw_opcode_bits & 0x0100 != 0;
    }

    raw_opcode_bits & 0x00FF == 0
}

const fn thumb_register_operation_writes_program_counter(raw_opcode_bits: u16) -> bool {
    if raw_opcode_bits & 0xFC00 != 0x4400 {
        return false;
    }

    let high_register_operation = ((raw_opcode_bits >> 8) & 0x3) as u8;
    let destination_register_index = ((raw_opcode_bits & 0x0007) | if raw_opcode_bits & (1 << 7) == 0 { 0 } else { 8 }) as usize;
    match high_register_operation {
        0 | 2 => destination_register_index == 15,
        3 => true,
        _ => false,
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
    use emulation_arm_arm7tdmi::{Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiThumbBlockDataTransferOpcode};
    use emulation_arm_core::ArmExecutionMode;
    use std::sync::Arc;

    use super::{
        Arm7tdmiSharedDecodePage, Arm7tdmiSharedRomDecodeLane, Arm7tdmiSharedRomDecodePageAccess, DecodedHandlerKind, DecodedMemoryKind, DecodedTimingKind,
        GBA_ARM7TDMI_INITIAL_ROM_DECODE_RESERVE_BYTE_COUNT, GBA_EWRAM_BYTE_COUNT, GBA_IWRAM_BYTE_COUNT, GbaMachine, GbaMachineArm7tdmiSharedRomDecodeCache,
    };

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

    fn empty_shared_decode_page() -> Arc<Arm7tdmiSharedDecodePage> {
        Arc::new(Arm7tdmiSharedDecodePage {
            raw_opcode_bits: Box::new([]),
            handler_kinds: Box::new([]),
            flags: Box::new([]),
            timing_kinds: Box::new([]),
            memory_kinds: Box::new([]),
            arm_block_data_transfer_opcodes: Box::new([]),
            thumb_block_data_transfer_opcodes: Box::new([]),
        })
    }

    #[test]
    fn shared_rom_decode_lane_reuses_page_without_rebuilding_after_publish() {
        let shared_rom_decode_lane = Arm7tdmiSharedRomDecodeLane::new();
        let mut build_count = 0;

        let first_access = shared_rom_decode_lane
            .get_or_build_page(0, || {
                build_count += 1;
                Ok(empty_shared_decode_page())
            })
            .unwrap();
        let second_access = shared_rom_decode_lane
            .get_or_build_page(0, || {
                build_count += 1;
                Ok(empty_shared_decode_page())
            })
            .unwrap();

        assert!(matches!(first_access, Some(Arm7tdmiSharedRomDecodePageAccess::Published)));
        assert!(matches!(second_access, Some(Arm7tdmiSharedRomDecodePageAccess::Hit(_))));
        assert_eq!(build_count, 1);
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
    fn shared_common_visible_rom_decode_cache_reuses_pages_across_machines() {
        let shared_rom_decode_cache = Arc::new(GbaMachineArm7tdmiSharedRomDecodeCache::new());
        let rom_bytes = build_test_cartridge_rom_with_entry_word(0x5678_1234);
        let mut first_machine = GbaMachine::new().unwrap();
        let mut second_machine = GbaMachine::new().unwrap();
        first_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        second_machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        first_machine.set_shared_arm7tdmi_rom_decode_cache(Arc::clone(&shared_rom_decode_cache));
        second_machine.set_shared_arm7tdmi_rom_decode_cache(Arc::clone(&shared_rom_decode_cache));
        first_machine.set_arm7tdmi_performance_counters_enabled(true);
        second_machine.set_arm7tdmi_performance_counters_enabled(true);

        let first_thumb_opcode = first_machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        let second_thumb_opcode = second_machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();

        assert_eq!(first_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1234));
        assert_eq!(second_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1234));
        assert_eq!(shared_rom_decode_cache.thumb_rom.cached_page_count(), 1);
        assert_eq!(
            first_machine
                .arm7tdmi_performance_counters()
                .shared_rom_decode_page_publish_count(),
            1
        );
        assert_eq!(
            first_machine
                .arm7tdmi_performance_counters()
                .shared_rom_decode_page_hit_count(),
            0
        );
        assert_eq!(
            second_machine
                .arm7tdmi_performance_counters()
                .shared_rom_decode_page_publish_count(),
            0
        );
        assert_eq!(
            second_machine
                .arm7tdmi_performance_counters()
                .shared_rom_decode_page_hit_count(),
            1
        );
    }

    #[test]
    fn cartridge_reload_clears_shared_common_visible_rom_decode_cache() {
        let shared_rom_decode_cache = Arc::new(GbaMachineArm7tdmiSharedRomDecodeCache::new());
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_entry_word(0x5678_1234))
            .unwrap();
        machine.set_shared_arm7tdmi_rom_decode_cache(Arc::clone(&shared_rom_decode_cache));

        let first_thumb_opcode = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();
        assert_eq!(first_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_1234));
        assert_eq!(shared_rom_decode_cache.thumb_rom.cached_page_count(), 1);

        machine
            .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_entry_word(0x90EF_ABCD))
            .unwrap();
        let second_thumb_opcode = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Thumb)
            .unwrap();

        assert_eq!(second_thumb_opcode.map(|instruction| instruction.raw_opcode_bits), Some(0x0000_ABCD));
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
        assert!(arm_instruction.flags.writes_program_counter_candidate());
        assert!(arm_instruction.flags.control_transfer_candidate());
        assert!(!arm_instruction.flags.hle_software_interrupt_candidate());
        assert_eq!(arm_instruction.timing_kind, DecodedTimingKind::BranchOrControlTransfer);
        assert_eq!(arm_instruction.memory_kind, DecodedMemoryKind::RegisterOnly);
        assert_eq!(thumb_instruction.handler_kind, DecodedHandlerKind::ThumbBlockDataTransfer);
        assert!(thumb_instruction.flags.is_block_data_transfer());
        assert!(!thumb_instruction.flags.writes_program_counter_candidate());
        assert!(!thumb_instruction.flags.control_transfer_candidate());
        assert_eq!(thumb_instruction.timing_kind, DecodedTimingKind::BlockMemoryAccess);
        assert_eq!(thumb_instruction.memory_kind, DecodedMemoryKind::BlockMemoryAccess);
        assert_eq!(
            thumb_instruction
                .thumb_block_data_transfer_opcode
                .decoded_opcode()
                .map(|decoded_opcode| decoded_opcode.opcode()),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: 13,
                register_list: 0x4000,
                increment_address: false,
                pre_index: true,
            })
        );
        let decoded_thumb_transfer = thumb_instruction
            .thumb_block_data_transfer_opcode
            .decoded_opcode()
            .unwrap();
        assert_eq!(decoded_thumb_transfer.transferred_bytes(), 4);
        assert_eq!(
            decoded_thumb_transfer
                .register_walk_plan()
                .packed_register_indices(),
            14
        );
        assert_eq!(decoded_thumb_transfer.register_walk_plan().register_count(), 1);
        assert!(!decoded_thumb_transfer.loads_program_counter());
        assert!(!decoded_thumb_transfer.load_skips_base_writeback());
        assert_eq!(
            thumb_instruction
                .thumb_block_data_transfer_opcode
                .timing_correction(),
            Some((false, 1))
        );
    }

    #[test]
    fn cached_common_visible_rom_decoded_instruction_stores_arm_block_transfer_timing_correction() {
        let mut machine = GbaMachine::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_entry_word(0xE8B0_8006);
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let arm_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();

        assert_eq!(arm_instruction.handler_kind, DecodedHandlerKind::ArmBlockDataTransfer);
        assert!(arm_instruction.flags.is_block_data_transfer());
        assert_eq!(arm_instruction.timing_kind, DecodedTimingKind::BlockMemoryAccess);
        assert_eq!(arm_instruction.memory_kind, DecodedMemoryKind::BlockMemoryAccess);
        let decoded_arm_transfer = arm_instruction
            .arm_block_data_transfer_opcode
            .decoded_opcode()
            .unwrap();
        assert_eq!(
            decoded_arm_transfer.opcode(),
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0x8006,
                increment_address: true,
                pre_index: false,
                special_register_bank: false,
                writeback: true,
            }
        );
        assert_eq!(decoded_arm_transfer.transferred_bytes(), 12);
        assert_eq!(
            decoded_arm_transfer
                .register_walk_plan()
                .packed_register_indices(),
            0xF21
        );
        assert_eq!(decoded_arm_transfer.register_walk_plan().register_count(), 3);
        assert_eq!(decoded_arm_transfer.register_walk_plan().first_register_index(), 1);
        assert_eq!(decoded_arm_transfer.register_walk_plan().last_register_index(), 15);
        assert!(decoded_arm_transfer.loads_program_counter());
        assert!(!decoded_arm_transfer.load_skips_base_writeback());
        assert_eq!(
            arm_instruction
                .arm_block_data_transfer_opcode
                .timing_correction(),
            Some((true, 3))
        );
    }

    #[test]
    fn cached_common_visible_rom_decoded_instruction_marks_hle_and_program_counter_candidates() {
        let mut machine = GbaMachine::new().unwrap();
        let mut rom_bytes = build_test_cartridge_rom_with_entry_word(0xEF00_0001);
        rom_bytes[0x0004..0x0008].copy_from_slice(&0x0000_46C7u32.to_le_bytes());
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let arm_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0000, ArmExecutionMode::Arm)
            .unwrap()
            .unwrap();
        let thumb_instruction = machine
            .cached_arm7tdmi_decoded_instruction_for_execution_address(0x0800_0004, ArmExecutionMode::Thumb)
            .unwrap()
            .unwrap();

        assert_eq!(arm_instruction.handler_kind, DecodedHandlerKind::ArmException);
        assert!(arm_instruction.flags.writes_program_counter_candidate());
        assert!(arm_instruction.flags.control_transfer_candidate());
        assert!(arm_instruction.flags.hle_software_interrupt_candidate());
        assert_eq!(arm_instruction.timing_kind, DecodedTimingKind::Exception);
        assert_eq!(arm_instruction.memory_kind, DecodedMemoryKind::RegisterOnly);

        assert_eq!(thumb_instruction.handler_kind, DecodedHandlerKind::ThumbRegisterOperation);
        assert!(thumb_instruction.flags.writes_program_counter_candidate());
        assert!(thumb_instruction.flags.control_transfer_candidate());
        assert!(!thumb_instruction.flags.hle_software_interrupt_candidate());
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
    fn work_ram_decode_lanes_reserve_full_slot_capacity_up_front() {
        let machine = GbaMachine::new().unwrap();

        assert!(
            machine
                .arm7tdmi_decode_cache
                .thumb_iwram
                .raw_opcode_bits
                .capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .thumb_iwram
                    .slot_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
        );
        assert!(
            machine
                .arm7tdmi_decode_cache
                .arm_iwram
                .raw_opcode_bits
                .capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .arm_iwram
                    .slot_count_for_byte_len(GBA_IWRAM_BYTE_COUNT)
        );
        assert!(
            machine
                .arm7tdmi_decode_cache
                .thumb_ewram
                .raw_opcode_bits
                .capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .thumb_ewram
                    .slot_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
        );
        assert!(
            machine
                .arm7tdmi_decode_cache
                .arm_ewram
                .raw_opcode_bits
                .capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .arm_ewram
                    .slot_count_for_byte_len(GBA_EWRAM_BYTE_COUNT)
        );
    }

    #[test]
    fn cartridge_load_reserves_bounded_rom_decode_slot_capacity() {
        let mut machine = GbaMachine::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_entry_word(0xEA00_0001);
        machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let reserved_byte_count = (rom_bytes.len() as u32).min(GBA_ARM7TDMI_INITIAL_ROM_DECODE_RESERVE_BYTE_COUNT);
        assert!(
            machine
                .arm7tdmi_decode_cache
                .thumb_rom
                .raw_opcode_bits
                .capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .thumb_rom
                    .slot_count_for_byte_len(reserved_byte_count)
        );
        assert!(
            machine.arm7tdmi_decode_cache.arm_rom.raw_opcode_bits.capacity()
                >= machine
                    .arm7tdmi_decode_cache
                    .arm_rom
                    .slot_count_for_byte_len(reserved_byte_count)
        );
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
            .with_arm7tdmi_memory(|memory| {
                memory.store_word_value(0x1300_0000, 0xE1A0_0000)?;
                memory.store_halfword_value(0x1200_00C0, 0x46C0)
            })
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
        assert_eq!(updated_ewram_thumb_instruction.raw_opcode_bits, 0x0000_46C0);
    }
}
