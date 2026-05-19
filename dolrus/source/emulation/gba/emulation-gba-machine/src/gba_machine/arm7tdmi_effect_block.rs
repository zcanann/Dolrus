use common_types::{Arena, ArenaHandle, ScratchVec};
use emulation_arm_core::ArmExecutionMode;
use emulation_arm_interpreter::{
    ArmDataProcessingImmediateEffect, ArmDataProcessingRegisterEffect, ThumbAddressOperationEffect, ThumbDataProcessingEffect, ThumbRegisterOperationEffect,
};
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlan, EffectGraphMemoryEffectLayout, EffectGraphPreparedEntryKey, EffectGraphPreparedExitContract,
    EffectGraphPreparedMemoryEntryContract, EffectGraphPreparedMemoryEntryKind, EffectGraphPreparedRegisterEntryContract, EffectInstructionSet,
};
use std::sync::Arc;

use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;

pub(super) const GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION: u32 = 0;
const GBA_ARM7TDMI_STATIC_ROM_BASE_ADDRESS: u32 = 0x0800_0000;
const GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT: usize = 4096;
pub(super) const GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT: usize = GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT / 2;
const GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_KIND_SHIFT: u16 = 14;
const GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_OP_COUNT_MASK: u16 = 0x3FFF;
const GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD: u8 = 8;
pub(super) const GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT: usize = 64;
pub const GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT: usize = GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT;

type GbaMachineArm7tdmiPreparedMemoryEntryPage = Box<[u16; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;
type GbaMachineArm7tdmiExecutionBlockHandlePage = Box<[ArenaHandle; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;
type GbaMachineArm7tdmiPreparedPayloadHandlePage = Box<[ArenaHandle; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;
type GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage = Box<[u8; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;
type GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage = Box<[u16; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;
type GbaMachineArm7tdmiPreparedEntryPageSlot = (usize, usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiStaticPreparedImageIdentity {
    executable_region_generation: u32,
    visible_rom_byte_count: usize,
    visible_rom_fingerprint: [u64; 4],
}

impl GbaMachineArm7tdmiStaticPreparedImageIdentity {
    pub fn from_visible_rom_bytes(visible_rom_bytes: &[u8]) -> Self {
        Self {
            executable_region_generation: GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION,
            visible_rom_byte_count: visible_rom_bytes.len(),
            visible_rom_fingerprint: static_prepared_image_visible_rom_fingerprint(visible_rom_bytes),
        }
    }

    pub const fn executable_region_generation(self) -> u32 {
        self.executable_region_generation
    }

    pub const fn visible_rom_byte_count(self) -> usize {
        self.visible_rom_byte_count
    }

    pub const fn visible_rom_fingerprint(self) -> [u64; 4] {
        self.visible_rom_fingerprint
    }
}

fn static_prepared_image_visible_rom_fingerprint(visible_rom_bytes: &[u8]) -> [u64; 4] {
    let mut fingerprint = [
        0xcbf2_9ce4_8422_2325,
        0x9ae1_6a3b_2f90_404f,
        0xc3a5_c85c_97cb_3127,
        0xb492_b66f_be98_f273,
    ];
    for (byte_index, byte) in visible_rom_bytes.iter().copied().enumerate() {
        let rotated_byte = u64::from(byte).rotate_left((byte_index & 63) as u32);
        fingerprint[0] = (fingerprint[0] ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        fingerprint[1] = (fingerprint[1] ^ rotated_byte)
            .rotate_left(7)
            .wrapping_mul(0x9e37_79b1_85eb_ca87);
        fingerprint[2] = fingerprint[2]
            .wrapping_add(rotated_byte ^ byte_index as u64)
            .rotate_left(17)
            .wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
        fingerprint[3] ^= fingerprint[0]
            .wrapping_add(fingerprint[1])
            .wrapping_add(fingerprint[2])
            .wrapping_add(byte_index as u64);
        fingerprint[3] = fingerprint[3]
            .rotate_left(31)
            .wrapping_mul(0x1656_67b1_9e37_79f9);
    }
    fingerprint
}

fn new_prepared_handle_page() -> GbaMachineArm7tdmiPreparedPayloadHandlePage {
    Box::new([ArenaHandle::dummy(); GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT])
}

fn new_prepared_memory_entry_page() -> GbaMachineArm7tdmiPreparedMemoryEntryPage {
    Box::new([0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT])
}

fn new_prepared_static_runtime_reject_page() -> GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage {
    Box::new([0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT])
}

fn new_prepared_static_success_min_cycle_page() -> GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage {
    Box::new([0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT])
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockKey {
    prepared_entry_key: EffectGraphPreparedEntryKey,
}

impl GbaMachineArm7tdmiExecutableEffectBlockKey {
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        executable_region_generation: u32,
    ) -> Self {
        Self {
            prepared_entry_key: EffectGraphPreparedEntryKey::new(
                instruction_address as u64,
                effect_instruction_set_for_execution_mode(execution_mode),
                executable_region_generation as u64,
            ),
        }
    }

    pub(super) const fn for_static_region(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self::new(instruction_address, execution_mode, GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiExecutableEffectBlockKind {
    DirectMemoryPlan,
    RegisterTape,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPreparedRegisterEntryImport {
    execution_mode: ArmExecutionMode,
    contract: EffectGraphPreparedRegisterEntryContract,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPreparedBlockMemoryEntryImport {
    execution_mode: ArmExecutionMode,
    contract: EffectGraphPreparedMemoryEntryContract,
}

impl Default for GbaMachineArm7tdmiPreparedRegisterEntryImport {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            contract: EffectGraphPreparedRegisterEntryContract::default(),
        }
    }
}

impl Default for GbaMachineArm7tdmiPreparedBlockMemoryEntryImport {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            contract: EffectGraphPreparedMemoryEntryContract::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedRegisterPayloadImport {
    entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
    payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport {
    entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
}

#[derive(Debug, Default)]
pub struct GbaMachineArm7tdmiPreparedPayloadImports {
    register_payload_imports: Box<[GbaMachineArm7tdmiPreparedRegisterPayloadImport]>,
    block_memory_payload_imports: Box<[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]>,
    register_unpaged_start: usize,
    block_memory_unpaged_start: usize,
    page_groups: Box<[GbaMachineArm7tdmiPreparedPayloadImportPageGroup]>,
    register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPreparedPayloadImportSummary {
    payload_import_batch_count: usize,
    run_count: usize,
    register_payload_count: usize,
    block_memory_payload_count: usize,
    arm_payload_count: usize,
    thumb_payload_count: usize,
    first_instruction_address: Option<u32>,
    last_instruction_address: Option<u32>,
    first_page_index: Option<usize>,
    last_page_index: Option<usize>,
    register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
}

#[derive(Debug, Default)]
pub struct GbaMachineArm7tdmiPreparedPayloadImportBatchGroup {
    payload_import_batches: Vec<GbaMachineArm7tdmiPreparedPayloadImports>,
    payload_build_shard_count: usize,
    page_group_count: usize,
    summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
    execution_mode: ArmExecutionMode,
    page_index: usize,
    register_payload_start: usize,
    register_payload_count: usize,
    block_memory_payload_start: usize,
    block_memory_payload_count: usize,
}

#[derive(Debug, Default)]
#[cfg(test)]
pub(super) struct GbaMachineArm7tdmiStagedPreparedPayloadImports {
    register_payload_imports: Box<[GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport]>,
    block_memory_payload_imports: Box<[GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport]>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
    payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    import_key: GbaMachineArm7tdmiStaticPreparedPayloadImportKey,
    execution_block_handle: ArenaHandle,
    payload_handle: ArenaHandle,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
    payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
    import_key: GbaMachineArm7tdmiStaticPreparedPayloadImportKey,
    execution_block_handle: ArenaHandle,
    selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    selected_memory_effect_layout: EffectGraphMemoryEffectLayout,
    selected_exit_contract: EffectGraphPreparedExitContract,
    direct_memory_payload_handle: ArenaHandle,
    memory_payload_handle: ArenaHandle,
    bulk_memory_plan_handle: ArenaHandle,
}

#[derive(Debug, Default)]
struct GbaMachineArm7tdmiPreparedPayloadImportStaging {
    register_payload_imports: ScratchVec<GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport>,
    block_memory_payload_imports: ScratchVec<GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport>,
    page_groups: ScratchVec<GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup {
    execution_mode: ArmExecutionMode,
    page_index: usize,
    register_payload_start: usize,
    register_payload_count: usize,
    block_memory_payload_start: usize,
    block_memory_payload_count: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
    instruction_address: u32,
    execution_mode_rank: u8,
    payload_kind_rank: u8,
}

pub(super) struct GbaMachineArm7tdmiPreparedPayloadImportBuilder {
    register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
    block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
}

#[derive(Default)]
struct GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<T> {
    arm: GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T>,
    thumb: GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T>,
}

#[derive(Default)]
struct GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T> {
    slot_buckets: Vec<Vec<T>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedPayloadImportShardLayout {
    Page { execution_mode: ArmExecutionMode, page_index: usize },
    Unpaged { execution_mode: ArmExecutionMode },
}

impl GbaMachineArm7tdmiPreparedPayloadImports {
    fn from_payload_import_vectors(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        mut block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
    ) -> Self {
        block_memory_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        let (register_payload_imports, register_unpaged_start, register_page_reserve) =
            order_static_prepared_register_payload_imports(register_payload_imports);
        let (block_memory_payload_imports, block_memory_unpaged_start, block_memory_page_reserve) =
            order_static_prepared_block_memory_payload_imports(block_memory_payload_imports);

        let page_groups = collect_static_prepared_payload_import_page_groups(&register_payload_imports, &block_memory_payload_imports);

        let mut payload_imports = Self {
            register_payload_imports: register_payload_imports.into_boxed_slice(),
            block_memory_payload_imports: block_memory_payload_imports.into_boxed_slice(),
            register_unpaged_start,
            block_memory_unpaged_start,
            page_groups: page_groups.into_boxed_slice(),
            register_page_reserve,
            block_memory_page_reserve,
            summary: GbaMachineArm7tdmiPreparedPayloadImportSummary::default(),
        };
        payload_imports.summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::from_payload_imports(&payload_imports);
        payload_imports
    }

    fn from_ordered_shard_payload_import_vectors(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        mut block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
        layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
    ) -> Self {
        block_memory_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        let (register_unpaged_start, block_memory_unpaged_start, register_page_reserve, block_memory_page_reserve, page_groups) = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => (0, 0, Default::default(), Default::default(), Vec::new()),
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { execution_mode, page_index } => {
                let register_page_reserve = page_reserve_for_payload_import_page(execution_mode, page_index, !register_payload_imports.is_empty());
                let block_memory_page_reserve = page_reserve_for_payload_import_page(execution_mode, page_index, !block_memory_payload_imports.is_empty());
                let page_groups = vec![GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
                    execution_mode,
                    page_index,
                    register_payload_start: 0,
                    register_payload_count: register_payload_imports.len(),
                    block_memory_payload_start: 0,
                    block_memory_payload_count: block_memory_payload_imports.len(),
                }];
                (
                    register_payload_imports.len(),
                    block_memory_payload_imports.len(),
                    register_page_reserve,
                    block_memory_page_reserve,
                    page_groups,
                )
            }
        };

        let mut payload_imports = Self {
            register_payload_imports: register_payload_imports.into_boxed_slice(),
            block_memory_payload_imports: block_memory_payload_imports.into_boxed_slice(),
            register_unpaged_start,
            block_memory_unpaged_start,
            page_groups: page_groups.into_boxed_slice(),
            register_page_reserve,
            block_memory_page_reserve,
            summary: GbaMachineArm7tdmiPreparedPayloadImportSummary::default(),
        };
        payload_imports.summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::from_payload_imports(&payload_imports);
        payload_imports
    }

    #[cfg(test)]
    pub(super) fn new(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
    ) -> Self {
        Self::from_payload_import_vectors(register_payload_imports, block_memory_payload_imports)
    }

    pub fn payload_count(&self) -> usize {
        self.register_payload_imports
            .len()
            .saturating_add(self.block_memory_payload_imports.len())
    }

    pub fn is_empty(&self) -> bool {
        self.payload_count() == 0
    }

    #[cfg(test)]
    pub(super) fn page_group_count(&self) -> usize {
        self.page_groups.len()
    }

    fn register_payload_imports_for_page_group(
        &self,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
    ) -> &[GbaMachineArm7tdmiPreparedRegisterPayloadImport] {
        let start = page_group.register_payload_start;
        let end = start.saturating_add(page_group.register_payload_count);
        self.register_payload_imports
            .get(start..end)
            .unwrap_or_default()
    }

    fn block_memory_payload_imports_for_page_group(
        &self,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
    ) -> &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport] {
        let start = page_group.block_memory_payload_start;
        let end = start.saturating_add(page_group.block_memory_payload_count);
        self.block_memory_payload_imports
            .get(start..end)
            .unwrap_or_default()
    }

    fn unpaged_register_payload_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterPayloadImport] {
        &self.register_payload_imports[self.register_unpaged_start..]
    }

    fn unpaged_block_memory_payload_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport] {
        &self.block_memory_payload_imports[self.block_memory_unpaged_start..]
    }

    fn payload_range_summary(&self) -> GbaMachineArm7tdmiPreparedPayloadImportSummary {
        let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
        for payload_import in self.register_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            summary.observe_entry(entry_import.instruction_address(), entry_import.execution_mode(), payload_import.page_slot());
        }
        for payload_import in self.block_memory_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            summary.observe_entry(entry_import.instruction_address(), entry_import.execution_mode(), payload_import.page_slot());
        }
        summary
    }

    pub const fn summary(&self) -> GbaMachineArm7tdmiPreparedPayloadImportSummary {
        self.summary
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportSummary {
    fn from_payload_imports(payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports) -> Self {
        if payload_imports.is_empty() {
            return Self::default();
        }
        Self {
            payload_import_batch_count: 1,
            run_count: payload_imports.payload_count(),
            register_payload_count: payload_imports.register_payload_imports.len(),
            block_memory_payload_count: payload_imports.block_memory_payload_imports.len(),
            register_page_reserve: payload_imports.register_page_reserve,
            block_memory_page_reserve: payload_imports.block_memory_page_reserve,
            ..payload_imports.payload_range_summary()
        }
    }

    pub const fn payload_import_batch_count(self) -> usize {
        self.payload_import_batch_count
    }

    pub const fn run_count(self) -> usize {
        self.run_count
    }

    pub const fn register_payload_count(self) -> usize {
        self.register_payload_count
    }

    pub const fn block_memory_payload_count(self) -> usize {
        self.block_memory_payload_count
    }

    pub const fn arm_payload_count(self) -> usize {
        self.arm_payload_count
    }

    pub const fn thumb_payload_count(self) -> usize {
        self.thumb_payload_count
    }

    pub const fn first_instruction_address(self) -> Option<u32> {
        self.first_instruction_address
    }

    pub const fn last_instruction_address(self) -> Option<u32> {
        self.last_instruction_address
    }

    pub const fn first_page_index(self) -> Option<usize> {
        self.first_page_index
    }

    pub const fn last_page_index(self) -> Option<usize> {
        self.last_page_index
    }

    pub const fn is_empty(self) -> bool {
        self.payload_import_batch_count == 0
    }

    pub fn merge(
        &mut self,
        other: Self,
    ) {
        self.payload_import_batch_count = self
            .payload_import_batch_count
            .saturating_add(other.payload_import_batch_count);
        self.run_count = self.run_count.saturating_add(other.run_count);
        self.register_payload_count = self
            .register_payload_count
            .saturating_add(other.register_payload_count);
        self.block_memory_payload_count = self
            .block_memory_payload_count
            .saturating_add(other.block_memory_payload_count);
        self.arm_payload_count = self.arm_payload_count.saturating_add(other.arm_payload_count);
        self.thumb_payload_count = self
            .thumb_payload_count
            .saturating_add(other.thumb_payload_count);
        self.merge_instruction_address_range(other);
        self.merge_page_range(other);
        self.register_page_reserve.merge(other.register_page_reserve);
        self.block_memory_page_reserve
            .merge(other.block_memory_page_reserve);
    }

    fn observe_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
    ) {
        match execution_mode {
            ArmExecutionMode::Arm => self.arm_payload_count = self.arm_payload_count.saturating_add(1),
            ArmExecutionMode::Thumb => self.thumb_payload_count = self.thumb_payload_count.saturating_add(1),
        }
        self.first_instruction_address = Some(
            self.first_instruction_address
                .map(|first_instruction_address| first_instruction_address.min(instruction_address))
                .unwrap_or(instruction_address),
        );
        self.last_instruction_address = Some(
            self.last_instruction_address
                .map(|last_instruction_address| last_instruction_address.max(instruction_address))
                .unwrap_or(instruction_address),
        );
        let Some((page_index, _)) = page_slot else {
            return;
        };
        self.first_page_index = Some(
            self.first_page_index
                .map(|first_page_index| first_page_index.min(page_index))
                .unwrap_or(page_index),
        );
        self.last_page_index = Some(
            self.last_page_index
                .map(|last_page_index| last_page_index.max(page_index))
                .unwrap_or(page_index),
        );
    }

    fn merge_instruction_address_range(
        &mut self,
        other: Self,
    ) {
        if let Some(other_first_instruction_address) = other.first_instruction_address {
            self.first_instruction_address = Some(
                self.first_instruction_address
                    .map(|first_instruction_address| first_instruction_address.min(other_first_instruction_address))
                    .unwrap_or(other_first_instruction_address),
            );
        }
        if let Some(other_last_instruction_address) = other.last_instruction_address {
            self.last_instruction_address = Some(
                self.last_instruction_address
                    .map(|last_instruction_address| last_instruction_address.max(other_last_instruction_address))
                    .unwrap_or(other_last_instruction_address),
            );
        }
    }

    fn merge_page_range(
        &mut self,
        other: Self,
    ) {
        if let Some(other_first_page_index) = other.first_page_index {
            self.first_page_index = Some(
                self.first_page_index
                    .map(|first_page_index| first_page_index.min(other_first_page_index))
                    .unwrap_or(other_first_page_index),
            );
        }
        if let Some(other_last_page_index) = other.last_page_index {
            self.last_page_index = Some(
                self.last_page_index
                    .map(|last_page_index| last_page_index.max(other_last_page_index))
                    .unwrap_or(other_last_page_index),
            );
        }
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportBatchGroup {
    pub fn new(
        payload_import_batches: Vec<GbaMachineArm7tdmiPreparedPayloadImports>,
        payload_build_shard_count: usize,
    ) -> Self {
        let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
        let mut page_group_count = 0usize;
        for payload_imports in &payload_import_batches {
            summary.merge(payload_imports.summary());
            page_group_count = page_group_count.saturating_add(payload_imports.page_groups.len());
        }
        Self {
            payload_import_batches,
            payload_build_shard_count,
            page_group_count,
            summary,
        }
    }

    pub fn payload_import_batches(&self) -> &[GbaMachineArm7tdmiPreparedPayloadImports] {
        &self.payload_import_batches
    }

    pub const fn payload_build_shard_count(&self) -> usize {
        self.payload_build_shard_count
    }

    pub const fn summary(&self) -> GbaMachineArm7tdmiPreparedPayloadImportSummary {
        self.summary
    }

    const fn page_group_count(&self) -> usize {
        self.page_group_count
    }
}

impl Default for GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            page_index: 0,
            register_payload_start: 0,
            register_payload_count: 0,
            block_memory_payload_start: 0,
            block_memory_payload_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
    const fn new(
        execution_mode: ArmExecutionMode,
        page_index: usize,
    ) -> Self {
        Self {
            execution_mode,
            page_index,
            register_payload_start: 0,
            register_payload_count: 0,
            block_memory_payload_start: 0,
            block_memory_payload_count: 0,
        }
    }

    const fn key(self) -> (usize, u8) {
        (self.page_index, prepared_payload_import_execution_mode_rank(self.execution_mode))
    }

    const fn has_register_payloads(self) -> bool {
        self.register_payload_count != 0
    }

    const fn has_block_memory_payloads(self) -> bool {
        self.block_memory_payload_count != 0
    }

    fn merge(
        &mut self,
        other: Self,
    ) {
        if other.register_payload_count != 0 {
            if self.register_payload_count == 0 {
                self.register_payload_start = other.register_payload_start;
            } else {
                self.register_payload_start = self.register_payload_start.min(other.register_payload_start);
            }
            self.register_payload_count = self
                .register_payload_count
                .saturating_add(other.register_payload_count);
        }
        if other.block_memory_payload_count != 0 {
            if self.block_memory_payload_count == 0 {
                self.block_memory_payload_start = other.block_memory_payload_start;
            } else {
                self.block_memory_payload_start = self
                    .block_memory_payload_start
                    .min(other.block_memory_payload_start);
            }
            self.block_memory_payload_count = self
                .block_memory_payload_count
                .saturating_add(other.block_memory_payload_count);
        }
    }
}

impl GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
    pub(super) const fn payload_import(self) -> GbaMachineArm7tdmiPreparedRegisterPayloadImport {
        self.payload_import
    }

    const fn import_key(self) -> GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
        self.import_key
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn payload_handle(self) -> ArenaHandle {
        self.payload_handle
    }
}

impl GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
    pub(super) const fn payload_import(self) -> GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport {
        self.payload_import
    }

    const fn import_key(self) -> GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
        self.import_key
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn selected_memory_entry(self) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        self.selected_memory_entry
    }

    pub(super) const fn selected_memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.selected_memory_effect_layout
    }

    pub(super) const fn selected_exit_contract(self) -> EffectGraphPreparedExitContract {
        self.selected_exit_contract
    }

    pub(super) const fn direct_memory_payload_handle(self) -> ArenaHandle {
        self.direct_memory_payload_handle
    }

    pub(super) const fn memory_payload_handle(self) -> ArenaHandle {
        self.memory_payload_handle
    }

    pub(super) const fn bulk_memory_plan_handle(self) -> ArenaHandle {
        self.bulk_memory_plan_handle
    }
}

impl Default for GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            page_index: 0,
            register_payload_start: 0,
            register_payload_count: 0,
            block_memory_payload_start: 0,
            block_memory_payload_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup {
    fn new(
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
        register_payload_start: usize,
        register_payload_count: usize,
        block_memory_payload_start: usize,
        block_memory_payload_count: usize,
    ) -> Self {
        Self {
            execution_mode: page_group.execution_mode,
            page_index: page_group.page_index,
            register_payload_start,
            register_payload_count,
            block_memory_payload_start,
            block_memory_payload_count,
        }
    }

    const fn register_payload_end(self) -> usize {
        self.register_payload_start
            .saturating_add(self.register_payload_count)
    }

    const fn block_memory_payload_end(self) -> usize {
        self.block_memory_payload_start
            .saturating_add(self.block_memory_payload_count)
    }
}

#[cfg(test)]
impl GbaMachineArm7tdmiStagedPreparedPayloadImports {
    fn new(
        register_payload_imports: Vec<GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport>,
        block_memory_payload_imports: Vec<GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport>,
    ) -> Self {
        Self {
            register_payload_imports: register_payload_imports.into_boxed_slice(),
            block_memory_payload_imports: block_memory_payload_imports.into_boxed_slice(),
        }
    }

    pub(super) fn register_payload_imports(&self) -> &[GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport] {
        &self.register_payload_imports
    }

    pub(super) fn block_memory_payload_imports(&self) -> &[GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport] {
        &self.block_memory_payload_imports
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportBuilder {
    pub(super) fn with_capacity(
        register_payload_count: usize,
        block_memory_payload_count: usize,
    ) -> Self {
        Self {
            register_payload_imports: Vec::with_capacity(register_payload_count),
            block_memory_payload_imports: Vec::with_capacity(block_memory_payload_count),
        }
    }

    pub(super) fn push_register_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    ) {
        self.register_payload_imports.push(payload_import);
    }

    pub(super) fn push_block_memory_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
    ) {
        if !payload_import.entry_import().has_valid_exit_contract() {
            return;
        }
        self.block_memory_payload_imports.push(payload_import);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.register_payload_imports.is_empty() && self.block_memory_payload_imports.is_empty()
    }

    pub(super) fn finish_if_non_empty(self) -> Option<GbaMachineArm7tdmiPreparedPayloadImports> {
        if self.is_empty() {
            return None;
        }

        Some(self.finish())
    }

    pub(super) fn finish_ordered_shard_if_non_empty(
        self,
        layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
    ) -> Option<GbaMachineArm7tdmiPreparedPayloadImports> {
        if self.is_empty() {
            return None;
        }

        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::from_ordered_shard_payload_import_vectors(
            self.register_payload_imports,
            self.block_memory_payload_imports,
            layout,
        );
        (!payload_imports.is_empty()).then_some(payload_imports)
    }

    pub(super) fn finish(self) -> GbaMachineArm7tdmiPreparedPayloadImports {
        GbaMachineArm7tdmiPreparedPayloadImports::from_payload_import_vectors(self.register_payload_imports, self.block_memory_payload_imports)
    }
}

impl<T> GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<T> {
    fn bucket_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm,
            ArmExecutionMode::Thumb => &mut self.thumb,
        }
    }

    fn append_into(
        self,
        imports: &mut Vec<T>,
    ) {
        self.arm.append_into(imports);
        self.thumb.append_into(imports);
    }
}

impl<T> GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T> {
    fn push(
        &mut self,
        slot_index: usize,
        payload_import: T,
    ) {
        if self.slot_buckets.len() <= slot_index {
            self.slot_buckets
                .resize_with(slot_index.saturating_add(1), Vec::new);
        }
        self.slot_buckets[slot_index].push(payload_import);
    }

    fn append_into(
        self,
        imports: &mut Vec<T>,
    ) {
        for mut slot_bucket in self.slot_buckets {
            imports.append(&mut slot_bucket);
        }
    }
}

impl GbaMachineArm7tdmiPreparedRegisterPayloadImport {
    pub(super) fn new(
        entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> Self {
        Self {
            entry_import,
            payload,
            page_slot: prepared_register_entry_page_slot(entry_import.instruction_address(), entry_import.execution_mode()),
        }
    }

    pub(super) const fn entry_import(self) -> GbaMachineArm7tdmiPreparedRegisterEntryImport {
        self.entry_import
    }

    pub(super) const fn payload(self) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        self.payload
    }

    pub(super) const fn page_slot(self) -> Option<GbaMachineArm7tdmiPreparedEntryPageSlot> {
        self.page_slot
    }
}

impl GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport {
    pub(super) fn new(
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> Self {
        Self {
            entry_import,
            direct_memory_payload,
            page_slot: prepared_register_entry_page_slot(entry_import.instruction_address(), entry_import.execution_mode()),
        }
    }

    pub(super) const fn entry_import(self) -> GbaMachineArm7tdmiPreparedBlockMemoryEntryImport {
        self.entry_import
    }

    pub(super) const fn direct_memory_payload(self) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        self.direct_memory_payload
    }

    pub(super) const fn page_slot(self) -> Option<GbaMachineArm7tdmiPreparedEntryPageSlot> {
        self.page_slot
    }
}

impl GbaMachineArm7tdmiPreparedBlockMemoryEntryImport {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> Self {
        Self::new_with_kind(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            op_count,
        )
    }

    pub const fn new_dense_memory(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> Self {
        Self::new_with_kind(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            op_count,
        )
    }

    pub const fn new_with_kind(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
    ) -> Self {
        Self::new_with_layout(instruction_address, execution_mode, kind, op_count, EffectGraphMemoryEffectLayout::none())
    }

    pub const fn new_with_layout(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Self {
        Self::new_with_layout_and_exit_contract(
            instruction_address,
            execution_mode,
            kind,
            op_count,
            memory_effect_layout,
            static_fallthrough_exit_contract_for_prepared_entry(instruction_address, execution_mode, op_count),
        )
    }

    pub const fn new_with_layout_and_exit_contract(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        let entry_key = EffectGraphPreparedEntryKey::new(
            instruction_address as u64,
            effect_instruction_set_for_execution_mode(execution_mode),
            GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION as u64,
        );
        Self {
            execution_mode,
            contract: EffectGraphPreparedMemoryEntryContract::new_with_exit_contract(entry_key, kind, op_count, memory_effect_layout, exit_contract),
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.contract.entry_key().entry_address() as u32
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.contract.kind()
    }

    pub const fn op_count(self) -> u16 {
        self.contract.op_count()
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.contract.memory_effect_layout()
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.contract.exit_contract()
    }

    pub const fn has_valid_exit_contract(self) -> bool {
        prepared_static_entry_exit_contract_is_valid_for_entry(self.instruction_address(), self.execution_mode(), self.op_count(), self.exit_contract())
    }
}

pub type GbaMachineArm7tdmiPreparedMemoryEntryKind = EffectGraphPreparedMemoryEntryKind;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedMemoryEntry {
    packed: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedMemoryEffectPayload {
    kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    op_count: u16,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
}

impl GbaMachineArm7tdmiPreparedMemoryEffectPayload {
    const fn new(
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if matches!(kind, GbaMachineArm7tdmiPreparedMemoryEntryKind::None) || op_count == 0 {
            return Self {
                kind: GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
                op_count: 0,
                memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
                exit_contract: EffectGraphPreparedExitContract::none(),
            };
        }
        Self {
            kind,
            op_count,
            memory_effect_layout,
            exit_contract,
        }
    }

    pub(super) const fn kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.kind
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    pub(super) const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub(super) const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedRegisterEffectPayload {
    op_count: u16,
    ops: [GbaMachineArm7tdmiPreparedRegisterEffectOp; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT],
    exit_contract: EffectGraphPreparedExitContract,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedRegisterEffectOp {
    #[default]
    None,
    ArmDataProcessingImmediate(ArmDataProcessingImmediateEffect),
    ArmDataProcessingRegister(ArmDataProcessingRegisterEffect),
    ThumbAddressOperation(ThumbAddressOperationEffect),
    ThumbDataProcessing(ThumbDataProcessingEffect),
    ThumbRegisterOperation(ThumbRegisterOperationEffect),
}

impl GbaMachineArm7tdmiPreparedRegisterEffectPayload {
    pub(super) fn from_ops(ops: &[GbaMachineArm7tdmiPreparedRegisterEffectOp]) -> Self {
        Self::from_ops_with_exit_contract(ops, EffectGraphPreparedExitContract::none())
    }

    pub(super) fn from_ops_with_exit_contract(
        ops: &[GbaMachineArm7tdmiPreparedRegisterEffectOp],
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if ops.is_empty() || ops.len() > GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT {
            return Self::default();
        }
        let mut payload_ops = [GbaMachineArm7tdmiPreparedRegisterEffectOp::None; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT];
        for (op_index, op) in ops.iter().copied().enumerate() {
            if matches!(op, GbaMachineArm7tdmiPreparedRegisterEffectOp::None) {
                return Self::default();
            }
            payload_ops[op_index] = op;
        }
        Self {
            op_count: ops.len() as u16,
            ops: payload_ops,
            exit_contract,
        }
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    pub(super) fn op(
        self,
        op_offset: usize,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectOp {
        if op_offset >= usize::from(self.op_count) {
            return GbaMachineArm7tdmiPreparedRegisterEffectOp::None;
        }
        self.ops[op_offset]
    }

    pub(super) const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }
}

impl Default for GbaMachineArm7tdmiPreparedRegisterEffectPayload {
    fn default() -> Self {
        Self {
            op_count: 0,
            ops: [GbaMachineArm7tdmiPreparedRegisterEffectOp::None; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT],
            exit_contract: EffectGraphPreparedExitContract::none(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
    op_count: u16,
    memory_op_mask: u64,
    register_op_start_offset: u16,
    requires_opcode_direct_execution: bool,
    register_ops: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
}

impl GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
    pub(super) fn new_with_opcode_direct_requirement(
        op_count: u16,
        memory_op_mask: u64,
        register_ops: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
        requires_opcode_direct_execution: bool,
    ) -> Self {
        let valid_op_mask = if op_count >= u64::BITS as u16 { u64::MAX } else { (1u64 << op_count) - 1 };
        let memory_op_count = memory_op_mask.count_ones() as u16;
        if op_count == 0 || memory_op_mask == 0 || memory_op_mask & !valid_op_mask != 0 || register_ops.op_count().saturating_add(memory_op_count) != op_count {
            return Self::default();
        }
        Self {
            op_count,
            memory_op_mask,
            register_op_start_offset: 0,
            requires_opcode_direct_execution,
            register_ops,
        }
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    pub(super) const fn memory_op_offset(self) -> u16 {
        self.memory_op_mask.trailing_zeros() as u16
    }

    pub(super) const fn memory_op_count(self) -> u16 {
        self.memory_op_mask.count_ones() as u16
    }

    pub(super) const fn is_memory_op_offset(
        self,
        op_offset: u16,
    ) -> bool {
        op_offset < u64::BITS as u16 && self.memory_op_mask & (1u64 << op_offset) != 0
    }

    pub(super) const fn register_op_start_offset(self) -> u16 {
        self.register_op_start_offset
    }

    pub(super) const fn requires_opcode_direct_execution(self) -> bool {
        self.requires_opcode_direct_execution
    }

    pub(super) const fn register_ops(self) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        self.register_ops
    }
}

fn selected_memory_entry_accepts_direct_memory_payload(
    selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
) -> bool {
    selected_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        && direct_memory_payload.op_count() != 0
        && direct_memory_payload.op_count() == selected_memory_entry.op_count()
}

fn selected_memory_entry_accepts_bulk_memory_plan_handle(
    selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    bulk_memory_plan_handle: ArenaHandle,
) -> bool {
    selected_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
        && selected_memory_entry.op_count() != 0
        && !bulk_memory_plan_handle.is_dummy()
}

impl GbaMachineArm7tdmiPreparedMemoryEntry {
    pub(super) const fn new(
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
    ) -> Self {
        if matches!(kind, GbaMachineArm7tdmiPreparedMemoryEntryKind::None) || op_count == 0 {
            return Self { packed: 0 };
        }
        let capped_op_count = if op_count > GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_OP_COUNT_MASK {
            GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_OP_COUNT_MASK
        } else {
            op_count
        };
        Self {
            packed: (kind.packed_key() << GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_KIND_SHIFT) | capped_op_count,
        }
    }

    pub(super) const fn from_packed(packed: u16) -> Self {
        Self { packed }
    }

    pub(super) const fn max_by_op_count(
        self,
        other: Self,
    ) -> Self {
        if other.op_count() > self.op_count() { other } else { self }
    }

    pub(super) const fn packed(self) -> u16 {
        self.packed
    }

    pub(super) const fn kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        GbaMachineArm7tdmiPreparedMemoryEntryKind::from_packed_key(self.packed >> GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_KIND_SHIFT)
    }

    pub(super) const fn op_count(self) -> u16 {
        self.packed & GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_OP_COUNT_MASK
    }
}

fn prepared_memory_layout_is_copy_payload(memory_effect_layout: EffectGraphMemoryEffectLayout) -> bool {
    !memory_effect_layout.is_block_effect()
        && memory_effect_layout.is_read_effect()
        && memory_effect_layout.is_write_effect()
        && memory_effect_layout.transfer_byte_count() >= 16
}

fn prepared_memory_entry_selects_copy_payload_over_nearby_direct_memory(
    copy_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    copy_layout: EffectGraphMemoryEffectLayout,
    direct_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
) -> bool {
    copy_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        && direct_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        && prepared_memory_layout_is_copy_payload(copy_layout)
        && direct_memory_entry.op_count() <= copy_entry.op_count().saturating_add(1)
}

fn select_static_prepared_memory_entry(
    existing_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    existing_payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    incoming_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    incoming_layout: EffectGraphMemoryEffectLayout,
) -> GbaMachineArm7tdmiPreparedMemoryEntry {
    if prepared_memory_entry_selects_copy_payload_over_nearby_direct_memory(incoming_entry, incoming_layout, existing_entry) {
        return incoming_entry;
    }
    if prepared_memory_entry_selects_copy_payload_over_nearby_direct_memory(existing_entry, existing_payload.memory_effect_layout(), incoming_entry) {
        return existing_entry;
    }
    existing_entry.max_by_op_count(incoming_entry)
}

impl GbaMachineArm7tdmiPreparedRegisterEntryImport {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> Self {
        Self::new_with_exit_contract(
            instruction_address,
            execution_mode,
            op_count,
            static_fallthrough_exit_contract_for_prepared_entry(instruction_address, execution_mode, op_count),
        )
    }

    pub const fn new_with_exit_contract(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        let entry_key = EffectGraphPreparedEntryKey::new(
            instruction_address as u64,
            effect_instruction_set_for_execution_mode(execution_mode),
            GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION as u64,
        );
        Self {
            execution_mode,
            contract: EffectGraphPreparedRegisterEntryContract::new_with_exit_contract(entry_key, op_count, exit_contract),
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.contract.entry_key().entry_address() as u32
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn op_count(self) -> u16 {
        self.contract.op_count()
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.contract.exit_contract()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockRun {
    kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    op_count: u16,
}

impl GbaMachineArm7tdmiExecutableEffectBlockRun {
    pub(super) const fn new(
        kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
        op_count: u16,
    ) -> Option<Self> {
        if op_count == 0 { None } else { Some(Self { kind, op_count }) }
    }

    pub(super) const fn direct_memory_plan(op_count: u16) -> Option<Self> {
        Self::new(GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan, op_count)
    }

    pub(super) const fn register_tape(op_count: u16) -> Option<Self> {
        Self::new(GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape, op_count)
    }

    pub(super) const fn kind(self) -> GbaMachineArm7tdmiExecutableEffectBlockKind {
        self.kind
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
    direct_memory_plan: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    bulk_memory_plan: EffectGraphBulkMemoryPlan,
    runtime_safe_op_count: u16,
}

impl GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
    pub(super) const fn new(
        direct_memory_plan: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
        register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
        bulk_memory_plan: EffectGraphBulkMemoryPlan,
        runtime_safe_op_count: u16,
    ) -> Self {
        Self {
            direct_memory_plan,
            register_tape,
            bulk_memory_plan,
            runtime_safe_op_count,
        }
    }

    pub(super) const fn direct_memory_plan(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        self.direct_memory_plan
    }

    pub(super) const fn register_tape(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        self.register_tape
    }

    pub(super) const fn bulk_memory_plan(self) -> EffectGraphBulkMemoryPlan {
        self.bulk_memory_plan
    }

    pub(super) const fn runtime_safe_op_count(self) -> u16 {
        self.runtime_safe_op_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiExecutionBlock {
    direct_memory_plan_op_count: u16,
    register_tape_op_count: u16,
    prepared_register_op_count: u16,
    prepared_memory_effect_layout: EffectGraphMemoryEffectLayout,
    prepared_exit_contract: EffectGraphPreparedExitContract,
    prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    prepared_register_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_memory_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
}

impl GbaMachineArm7tdmiExecutionBlock {
    const fn from_run(run: GbaMachineArm7tdmiExecutableEffectBlockRun) -> Self {
        match run.kind() {
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan => Self {
                direct_memory_plan_op_count: run.op_count(),
                register_tape_op_count: 0,
                prepared_register_op_count: 0,
                prepared_memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
                prepared_exit_contract: EffectGraphPreparedExitContract::none(),
                prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry { packed: 0 },
                prepared_register_payload_handle: ArenaHandle::dummy(),
                prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
                prepared_memory_payload_handle: ArenaHandle::dummy(),
                prepared_bulk_memory_plan_handle: ArenaHandle::dummy(),
            },
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape => Self {
                direct_memory_plan_op_count: 0,
                register_tape_op_count: run.op_count(),
                prepared_register_op_count: 0,
                prepared_memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
                prepared_exit_contract: EffectGraphPreparedExitContract::none(),
                prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry { packed: 0 },
                prepared_register_payload_handle: ArenaHandle::dummy(),
                prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
                prepared_memory_payload_handle: ArenaHandle::dummy(),
                prepared_bulk_memory_plan_handle: ArenaHandle::dummy(),
            },
        }
    }

    pub(super) const fn direct_memory_plan(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(self.direct_memory_plan_op_count)
    }

    pub(super) const fn register_tape(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(self.register_tape_op_count)
    }

    pub(super) const fn prepared_memory_entry(self) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        self.prepared_memory_entry
    }

    pub(super) const fn prepared_register_payload_handle(self) -> ArenaHandle {
        self.prepared_register_payload_handle
    }

    pub(super) const fn prepared_direct_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_direct_memory_payload_handle
    }

    pub(super) const fn prepared_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_memory_payload_handle
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(self) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handle
    }

    pub(super) const fn prepared_static_entry_op_count(self) -> u16 {
        if self.prepared_memory_entry.op_count() != 0 {
            self.prepared_memory_entry.op_count()
        } else {
            self.prepared_register_op_count
        }
    }

    pub(super) const fn prepared_static_entry_memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        if self.prepared_memory_entry.op_count() != 0 {
            self.prepared_memory_effect_layout
        } else {
            EffectGraphMemoryEffectLayout::none()
        }
    }

    pub(super) const fn prepared_static_entry_exit_contract(self) -> EffectGraphPreparedExitContract {
        self.prepared_exit_contract
    }

    const fn has_prepared_memory_entry(self) -> bool {
        self.prepared_memory_entry.op_count() != 0
    }

    fn record_run(
        &mut self,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        match run.kind() {
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan => {
                self.direct_memory_plan_op_count = self.direct_memory_plan_op_count.max(run.op_count());
            }
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape => {
                self.register_tape_op_count = self.register_tape_op_count.max(run.op_count());
            }
        }
    }

    fn record_prepared_memory_entry(
        &mut self,
        prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        self.prepared_memory_entry = prepared_memory_entry;
        self.prepared_memory_effect_layout = memory_effect_layout;
        self.prepared_exit_contract = exit_contract;
    }

    fn record_prepared_register_payload_handle(
        &mut self,
        payload_handle: ArenaHandle,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        self.prepared_register_payload_handle = payload_handle;
        self.prepared_register_op_count = op_count;
        self.prepared_exit_contract = exit_contract;
    }

    fn record_prepared_direct_memory_payload_handle(
        &mut self,
        payload_handle: ArenaHandle,
    ) {
        self.prepared_direct_memory_payload_handle = payload_handle;
    }

    fn record_prepared_memory_payload_handle(
        &mut self,
        payload_handle: ArenaHandle,
    ) {
        self.prepared_memory_payload_handle = payload_handle;
    }

    fn record_prepared_bulk_memory_plan_handle(
        &mut self,
        plan_handle: ArenaHandle,
    ) {
        self.prepared_bulk_memory_plan_handle = plan_handle;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
    execution_block_handle: ArenaHandle,
    prepared_register_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_memory_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
    block_op_offset: u16,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
    descriptor_instruction_count: u16,
    static_exit_program_counter: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
    member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    exit_contract: EffectGraphPreparedExitContract,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
    fn default() -> Self {
        Self {
            execution_block_handle: ArenaHandle::dummy(),
            prepared_register_payload_handle: ArenaHandle::dummy(),
            prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
            prepared_memory_payload_handle: ArenaHandle::dummy(),
            prepared_bulk_memory_plan_handle: ArenaHandle::dummy(),
            backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
            memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
            exit_contract: EffectGraphPreparedExitContract::none(),
            block_op_offset: 0,
            instruction_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            op_count: 0,
            descriptor_instruction_count: 0,
            static_exit_program_counter: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
    const fn new(
        execution_block_handle: ArenaHandle,
        prepared_register_payload_handle: ArenaHandle,
        prepared_direct_memory_payload_handle: ArenaHandle,
        prepared_memory_payload_handle: ArenaHandle,
        prepared_bulk_memory_plan_handle: ArenaHandle,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        block_op_offset: u16,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            execution_block_handle,
            prepared_register_payload_handle,
            prepared_direct_memory_payload_handle,
            prepared_memory_payload_handle,
            prepared_bulk_memory_plan_handle,
            backend_kind,
            memory_entry_kind,
            memory_effect_layout,
            exit_contract,
            block_op_offset,
            instruction_address,
            execution_mode,
            op_count,
            descriptor_instruction_count,
            static_exit_program_counter,
        }
    }

    #[cfg(test)]
    const fn from_test_handle(
        execution_block_handle: ArenaHandle,
        handle_offset: u16,
    ) -> Self {
        Self::new(
            execution_block_handle,
            ArenaHandle::dummy(),
            ArenaHandle::dummy(),
            ArenaHandle::dummy(),
            ArenaHandle::dummy(),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
            EffectGraphMemoryEffectLayout::none(),
            EffectGraphPreparedExitContract::none(),
            handle_offset,
            0,
            ArmExecutionMode::Arm,
            1,
            1,
            0,
        )
    }

    pub(super) const fn is_dummy(self) -> bool {
        self.execution_block_handle.is_dummy() || self.op_count == 0 || self.descriptor_instruction_count == 0
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn prepared_register_payload_handle(self) -> ArenaHandle {
        self.prepared_register_payload_handle
    }

    pub(super) const fn prepared_direct_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_direct_memory_payload_handle
    }

    pub(super) const fn prepared_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_memory_payload_handle
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(self) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handle
    }

    pub(super) const fn backend_kind(self) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
        self.backend_kind
    }

    pub(super) const fn memory_entry_kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.memory_entry_kind
    }

    pub(super) const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub(super) const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub(super) const fn block_op_offset(self) -> u16 {
        self.block_op_offset
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    pub(super) const fn descriptor_instruction_count(self) -> u16 {
        self.descriptor_instruction_count
    }

    pub(super) const fn static_exit_program_counter(self) -> u32 {
        self.static_exit_program_counter
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    first_handle: ArenaHandle,
    count: u16,
    inline_members: [GbaMachineArm7tdmiPreparedExecutionBlockSpanMember; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT],
}

pub(super) const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT: usize = 8;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_REGISTER_ONLY_BACKEND_BIT: u8 = 1 << 0;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_BACKEND_BIT: u8 = 1 << 1;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_ENTRY_BIT: u8 = 1 << 0;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DENSE_MEMORY_ENTRY_BIT: u8 = 1 << 1;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DIRECT_MEMORY_ENTRY_BIT: u8 = 1 << 2;

const fn prepared_execution_block_span_backend_kind_bit(backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind) -> u8 {
    match backend_kind {
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_REGISTER_ONLY_BACKEND_BIT,
        GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_BACKEND_BIT,
    }
}

const fn prepared_execution_block_span_memory_entry_kind_bit(kind: GbaMachineArm7tdmiPreparedMemoryEntryKind) -> u8 {
    match kind {
        GbaMachineArm7tdmiPreparedMemoryEntryKind::None => 0,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_ENTRY_BIT,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DENSE_MEMORY_ENTRY_BIT,
        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DIRECT_MEMORY_ENTRY_BIT,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix {
    #[default]
    Empty,
    RegisterOnly,
    BlockMemory,
    Mixed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
    first_handle: ArenaHandle,
    entry_instruction_address: u32,
    execution_mode: ArmExecutionMode,
    block_count: u16,
    op_count: u16,
    descriptor_instruction_count: u16,
    backend_kind_mask: u8,
    memory_entry_kind_mask: u8,
    memory_effect_kind_mask: u8,
    known_memory_layout_count: u16,
    memory_transfer_byte_count: u64,
    static_exit_program_counter: u32,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
    fn default() -> Self {
        Self {
            first_handle: ArenaHandle::dummy(),
            entry_instruction_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            block_count: 0,
            op_count: 0,
            descriptor_instruction_count: 0,
            backend_kind_mask: 0,
            memory_entry_kind_mask: 0,
            memory_effect_kind_mask: 0,
            known_memory_layout_count: 0,
            memory_transfer_byte_count: 0,
            static_exit_program_counter: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
    const fn new(
        first_handle: ArenaHandle,
        entry_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        block_count: u16,
        op_count: u16,
        descriptor_instruction_count: u16,
        backend_kind_mask: u8,
        memory_entry_kind_mask: u8,
        memory_effect_kind_mask: u8,
        known_memory_layout_count: u16,
        memory_transfer_byte_count: u64,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            first_handle,
            entry_instruction_address,
            execution_mode,
            block_count,
            op_count,
            descriptor_instruction_count,
            backend_kind_mask,
            memory_entry_kind_mask,
            memory_effect_kind_mask,
            known_memory_layout_count,
            memory_transfer_byte_count,
            static_exit_program_counter,
        }
    }

    pub(super) const fn is_empty(self) -> bool {
        self.first_handle.is_dummy() || self.block_count == 0 || self.op_count == 0 || self.descriptor_instruction_count == 0
    }

    #[cfg(test)]
    pub(super) const fn first_handle(self) -> ArenaHandle {
        self.first_handle
    }

    #[cfg(test)]
    pub(super) const fn entry_instruction_address(self) -> u32 {
        self.entry_instruction_address
    }

    #[cfg(test)]
    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn block_count(self) -> u16 {
        self.block_count
    }

    pub(super) const fn backend_mix(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix {
        match self.backend_kind_mask {
            0 => GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Empty,
            GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_REGISTER_ONLY_BACKEND_BIT => GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::RegisterOnly,
            GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_BACKEND_BIT => GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::BlockMemory,
            _ => GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Mixed,
        }
    }

    pub(super) const fn is_uniform_dense_memory_candidate(self) -> bool {
        match self.backend_mix() {
            GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::BlockMemory => {
                self.memory_entry_kind_mask == GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DENSE_MEMORY_ENTRY_BIT
                    && self.known_memory_layout_count == self.block_count
                    && self.memory_transfer_byte_count != 0
            }
            GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Empty
            | GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::RegisterOnly
            | GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Mixed => false,
        }
    }

    #[cfg(test)]
    pub(super) const fn memory_effect_kind_mask(self) -> u8 {
        self.memory_effect_kind_mask
    }

    #[cfg(test)]
    pub(super) const fn known_memory_layout_count(self) -> u16 {
        self.known_memory_layout_count
    }

    #[cfg(test)]
    pub(super) const fn memory_transfer_byte_count(self) -> u64 {
        self.memory_transfer_byte_count
    }

    #[cfg(test)]
    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    #[cfg(test)]
    pub(super) const fn descriptor_instruction_count(self) -> u16 {
        self.descriptor_instruction_count
    }

    #[cfg(test)]
    pub(super) const fn static_exit_program_counter(self) -> u32 {
        self.static_exit_program_counter
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    #[cfg(test)]
    pub(super) fn new(
        first_handle: ArenaHandle,
        count: u16,
    ) -> Self {
        if first_handle.is_dummy() || count == 0 {
            return Self::default();
        }

        let mut span = Self::default();
        let mut handle_offset = 0_u16;
        while handle_offset < count {
            let handle = if handle_offset == 0 {
                first_handle
            } else if let Some(handle_index) = first_handle.index().checked_add(handle_offset as usize) {
                ArenaHandle::new(first_handle.generation(), handle_index)
            } else {
                ArenaHandle::dummy()
            };
            if !span.push_member(GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::from_test_handle(handle, handle_offset)) {
                break;
            }
            handle_offset = handle_offset.saturating_add(1);
        }
        span
    }

    fn from_first_member(first_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember) -> Self {
        let mut span = Self::default();
        span.push_member(first_member);
        span
    }

    fn push_member(
        &mut self,
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> bool {
        if member.is_dummy() {
            return false;
        }
        let Some(inline_member) = self.inline_members.get_mut(self.count as usize) else {
            return false;
        };
        let handle = member.execution_block_handle();
        if handle.is_dummy() {
            return false;
        }
        if self.count == 0 {
            self.first_handle = handle;
        }
        *inline_member = member;
        self.count = self.count.saturating_add(1);
        true
    }

    pub(super) const fn first_handle(self) -> ArenaHandle {
        self.first_handle
    }

    pub(super) const fn count(self) -> u16 {
        self.count
    }

    pub(super) const fn is_empty(self) -> bool {
        self.first_handle.is_dummy() || self.count == 0
    }

    pub(super) fn descriptor(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
        if self.is_empty() {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::default();
        }

        let entry_member = self.member_at_offset(0);
        if entry_member.is_dummy() || entry_member.block_op_offset() != 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::default();
        }

        let mut block_count = 0_u16;
        let mut op_count = 0_u16;
        let mut descriptor_instruction_count = 0_u16;
        let mut backend_kind_mask = 0_u8;
        let mut memory_entry_kind_mask = 0_u8;
        let mut memory_effect_kind_mask = 0_u8;
        let mut known_memory_layout_count = 0_u16;
        let mut memory_transfer_byte_count = 0_u64;
        let mut static_exit_program_counter = 0_u32;
        while block_count < self.count {
            let member = self.member_at_offset(block_count);
            if member.is_dummy() || member.block_op_offset() != op_count {
                break;
            }

            let Some(member_descriptor_instruction_end) = member
                .block_op_offset()
                .checked_add(member.descriptor_instruction_count())
            else {
                break;
            };
            let Some(next_op_count) = op_count.checked_add(member.op_count()) else {
                break;
            };

            descriptor_instruction_count = descriptor_instruction_count.max(member_descriptor_instruction_end);
            backend_kind_mask |= prepared_execution_block_span_backend_kind_bit(member.backend_kind());
            if !member.memory_entry_kind.is_noop() {
                memory_entry_kind_mask |= prepared_execution_block_span_memory_entry_kind_bit(member.memory_entry_kind);
                memory_effect_kind_mask |= member.memory_effect_layout.memory_effect_mask();
                if member.memory_effect_layout.is_known() {
                    known_memory_layout_count = known_memory_layout_count.saturating_add(1);
                    memory_transfer_byte_count = memory_transfer_byte_count.saturating_add(member.memory_effect_layout.transfer_byte_count());
                }
            }
            static_exit_program_counter = member.static_exit_program_counter();
            op_count = next_op_count;
            block_count = block_count.saturating_add(1);
        }

        if block_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::default();
        }

        GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::new(
            self.first_handle,
            entry_member.instruction_address(),
            entry_member.execution_mode(),
            block_count,
            op_count,
            descriptor_instruction_count,
            backend_kind_mask,
            memory_entry_kind_mask,
            memory_effect_kind_mask,
            known_memory_layout_count,
            memory_transfer_byte_count,
            static_exit_program_counter,
        )
    }

    #[cfg(test)]
    pub(super) fn handle_at_offset(
        self,
        handle_offset: u16,
    ) -> ArenaHandle {
        self.member_at_offset(handle_offset).execution_block_handle()
    }

    pub(super) fn member_at_offset(
        self,
        handle_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        if self.is_empty() || handle_offset >= self.count {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default();
        }

        self.inline_members
            .get(handle_offset as usize)
            .copied()
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedPageVectorReserve {
    arm_page_count: usize,
    thumb_page_count: usize,
}

impl GbaMachineArm7tdmiPreparedPageVectorReserve {
    pub(super) fn observe_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.observe_page_slot(execution_mode, prepared_register_entry_page_slot(instruction_address, execution_mode));
    }

    pub(super) fn observe_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
    ) {
        let Some((page_index, _)) = page_slot else { return };
        let page_count = page_index.saturating_add(1);
        match execution_mode {
            ArmExecutionMode::Arm => self.arm_page_count = self.arm_page_count.max(page_count),
            ArmExecutionMode::Thumb => self.thumb_page_count = self.thumb_page_count.max(page_count),
        }
    }

    pub(super) fn merge(
        &mut self,
        other: Self,
    ) {
        self.arm_page_count = self.arm_page_count.max(other.arm_page_count);
        self.thumb_page_count = self.thumb_page_count.max(other.thumb_page_count);
    }

    pub(super) fn reserve_vecs<T>(
        self,
        arm_pages: &mut Vec<Option<T>>,
        thumb_pages: &mut Vec<Option<T>>,
    ) {
        reserve_prepared_page_vec_len(arm_pages, self.arm_page_count);
        reserve_prepared_page_vec_len(thumb_pages, self.thumb_page_count);
    }
}

fn reserve_prepared_page_vec_len<T>(
    pages: &mut Vec<Option<T>>,
    page_count: usize,
) {
    if pages.len() < page_count {
        pages.resize_with(page_count, || None);
    }
}

const fn prepared_payload_import_execution_mode_rank(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

fn page_reserve_for_payload_import_page(
    execution_mode: ArmExecutionMode,
    page_index: usize,
    has_payloads: bool,
) -> GbaMachineArm7tdmiPreparedPageVectorReserve {
    let mut page_reserve = GbaMachineArm7tdmiPreparedPageVectorReserve::default();
    if has_payloads {
        page_reserve.observe_page_slot(execution_mode, Some((page_index, 0)));
    }
    page_reserve
}

fn static_prepared_register_import_key(payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport) -> GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
    let entry_import = payload_import.entry_import();
    GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
        instruction_address: entry_import.instruction_address(),
        execution_mode_rank: prepared_payload_import_execution_mode_rank(entry_import.execution_mode()),
        payload_kind_rank: 1,
    }
}

fn static_prepared_block_memory_import_key(
    payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport
) -> GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
    let entry_import = payload_import.entry_import();
    GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
        instruction_address: entry_import.instruction_address(),
        execution_mode_rank: prepared_payload_import_execution_mode_rank(entry_import.execution_mode()),
        payload_kind_rank: 0,
    }
}

fn order_static_prepared_register_payload_imports(
    payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>
) -> (
    Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
    usize,
    GbaMachineArm7tdmiPreparedPageVectorReserve,
) {
    let mut page_buckets: Vec<GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<GbaMachineArm7tdmiPreparedRegisterPayloadImport>> = Vec::new();
    let mut unpaged_arm_payload_imports = Vec::new();
    let mut unpaged_thumb_payload_imports = Vec::new();
    let mut page_reserve = GbaMachineArm7tdmiPreparedPageVectorReserve::default();
    let mut page_backed_payload_count = 0usize;
    for payload_import in payload_imports {
        let execution_mode = payload_import.entry_import().execution_mode();
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            match execution_mode {
                ArmExecutionMode::Arm => unpaged_arm_payload_imports.push(payload_import),
                ArmExecutionMode::Thumb => unpaged_thumb_payload_imports.push(payload_import),
            }
            continue;
        };
        page_reserve.observe_page_slot(execution_mode, Some((page_index, slot_index)));
        if page_buckets.len() <= page_index {
            page_buckets.resize_with(page_index.saturating_add(1), GbaMachineArm7tdmiPreparedPayloadImportPageBuckets::default);
        }
        page_buckets[page_index]
            .bucket_mut(execution_mode)
            .push(slot_index, payload_import);
        page_backed_payload_count = page_backed_payload_count.saturating_add(1);
    }

    let unpaged_payload_count = unpaged_arm_payload_imports
        .len()
        .saturating_add(unpaged_thumb_payload_imports.len());
    let mut ordered_payload_imports = Vec::with_capacity(page_backed_payload_count.saturating_add(unpaged_payload_count));
    for page_bucket in page_buckets {
        page_bucket.append_into(&mut ordered_payload_imports);
    }
    let unpaged_start = ordered_payload_imports.len();
    sort_unpaged_register_payload_imports_by_instruction_address(&mut unpaged_arm_payload_imports);
    sort_unpaged_register_payload_imports_by_instruction_address(&mut unpaged_thumb_payload_imports);
    ordered_payload_imports.append(&mut unpaged_arm_payload_imports);
    ordered_payload_imports.append(&mut unpaged_thumb_payload_imports);

    (ordered_payload_imports, unpaged_start, page_reserve)
}

fn order_static_prepared_block_memory_payload_imports(
    payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>
) -> (
    Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
    usize,
    GbaMachineArm7tdmiPreparedPageVectorReserve,
) {
    let mut page_buckets: Vec<GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>> = Vec::new();
    let mut unpaged_arm_payload_imports = Vec::new();
    let mut unpaged_thumb_payload_imports = Vec::new();
    let mut page_reserve = GbaMachineArm7tdmiPreparedPageVectorReserve::default();
    let mut page_backed_payload_count = 0usize;
    for payload_import in payload_imports {
        let execution_mode = payload_import.entry_import().execution_mode();
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            match execution_mode {
                ArmExecutionMode::Arm => unpaged_arm_payload_imports.push(payload_import),
                ArmExecutionMode::Thumb => unpaged_thumb_payload_imports.push(payload_import),
            }
            continue;
        };
        page_reserve.observe_page_slot(execution_mode, Some((page_index, slot_index)));
        if page_buckets.len() <= page_index {
            page_buckets.resize_with(page_index.saturating_add(1), GbaMachineArm7tdmiPreparedPayloadImportPageBuckets::default);
        }
        page_buckets[page_index]
            .bucket_mut(execution_mode)
            .push(slot_index, payload_import);
        page_backed_payload_count = page_backed_payload_count.saturating_add(1);
    }

    let unpaged_payload_count = unpaged_arm_payload_imports
        .len()
        .saturating_add(unpaged_thumb_payload_imports.len());
    let mut ordered_payload_imports = Vec::with_capacity(page_backed_payload_count.saturating_add(unpaged_payload_count));
    for page_bucket in page_buckets {
        page_bucket.append_into(&mut ordered_payload_imports);
    }
    let unpaged_start = ordered_payload_imports.len();
    sort_unpaged_block_memory_payload_imports_by_instruction_address(&mut unpaged_arm_payload_imports);
    sort_unpaged_block_memory_payload_imports_by_instruction_address(&mut unpaged_thumb_payload_imports);
    ordered_payload_imports.append(&mut unpaged_arm_payload_imports);
    ordered_payload_imports.append(&mut unpaged_thumb_payload_imports);

    (ordered_payload_imports, unpaged_start, page_reserve)
}

fn sort_unpaged_register_payload_imports_by_instruction_address(payload_imports: &mut [GbaMachineArm7tdmiPreparedRegisterPayloadImport]) {
    if register_payload_imports_are_ordered_by_instruction_address(payload_imports) {
        return;
    }
    payload_imports.sort_by_key(|payload_import| payload_import.entry_import().instruction_address());
}

fn register_payload_imports_are_ordered_by_instruction_address(payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport]) -> bool {
    payload_imports
        .windows(2)
        .all(|payload_import_pair| payload_import_pair[0].entry_import().instruction_address() <= payload_import_pair[1].entry_import().instruction_address())
}

fn sort_unpaged_block_memory_payload_imports_by_instruction_address(payload_imports: &mut [GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]) {
    if block_memory_payload_imports_are_ordered_by_instruction_address(payload_imports) {
        return;
    }
    payload_imports.sort_by_key(|payload_import| payload_import.entry_import().instruction_address());
}

fn block_memory_payload_imports_are_ordered_by_instruction_address(payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]) -> bool {
    payload_imports
        .windows(2)
        .all(|payload_import_pair| payload_import_pair[0].entry_import().instruction_address() <= payload_import_pair[1].entry_import().instruction_address())
}

fn collect_static_prepared_payload_import_page_groups(
    register_payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport],
    block_memory_payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport],
) -> Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup> {
    let mut register_page_groups = Vec::new();
    append_static_prepared_register_payload_import_page_groups(register_payload_imports, &mut register_page_groups);
    let mut block_memory_page_groups = Vec::new();
    append_static_prepared_block_memory_payload_import_page_groups(block_memory_payload_imports, &mut block_memory_page_groups);
    merge_ordered_static_prepared_payload_import_page_groups(register_page_groups, block_memory_page_groups)
}

fn merge_ordered_static_prepared_payload_import_page_groups(
    register_page_groups: Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup>,
    block_memory_page_groups: Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup>,
) -> Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup> {
    let mut register_page_groups = register_page_groups.into_iter().peekable();
    let mut block_memory_page_groups = block_memory_page_groups.into_iter().peekable();
    let mut merged_page_groups = Vec::with_capacity(
        register_page_groups
            .size_hint()
            .0
            .saturating_add(block_memory_page_groups.size_hint().0),
    );
    while register_page_groups.peek().is_some() || block_memory_page_groups.peek().is_some() {
        let next_page_group = match (register_page_groups.peek(), block_memory_page_groups.peek()) {
            (Some(register_page_group), Some(block_memory_page_group)) if register_page_group.key() == block_memory_page_group.key() => {
                let mut page_group = register_page_groups.next().expect("peeked register page group");
                page_group.merge(
                    block_memory_page_groups
                        .next()
                        .expect("peeked block-memory page group"),
                );
                page_group
            }
            (Some(register_page_group), Some(block_memory_page_group)) if register_page_group.key() < block_memory_page_group.key() => {
                register_page_groups.next().expect("peeked register page group")
            }
            (Some(_), Some(_)) => block_memory_page_groups
                .next()
                .expect("peeked block-memory page group"),
            (Some(_), None) => register_page_groups.next().expect("peeked register page group"),
            (None, Some(_)) => block_memory_page_groups
                .next()
                .expect("peeked block-memory page group"),
            (None, None) => break,
        };
        merged_page_groups.push(next_page_group);
    }
    merged_page_groups
}

fn append_static_prepared_register_payload_import_page_groups(
    register_payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport],
    page_groups: &mut Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup>,
) {
    let mut payload_index = 0usize;
    while payload_index < register_payload_imports.len() {
        let payload_import = register_payload_imports[payload_index];
        let entry_import = payload_import.entry_import();
        let Some((page_index, _)) = payload_import.page_slot() else {
            payload_index += 1;
            continue;
        };
        let mut page_group = GbaMachineArm7tdmiPreparedPayloadImportPageGroup::new(entry_import.execution_mode(), page_index);
        page_group.register_payload_start = payload_index;
        while payload_index < register_payload_imports.len() {
            let next_payload_import = register_payload_imports[payload_index];
            if next_payload_import.entry_import().execution_mode() != entry_import.execution_mode()
                || next_payload_import
                    .page_slot()
                    .map(|(next_page_index, _)| next_page_index)
                    != Some(page_index)
            {
                break;
            }
            page_group.register_payload_count = page_group.register_payload_count.saturating_add(1);
            payload_index += 1;
        }
        page_groups.push(page_group);
    }
}

fn append_static_prepared_block_memory_payload_import_page_groups(
    block_memory_payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport],
    page_groups: &mut Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup>,
) {
    let mut payload_index = 0usize;
    while payload_index < block_memory_payload_imports.len() {
        let payload_import = block_memory_payload_imports[payload_index];
        let entry_import = payload_import.entry_import();
        let Some((page_index, _)) = payload_import.page_slot() else {
            payload_index += 1;
            continue;
        };
        let mut page_group = GbaMachineArm7tdmiPreparedPayloadImportPageGroup::new(entry_import.execution_mode(), page_index);
        page_group.block_memory_payload_start = payload_index;
        while payload_index < block_memory_payload_imports.len() {
            let next_payload_import = block_memory_payload_imports[payload_index];
            if next_payload_import.entry_import().execution_mode() != entry_import.execution_mode()
                || next_payload_import
                    .page_slot()
                    .map(|(next_page_index, _)| next_page_index)
                    != Some(page_index)
            {
                break;
            }
            page_group.block_memory_payload_count = page_group.block_memory_payload_count.saturating_add(1);
            payload_index += 1;
        }
        page_groups.push(page_group);
    }
}

fn ensure_prepared_page<T>(
    pages: &mut Vec<Option<T>>,
    page_index: usize,
    make_page: impl FnOnce() -> T,
) {
    if pages.len() <= page_index {
        pages.resize_with(page_index.saturating_add(1), || None);
    }
    if pages[page_index].is_none() {
        pages[page_index] = Some(make_page());
    }
}

#[derive(Debug, Default)]
struct GbaMachineArm7tdmiPreparedStaticRuntimeFeedbackTable {
    arm_reject_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage>>,
    thumb_reject_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage>>,
    arm_success_min_cycle_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    thumb_success_min_cycle_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    arm_runtime_cycle_floor_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    thumb_runtime_cycle_floor_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
}

impl GbaMachineArm7tdmiPreparedStaticRuntimeFeedbackTable {
    fn clear(&mut self) {
        self.arm_reject_pages.clear();
        self.thumb_reject_pages.clear();
        self.arm_success_min_cycle_pages.clear();
        self.thumb_success_min_cycle_pages.clear();
        self.arm_runtime_cycle_floor_pages.clear();
        self.thumb_runtime_cycle_floor_pages.clear();
    }

    fn entry_is_runtime_suppressed(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return false;
        };
        self.reject_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD)
            .unwrap_or(false)
    }

    fn success_min_cycle_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return 0;
        };
        self.success_min_cycle_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| u32::from(page[slot_index]))
            .unwrap_or(0)
    }

    fn runtime_min_cycle_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        self.success_min_cycle_count(instruction_address, execution_mode)
            .max(self.runtime_cycle_floor(instruction_address, execution_mode))
    }

    #[cfg(test)]
    fn entry_pages_are_materialized(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        let Some((page_index, _)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return false;
        };
        self.reject_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .is_some()
            && self
                .success_min_cycle_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .is_some()
            && self
                .runtime_cycle_floor_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .is_some()
    }

    fn runtime_cycle_floor(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return 0;
        };
        self.runtime_cycle_floor_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| u32::from(page[slot_index]))
            .unwrap_or(0)
    }

    fn record_runtime_reject(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        let pages = self.reject_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_static_runtime_reject_page);
        let page = pages[page_index]
            .as_mut()
            .expect("runtime reject page exists after ensure");
        page[slot_index] = page[slot_index].saturating_add(1);
    }

    fn record_runtime_reject_until_suppressed(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        let pages = self.reject_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_static_runtime_reject_page);
        let page = pages[page_index]
            .as_mut()
            .expect("runtime reject page exists after ensure");
        page[slot_index] = GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD;
    }

    fn record_runtime_success(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        if let Some(page) = self
            .reject_pages_mut(execution_mode)
            .get_mut(page_index)
            .and_then(Option::as_mut)
        {
            page[slot_index] = 0;
        }
        if cycle_count != 0 {
            let clamped_cycle_count = u16::try_from(cycle_count).unwrap_or(u16::MAX);
            let pages = self.success_min_cycle_pages_mut(execution_mode);
            ensure_prepared_page(pages, page_index, new_prepared_static_success_min_cycle_page);
            let page = pages[page_index]
                .as_mut()
                .expect("success min-cycle page exists after ensure");
            page[slot_index] = if page[slot_index] == 0 {
                clamped_cycle_count
            } else {
                page[slot_index].min(clamped_cycle_count)
            };
        }
    }

    fn record_runtime_cycle_floor(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        if cycle_count == 0 {
            return;
        }
        let clamped_cycle_count = u16::try_from(cycle_count).unwrap_or(u16::MAX);
        let pages = self.runtime_cycle_floor_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_static_success_min_cycle_page);
        let page = pages[page_index]
            .as_mut()
            .expect("runtime cycle-floor page exists after ensure");
        page[slot_index] = page[slot_index].max(clamped_cycle_count);
    }

    fn reject_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.arm_reject_pages,
            ArmExecutionMode::Thumb => &self.thumb_reject_pages,
        }
    }

    fn reject_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_reject_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_reject_pages,
        }
    }

    fn success_min_cycle_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.arm_success_min_cycle_pages,
            ArmExecutionMode::Thumb => &self.thumb_success_min_cycle_pages,
        }
    }

    fn success_min_cycle_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_success_min_cycle_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_success_min_cycle_pages,
        }
    }

    fn runtime_cycle_floor_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.arm_runtime_cycle_floor_pages,
            ArmExecutionMode::Thumb => &self.thumb_runtime_cycle_floor_pages,
        }
    }

    fn runtime_cycle_floor_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_runtime_cycle_floor_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_runtime_cycle_floor_pages,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
    prepared_register_payload_keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    prepared_register_payload_handles: Vec<ArenaHandle>,
    prepared_register_payload_arena: Arena<GbaMachineArm7tdmiPreparedRegisterEffectPayload>,
    arm_prepared_register_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    thumb_prepared_register_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    prepared_direct_memory_payload_keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    prepared_direct_memory_payload_handles: Vec<ArenaHandle>,
    prepared_direct_memory_payload_arena: Arena<GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload>,
    arm_prepared_direct_memory_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    thumb_prepared_direct_memory_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    prepared_memory_payload_keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    prepared_memory_payload_handles: Vec<ArenaHandle>,
    prepared_memory_payload_arena: Arena<GbaMachineArm7tdmiPreparedMemoryEffectPayload>,
    arm_prepared_memory_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    thumb_prepared_memory_payload_pages: Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>>,
    arm_prepared_block_memory_entry_pages: Vec<Option<GbaMachineArm7tdmiPreparedMemoryEntryPage>>,
    thumb_prepared_block_memory_entry_pages: Vec<Option<GbaMachineArm7tdmiPreparedMemoryEntryPage>>,
}

impl GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
    fn clear(&mut self) {
        self.prepared_register_payload_keys.clear();
        self.prepared_register_payload_handles.clear();
        self.prepared_register_payload_arena.reset();
        self.arm_prepared_register_payload_pages.clear();
        self.thumb_prepared_register_payload_pages.clear();
        self.prepared_direct_memory_payload_keys.clear();
        self.prepared_direct_memory_payload_handles.clear();
        self.prepared_direct_memory_payload_arena.reset();
        self.arm_prepared_direct_memory_payload_pages.clear();
        self.thumb_prepared_direct_memory_payload_pages.clear();
        self.prepared_memory_payload_keys.clear();
        self.prepared_memory_payload_handles.clear();
        self.prepared_memory_payload_arena.reset();
        self.arm_prepared_memory_payload_pages.clear();
        self.thumb_prepared_memory_payload_pages.clear();
        self.arm_prepared_block_memory_entry_pages.clear();
        self.thumb_prepared_block_memory_entry_pages.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct GbaMachineArm7tdmiImportedStaticPreparedImage {
    identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    execution_block_handles: Vec<ArenaHandle>,
    execution_block_arena: Arena<GbaMachineArm7tdmiExecutionBlock>,
    arm_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    thumb_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    static_prepared: GbaMachineArm7tdmiStaticPreparedEffectBlockTable,
}

#[derive(Debug, Default)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockTable {
    keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    execution_block_handles: Vec<ArenaHandle>,
    execution_block_arena: Arena<GbaMachineArm7tdmiExecutionBlock>,
    arm_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    thumb_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    static_prepared: GbaMachineArm7tdmiStaticPreparedEffectBlockTable,
    shared_static_prepared_image: Option<Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>>,
    prepared_static_runtime_feedback: GbaMachineArm7tdmiPreparedStaticRuntimeFeedbackTable,
    prepared_payload_import_staging: Box<GbaMachineArm7tdmiPreparedPayloadImportStaging>,
}

impl GbaMachineArm7tdmiExecutableEffectBlockTable {
    pub(super) fn clear(&mut self) {
        self.shared_static_prepared_image = None;
        self.clear_local_static_prepared_image_storage();
        self.prepared_static_runtime_feedback.clear();
        self.prepared_payload_import_staging
            .register_payload_imports
            .reset();
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .reset();
    }

    fn clear_local_static_prepared_image_storage(&mut self) {
        self.keys.clear();
        self.execution_block_handles.clear();
        self.execution_block_arena.reset();
        self.arm_static_run_pages.clear();
        self.thumb_static_run_pages.clear();
        self.static_prepared.clear();
    }

    fn materialize_shared_static_prepared_image_for_mutation(&mut self) {
        let Some(image) = self.shared_static_prepared_image.take() else {
            return;
        };
        self.keys.clone_from(&image.keys);
        self.execution_block_handles
            .clone_from(&image.execution_block_handles);
        self.execution_block_arena = image.execution_block_arena.clone();
        self.arm_static_run_pages
            .clone_from(&image.arm_static_run_pages);
        self.thumb_static_run_pages
            .clone_from(&image.thumb_static_run_pages);
        self.static_prepared = image.static_prepared.clone();
    }

    fn execution_block_arena(&self) -> &Arena<GbaMachineArm7tdmiExecutionBlock> {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.execution_block_arena, |image| &image.execution_block_arena)
    }

    fn execution_block_arena_mut(&mut self) -> &mut Arena<GbaMachineArm7tdmiExecutionBlock> {
        self.materialize_shared_static_prepared_image_for_mutation();
        &mut self.execution_block_arena
    }

    fn static_run_keys(&self) -> &[GbaMachineArm7tdmiExecutableEffectBlockKey] {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.keys, |image| &image.keys)
    }

    fn static_run_handles(&self) -> &[ArenaHandle] {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.execution_block_handles, |image| &image.execution_block_handles)
    }

    fn static_prepared(&self) -> &GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.static_prepared, |image| &image.static_prepared)
    }

    fn static_prepared_mut(&mut self) -> &mut GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
        self.materialize_shared_static_prepared_image_for_mutation();
        &mut self.static_prepared
    }

    pub(super) fn imported_static_prepared_image(
        &self,
        identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    ) -> Arc<GbaMachineArm7tdmiImportedStaticPreparedImage> {
        if let Some(image) = self.shared_static_prepared_image.as_ref() {
            if image.identity == identity {
                return Arc::clone(image);
            }
        }

        Arc::new(GbaMachineArm7tdmiImportedStaticPreparedImage {
            identity,
            keys: self.keys.clone(),
            execution_block_handles: self.execution_block_handles.clone(),
            execution_block_arena: self.execution_block_arena.clone(),
            arm_static_run_pages: self.arm_static_run_pages.clone(),
            thumb_static_run_pages: self.thumb_static_run_pages.clone(),
            static_prepared: self.static_prepared.clone(),
        })
    }

    pub(super) fn install_imported_static_prepared_image(
        &mut self,
        image: Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>,
        current_identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    ) -> bool {
        if image.identity != current_identity {
            return false;
        }

        self.clear_local_static_prepared_image_storage();
        self.shared_static_prepared_image = Some(image);
        self.prepared_static_runtime_feedback.clear();
        self.prepared_payload_import_staging
            .register_payload_imports
            .reset();
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .reset();
        self.prepared_payload_import_staging.page_groups.reset();
        true
    }

    pub(super) fn reserve_static_run_capacity(
        &mut self,
        additional_run_count: usize,
    ) {
        self.materialize_shared_static_prepared_image_for_mutation();
        self.keys.reserve(additional_run_count);
        self.execution_block_handles.reserve(additional_run_count);
        self.execution_block_arena.ensure_min_capacity(
            self.execution_block_handles
                .len()
                .saturating_add(1)
                .max(self.execution_block_arena.len())
                .saturating_add(additional_run_count),
        );
    }

    pub(super) fn reserve_static_prepared_payload_capacity(
        &mut self,
        additional_register_payload_count: usize,
        additional_direct_memory_payload_count: usize,
        additional_memory_payload_count: usize,
    ) {
        let static_prepared = self.static_prepared_mut();
        static_prepared
            .prepared_register_payload_keys
            .reserve(additional_register_payload_count);
        static_prepared
            .prepared_register_payload_handles
            .reserve(additional_register_payload_count);
        static_prepared
            .prepared_register_payload_arena
            .ensure_min_capacity(
                static_prepared
                    .prepared_register_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_register_payload_arena.len())
                    .saturating_add(additional_register_payload_count),
            );
        static_prepared
            .prepared_direct_memory_payload_keys
            .reserve(additional_direct_memory_payload_count);
        static_prepared
            .prepared_direct_memory_payload_handles
            .reserve(additional_direct_memory_payload_count);
        static_prepared
            .prepared_direct_memory_payload_arena
            .ensure_min_capacity(
                static_prepared
                    .prepared_direct_memory_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_direct_memory_payload_arena.len())
                    .saturating_add(additional_direct_memory_payload_count),
            );
        static_prepared
            .prepared_memory_payload_keys
            .reserve(additional_memory_payload_count);
        static_prepared
            .prepared_memory_payload_handles
            .reserve(additional_memory_payload_count);
        static_prepared
            .prepared_memory_payload_arena
            .ensure_min_capacity(
                static_prepared
                    .prepared_memory_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_memory_payload_arena.len())
                    .saturating_add(additional_memory_payload_count),
            );
    }

    pub(super) fn reserve_static_prepared_payload_import_capacity(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        self.reserve_static_prepared_payload_import_summary_capacity(payload_imports.summary());
        self.ensure_static_prepared_payload_import_pages(payload_imports);
    }

    pub(super) fn reserve_static_prepared_payload_import_summary_capacity(
        &mut self,
        summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
    ) {
        self.reserve_static_prepared_payload_import_storage_capacity(
            summary.run_count,
            summary.register_payload_count,
            summary.block_memory_payload_count,
            summary.block_memory_payload_count,
            summary.register_page_reserve,
            summary.block_memory_page_reserve,
        );
    }

    fn reserve_static_prepared_payload_import_storage_capacity(
        &mut self,
        run_count: usize,
        register_payload_count: usize,
        direct_memory_payload_count: usize,
        memory_payload_count: usize,
        register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
        block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        self.reserve_static_run_capacity(run_count);
        self.reserve_static_prepared_payload_capacity(register_payload_count, direct_memory_payload_count, memory_payload_count);
        self.reserve_static_prepared_register_page_vector_capacity(register_page_reserve);
        self.reserve_static_prepared_block_memory_page_vector_capacity(block_memory_page_reserve);
    }

    fn ensure_static_prepared_payload_import_pages(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        for page_group in payload_imports.page_groups.iter().copied() {
            self.ensure_static_prepared_payload_import_page_group(page_group);
        }
    }

    fn ensure_static_prepared_payload_import_page_group(
        &mut self,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
    ) {
        let has_register_payloads = page_group.has_register_payloads();
        let has_block_memory_payloads = page_group.has_block_memory_payloads();
        if has_register_payloads || has_block_memory_payloads {
            ensure_prepared_page(
                self.static_run_pages_mut(page_group.execution_mode),
                page_group.page_index,
                new_prepared_handle_page,
            );
        }
        if has_register_payloads {
            ensure_prepared_page(
                self.prepared_register_payload_pages_mut(page_group.execution_mode),
                page_group.page_index,
                new_prepared_handle_page,
            );
        }
        if has_block_memory_payloads {
            ensure_prepared_page(
                self.prepared_block_memory_entry_pages_mut(page_group.execution_mode),
                page_group.page_index,
                new_prepared_memory_entry_page,
            );
            ensure_prepared_page(
                self.prepared_direct_memory_payload_pages_mut(page_group.execution_mode),
                page_group.page_index,
                new_prepared_handle_page,
            );
            ensure_prepared_page(
                self.prepared_memory_payload_pages_mut(page_group.execution_mode),
                page_group.page_index,
                new_prepared_handle_page,
            );
        }
    }

    #[cfg(test)]
    pub(super) fn stage_static_prepared_payload_imports(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        resolve_bulk_memory_plan_handle: impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) -> GbaMachineArm7tdmiStagedPreparedPayloadImports {
        let mut register_payload_imports = Vec::with_capacity(payload_imports.register_payload_imports.len());
        for payload_import in payload_imports.register_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            register_payload_imports.push(GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
                payload_import,
                import_key: static_prepared_register_import_key(payload_import),
                execution_block_handle: self.stage_static_prepared_payload_import_execution_block_handle(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    payload_import.page_slot(),
                ),
                payload_handle: self.stage_static_prepared_register_payload_import_payload_handle(
                    entry_import.execution_mode(),
                    payload_import.page_slot(),
                    payload_import.payload(),
                ),
            });
        }

        let mut block_memory_payload_imports = Vec::with_capacity(payload_imports.block_memory_payload_imports.len());
        for payload_import in payload_imports.block_memory_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            let bulk_memory_plan_handle = resolve_bulk_memory_plan_handle(entry_import.instruction_address(), entry_import.execution_mode());
            let (memory_payload_handle, selected_memory_entry, selected_memory_effect_layout, selected_exit_contract) = self
                .stage_static_prepared_memory_payload_import_payload_handle(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    entry_import.kind(),
                    entry_import.op_count(),
                    entry_import.memory_effect_layout(),
                    entry_import.exit_contract(),
                    payload_import.page_slot(),
                );
            block_memory_payload_imports.push(GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
                payload_import,
                import_key: static_prepared_block_memory_import_key(payload_import),
                execution_block_handle: self.stage_static_prepared_payload_import_execution_block_handle(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    payload_import.page_slot(),
                ),
                selected_memory_entry,
                selected_memory_effect_layout,
                selected_exit_contract,
                direct_memory_payload_handle: self.stage_static_prepared_direct_memory_payload_import_payload_handle(
                    entry_import.execution_mode(),
                    selected_memory_entry,
                    payload_import.page_slot(),
                    payload_import.direct_memory_payload(),
                ),
                memory_payload_handle,
                bulk_memory_plan_handle: selected_memory_entry_accepts_bulk_memory_plan_handle(selected_memory_entry, bulk_memory_plan_handle)
                    .then_some(bulk_memory_plan_handle)
                    .unwrap_or_else(ArenaHandle::dummy),
            });
        }

        GbaMachineArm7tdmiStagedPreparedPayloadImports::new(register_payload_imports, block_memory_payload_imports)
    }

    pub(super) fn import_static_prepared_payloads_after_capacity_reserve(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        resolve_bulk_memory_plan_handle: impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        self.stage_static_prepared_payload_imports_into_scratch(payload_imports, resolve_bulk_memory_plan_handle);
        self.import_staged_static_prepared_payloads();
    }

    pub(super) fn import_static_prepared_payload_batch_group_after_capacity_reserve(
        &mut self,
        payload_import_batch_group: &GbaMachineArm7tdmiPreparedPayloadImportBatchGroup,
        resolve_bulk_memory_plan_handle: impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        if payload_import_batch_group.summary().is_empty() {
            return;
        }

        self.stage_static_prepared_payload_batch_group_into_scratch(payload_import_batch_group, resolve_bulk_memory_plan_handle);
        self.import_staged_static_prepared_payloads();
    }

    fn stage_static_prepared_payload_imports_into_scratch(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        resolve_bulk_memory_plan_handle: impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        self.prepared_payload_import_staging
            .register_payload_imports
            .reset_with_min_capacity(payload_imports.register_payload_imports.len());
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .reset_with_min_capacity(payload_imports.block_memory_payload_imports.len());
        self.prepared_payload_import_staging
            .page_groups
            .reset_with_min_capacity(payload_imports.page_groups.len());

        for page_group in payload_imports.page_groups.iter().copied() {
            let staged_page_group = self.stage_static_prepared_payload_page_group_into_scratch(payload_imports, page_group, &resolve_bulk_memory_plan_handle);
            self.prepared_payload_import_staging
                .page_groups
                .push(staged_page_group);
        }

        self.stage_unpaged_static_prepared_payload_imports_into_scratch(payload_imports, &resolve_bulk_memory_plan_handle);
    }

    fn stage_static_prepared_payload_batch_group_into_scratch(
        &mut self,
        payload_import_batch_group: &GbaMachineArm7tdmiPreparedPayloadImportBatchGroup,
        resolve_bulk_memory_plan_handle: impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        let summary = payload_import_batch_group.summary();
        self.prepared_payload_import_staging
            .register_payload_imports
            .reset_with_min_capacity(summary.register_payload_count());
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .reset_with_min_capacity(summary.block_memory_payload_count());
        self.prepared_payload_import_staging
            .page_groups
            .reset_with_min_capacity(payload_import_batch_group.page_group_count());

        for payload_imports in payload_import_batch_group
            .payload_import_batches()
            .iter()
            .filter(|payload_imports| !payload_imports.is_empty())
        {
            for page_group in payload_imports.page_groups.iter().copied() {
                let staged_page_group =
                    self.stage_static_prepared_payload_page_group_into_scratch(payload_imports, page_group, &resolve_bulk_memory_plan_handle);
                self.prepared_payload_import_staging
                    .page_groups
                    .push(staged_page_group);
            }
        }

        for payload_imports in payload_import_batch_group
            .payload_import_batches()
            .iter()
            .filter(|payload_imports| !payload_imports.is_empty())
        {
            self.stage_unpaged_static_prepared_payload_imports_into_scratch(payload_imports, &resolve_bulk_memory_plan_handle);
        }
    }

    fn stage_static_prepared_payload_page_group_into_scratch(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
        resolve_bulk_memory_plan_handle: &impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) -> GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup {
        self.ensure_static_prepared_payload_import_page_group(page_group);

        let register_payload_start = self
            .prepared_payload_import_staging
            .register_payload_imports
            .len();
        let block_memory_payload_start = self
            .prepared_payload_import_staging
            .block_memory_payload_imports
            .len();
        for payload_import in payload_imports
            .register_payload_imports_for_page_group(page_group)
            .iter()
            .copied()
        {
            self.stage_static_prepared_register_payload_import_with_ensured_page_slot_into_scratch(payload_import);
        }
        for payload_import in payload_imports
            .block_memory_payload_imports_for_page_group(page_group)
            .iter()
            .copied()
        {
            self.stage_static_prepared_block_memory_payload_import_with_ensured_page_slot_into_scratch(payload_import, resolve_bulk_memory_plan_handle);
        }
        GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup::new(
            page_group,
            register_payload_start,
            self.prepared_payload_import_staging
                .register_payload_imports
                .len()
                .saturating_sub(register_payload_start),
            block_memory_payload_start,
            self.prepared_payload_import_staging
                .block_memory_payload_imports
                .len()
                .saturating_sub(block_memory_payload_start),
        )
    }

    fn stage_unpaged_static_prepared_payload_imports_into_scratch(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        resolve_bulk_memory_plan_handle: &impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        for payload_import in payload_imports
            .unpaged_register_payload_imports()
            .iter()
            .copied()
        {
            self.stage_static_prepared_register_payload_import_into_scratch(payload_import);
        }
        for payload_import in payload_imports
            .unpaged_block_memory_payload_imports()
            .iter()
            .copied()
        {
            self.stage_static_prepared_block_memory_payload_import_into_scratch(payload_import, &resolve_bulk_memory_plan_handle);
        }
    }

    fn stage_static_prepared_register_payload_import_into_scratch(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    ) {
        let entry_import = payload_import.entry_import();
        let staged_payload_import = GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
            payload_import,
            import_key: static_prepared_register_import_key(payload_import),
            execution_block_handle: self.stage_static_prepared_payload_import_execution_block_handle(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                payload_import.page_slot(),
            ),
            payload_handle: self.stage_static_prepared_register_payload_import_payload_handle(
                entry_import.execution_mode(),
                payload_import.page_slot(),
                payload_import.payload(),
            ),
        };
        self.prepared_payload_import_staging
            .register_payload_imports
            .push(staged_payload_import);
    }

    fn stage_static_prepared_register_payload_import_with_ensured_page_slot_into_scratch(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    ) {
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            self.stage_static_prepared_register_payload_import_into_scratch(payload_import);
            return;
        };

        let entry_import = payload_import.entry_import();
        let staged_payload_import = GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
            payload_import,
            import_key: static_prepared_register_import_key(payload_import),
            execution_block_handle: self.static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(
                entry_import.execution_mode(),
                page_index,
                slot_index,
            ),
            payload_handle: self.stage_static_prepared_register_payload_import_payload_handle_with_ensured_page_slot(
                entry_import.execution_mode(),
                page_index,
                slot_index,
                payload_import.payload(),
            ),
        };
        self.prepared_payload_import_staging
            .register_payload_imports
            .push(staged_payload_import);
    }

    fn stage_static_prepared_block_memory_payload_import_into_scratch(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
        resolve_bulk_memory_plan_handle: &impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        let entry_import = payload_import.entry_import();
        let bulk_memory_plan_handle = resolve_bulk_memory_plan_handle(entry_import.instruction_address(), entry_import.execution_mode());
        let (memory_payload_handle, selected_memory_entry, selected_memory_effect_layout, selected_exit_contract) = self
            .stage_static_prepared_memory_payload_import_payload_handle(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                entry_import.memory_effect_layout(),
                entry_import.exit_contract(),
                payload_import.page_slot(),
            );
        let staged_payload_import = GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
            payload_import,
            import_key: static_prepared_block_memory_import_key(payload_import),
            execution_block_handle: self.stage_static_prepared_payload_import_execution_block_handle(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                payload_import.page_slot(),
            ),
            selected_memory_entry,
            selected_memory_effect_layout,
            selected_exit_contract,
            direct_memory_payload_handle: self.stage_static_prepared_direct_memory_payload_import_payload_handle(
                entry_import.execution_mode(),
                selected_memory_entry,
                payload_import.page_slot(),
                payload_import.direct_memory_payload(),
            ),
            memory_payload_handle,
            bulk_memory_plan_handle: selected_memory_entry_accepts_bulk_memory_plan_handle(selected_memory_entry, bulk_memory_plan_handle)
                .then_some(bulk_memory_plan_handle)
                .unwrap_or_else(ArenaHandle::dummy),
        };
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .push(staged_payload_import);
    }

    fn stage_static_prepared_block_memory_payload_import_with_ensured_page_slot_into_scratch(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
        resolve_bulk_memory_plan_handle: &impl Fn(u32, ArmExecutionMode) -> ArenaHandle,
    ) {
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            self.stage_static_prepared_block_memory_payload_import_into_scratch(payload_import, resolve_bulk_memory_plan_handle);
            return;
        };

        let entry_import = payload_import.entry_import();
        let bulk_memory_plan_handle = resolve_bulk_memory_plan_handle(entry_import.instruction_address(), entry_import.execution_mode());
        let (memory_payload_handle, selected_memory_entry, selected_memory_effect_layout, selected_exit_contract) = self
            .stage_static_prepared_memory_payload_import_payload_handle_with_ensured_page_slot(
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                entry_import.memory_effect_layout(),
                entry_import.exit_contract(),
                page_index,
                slot_index,
            );
        let staged_payload_import = GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
            payload_import,
            import_key: static_prepared_block_memory_import_key(payload_import),
            execution_block_handle: self.static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(
                entry_import.execution_mode(),
                page_index,
                slot_index,
            ),
            selected_memory_entry,
            selected_memory_effect_layout,
            selected_exit_contract,
            direct_memory_payload_handle: self.stage_static_prepared_direct_memory_payload_import_payload_handle_with_ensured_page_slot(
                entry_import.execution_mode(),
                selected_memory_entry,
                page_index,
                slot_index,
                payload_import.direct_memory_payload(),
            ),
            memory_payload_handle,
            bulk_memory_plan_handle: selected_memory_entry_accepts_bulk_memory_plan_handle(selected_memory_entry, bulk_memory_plan_handle)
                .then_some(bulk_memory_plan_handle)
                .unwrap_or_else(ArenaHandle::dummy),
        };
        self.prepared_payload_import_staging
            .block_memory_payload_imports
            .push(staged_payload_import);
    }

    fn import_staged_static_prepared_payloads(&mut self) {
        let register_payload_count = self
            .prepared_payload_import_staging
            .register_payload_imports
            .len();
        let block_memory_payload_count = self
            .prepared_payload_import_staging
            .block_memory_payload_imports
            .len();
        let page_group_count = self.prepared_payload_import_staging.page_groups.len();
        let mut register_unpaged_start = 0usize;
        let mut block_memory_unpaged_start = 0usize;
        for page_group_index in 0..page_group_count {
            let page_group = self.prepared_payload_import_staging.page_groups.as_slice()[page_group_index];
            register_unpaged_start = register_unpaged_start.max(page_group.register_payload_end());
            block_memory_unpaged_start = block_memory_unpaged_start.max(page_group.block_memory_payload_end());
            self.import_staged_static_prepared_payload_page_group(page_group);
        }
        self.import_staged_static_prepared_payload_range(
            register_unpaged_start,
            register_payload_count.saturating_sub(register_unpaged_start),
            block_memory_unpaged_start,
            block_memory_payload_count.saturating_sub(block_memory_unpaged_start),
        );
    }

    fn import_staged_static_prepared_payload_page_group(
        &mut self,
        page_group: GbaMachineArm7tdmiStagedPreparedPayloadImportPageGroup,
    ) {
        self.import_staged_static_prepared_payload_range(
            page_group.register_payload_start,
            page_group.register_payload_count,
            page_group.block_memory_payload_start,
            page_group.block_memory_payload_count,
        );
    }

    fn import_staged_static_prepared_payload_range(
        &mut self,
        register_payload_start: usize,
        register_payload_count: usize,
        block_memory_payload_start: usize,
        block_memory_payload_count: usize,
    ) {
        let register_payload_end = register_payload_start.saturating_add(register_payload_count);
        let block_memory_payload_end = block_memory_payload_start.saturating_add(block_memory_payload_count);
        if block_memory_payload_count == 0 {
            for register_payload_index in register_payload_start..register_payload_end {
                let payload_import = self
                    .prepared_payload_import_staging
                    .register_payload_imports
                    .as_slice()[register_payload_index];
                self.import_static_prepared_register_payload_entry(payload_import);
            }
            return;
        }
        if register_payload_count == 0 {
            for block_memory_payload_index in block_memory_payload_start..block_memory_payload_end {
                let payload_import = self
                    .prepared_payload_import_staging
                    .block_memory_payload_imports
                    .as_slice()[block_memory_payload_index];
                self.import_static_prepared_block_memory_payload_entry(payload_import);
            }
            return;
        }

        let mut register_payload_index = register_payload_start;
        let mut block_memory_payload_index = block_memory_payload_start;
        while register_payload_index < register_payload_end && block_memory_payload_index < block_memory_payload_end {
            let register_payload_import = self
                .prepared_payload_import_staging
                .register_payload_imports
                .as_slice()[register_payload_index];
            let block_memory_payload_import = self
                .prepared_payload_import_staging
                .block_memory_payload_imports
                .as_slice()[block_memory_payload_index];
            if block_memory_payload_import.import_key() <= register_payload_import.import_key() {
                self.import_static_prepared_block_memory_payload_entry(block_memory_payload_import);
                block_memory_payload_index += 1;
            } else {
                self.import_static_prepared_register_payload_entry(register_payload_import);
                register_payload_index += 1;
            }
        }
        while register_payload_index < register_payload_end {
            let payload_import = self
                .prepared_payload_import_staging
                .register_payload_imports
                .as_slice()[register_payload_index];
            self.import_static_prepared_register_payload_entry(payload_import);
            register_payload_index += 1;
        }
        while block_memory_payload_index < block_memory_payload_end {
            let payload_import = self
                .prepared_payload_import_staging
                .block_memory_payload_imports
                .as_slice()[block_memory_payload_index];
            self.import_static_prepared_block_memory_payload_entry(payload_import);
            block_memory_payload_index += 1;
        }
    }

    fn import_static_prepared_register_payload_entry(
        &mut self,
        staged_payload_import: GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport,
    ) {
        let payload_import = staged_payload_import.payload_import();
        let entry_import = payload_import.entry_import();
        if let Some(run) = GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(entry_import.op_count()) {
            if payload_import.page_slot().is_some() {
                self.attach_static_prepared_register_payload_entry(
                    run,
                    staged_payload_import.execution_block_handle(),
                    staged_payload_import.payload_handle(),
                    entry_import.exit_contract(),
                );
            } else {
                self.record_unpaged_static_prepared_register_payload_entry(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    run,
                    payload_import.payload(),
                );
            }
        }
    }

    fn import_static_prepared_block_memory_payload_entry(
        &mut self,
        staged_payload_import: GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport,
    ) {
        let payload_import = staged_payload_import.payload_import();
        let entry_import = payload_import.entry_import();
        if payload_import.page_slot().is_some() {
            self.attach_static_prepared_block_memory_payload_entry(
                staged_payload_import.execution_block_handle(),
                staged_payload_import.selected_memory_entry(),
                staged_payload_import.selected_memory_effect_layout(),
                staged_payload_import.selected_exit_contract(),
                staged_payload_import.direct_memory_payload_handle(),
                staged_payload_import.memory_payload_handle(),
                staged_payload_import.bulk_memory_plan_handle(),
            );
        } else {
            self.record_unpaged_static_prepared_block_memory_payload_entry(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                entry_import.memory_effect_layout(),
                entry_import.exit_contract(),
                payload_import.direct_memory_payload(),
            );
        }
    }

    fn stage_static_prepared_payload_import_execution_block_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
    ) -> ArenaHandle {
        let Some((page_index, slot_index)) = page_slot else {
            return ArenaHandle::dummy();
        };
        self.static_run_page_execution_block_handle_for_page_slot_for_recording(instruction_address, execution_mode, page_index, slot_index)
            .unwrap_or_else(ArenaHandle::dummy)
    }

    fn stage_static_prepared_register_payload_import_payload_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }
        let Some((page_index, slot_index)) = page_slot else {
            return ArenaHandle::dummy();
        };
        self.record_static_prepared_register_effect_payload_page_slot(execution_mode, page_index, slot_index, payload, ArenaHandle::dummy())
    }

    fn stage_static_prepared_register_payload_import_payload_handle_with_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }
        self.record_static_prepared_register_effect_payload_ensured_page_slot(execution_mode, page_index, slot_index, payload)
    }

    fn stage_static_prepared_direct_memory_payload_import_payload_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if !selected_memory_entry_accepts_direct_memory_payload(selected_memory_entry, direct_memory_payload) {
            if let Some((page_index, slot_index)) = page_slot {
                self.clear_static_prepared_direct_memory_effect_payload_page_slot(execution_mode, page_index, slot_index);
            }
            return ArenaHandle::dummy();
        }
        let Some((page_index, slot_index)) = page_slot else {
            return ArenaHandle::dummy();
        };
        self.record_static_prepared_direct_memory_effect_payload_page_slot(execution_mode, page_index, slot_index, direct_memory_payload, ArenaHandle::dummy())
    }

    fn stage_static_prepared_direct_memory_payload_import_payload_handle_with_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        page_index: usize,
        slot_index: usize,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if !selected_memory_entry_accepts_direct_memory_payload(selected_memory_entry, direct_memory_payload) {
            self.clear_static_prepared_direct_memory_effect_payload_page_slot(execution_mode, page_index, slot_index);
            return ArenaHandle::dummy();
        }
        self.record_static_prepared_direct_memory_effect_payload_ensured_page_slot(execution_mode, page_index, slot_index, direct_memory_payload)
    }

    fn stage_static_prepared_memory_payload_import_payload_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
    ) -> (
        ArenaHandle,
        GbaMachineArm7tdmiPreparedMemoryEntry,
        EffectGraphMemoryEffectLayout,
        EffectGraphPreparedExitContract,
    ) {
        let Some((page_index, slot_index)) = page_slot else {
            return (
                ArenaHandle::dummy(),
                GbaMachineArm7tdmiPreparedMemoryEntry::default(),
                EffectGraphMemoryEffectLayout::none(),
                EffectGraphPreparedExitContract::none(),
            );
        };
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let selected_entry = self.select_static_prepared_memory_entry_for_page_slot(
            instruction_address,
            execution_mode,
            page_index,
            slot_index,
            incoming_entry,
            memory_effect_layout,
        );
        self.record_static_prepared_memory_entry_page_slot(execution_mode, page_index, slot_index, selected_entry);
        if selected_entry != incoming_entry {
            let selected_payload = self.prepared_memory_effect_payload_for_page_slot(instruction_address, execution_mode, page_index, slot_index);
            return (
                ArenaHandle::dummy(),
                selected_entry,
                selected_payload.memory_effect_layout(),
                selected_payload.exit_contract(),
            );
        }
        let payload = GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract);
        let payload_handle = self.record_static_prepared_memory_effect_payload_page_slot(execution_mode, page_index, slot_index, payload, ArenaHandle::dummy());
        (payload_handle, selected_entry, memory_effect_layout, exit_contract)
    }

    fn stage_static_prepared_memory_payload_import_payload_handle_with_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        page_index: usize,
        slot_index: usize,
    ) -> (
        ArenaHandle,
        GbaMachineArm7tdmiPreparedMemoryEntry,
        EffectGraphMemoryEffectLayout,
        EffectGraphPreparedExitContract,
    ) {
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let selected_entry =
            self.select_static_prepared_memory_entry_for_ensured_page_slot(execution_mode, page_index, slot_index, incoming_entry, memory_effect_layout);
        self.record_static_prepared_memory_entry_ensured_page_slot(execution_mode, page_index, slot_index, selected_entry);
        if selected_entry != incoming_entry {
            let selected_payload = self.prepared_memory_effect_payload_for_ensured_page_slot(execution_mode, page_index, slot_index);
            return (
                ArenaHandle::dummy(),
                selected_entry,
                selected_payload.memory_effect_layout(),
                selected_payload.exit_contract(),
            );
        }
        let payload = GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract);
        let payload_handle = self.record_static_prepared_memory_effect_payload_ensured_page_slot(execution_mode, page_index, slot_index, payload);
        (payload_handle, selected_entry, memory_effect_layout, exit_contract)
    }

    fn reserve_static_prepared_register_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        self.materialize_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);

        let static_prepared = self.static_prepared_mut();
        page_reserve.reserve_vecs(
            &mut static_prepared.arm_prepared_register_payload_pages,
            &mut static_prepared.thumb_prepared_register_payload_pages,
        );
    }

    fn reserve_static_prepared_block_memory_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        self.materialize_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);

        let static_prepared = self.static_prepared_mut();
        page_reserve.reserve_vecs(
            &mut static_prepared.arm_prepared_block_memory_entry_pages,
            &mut static_prepared.thumb_prepared_block_memory_entry_pages,
        );
        page_reserve.reserve_vecs(
            &mut static_prepared.arm_prepared_direct_memory_payload_pages,
            &mut static_prepared.thumb_prepared_direct_memory_payload_pages,
        );
        page_reserve.reserve_vecs(
            &mut static_prepared.arm_prepared_memory_payload_pages,
            &mut static_prepared.thumb_prepared_memory_payload_pages,
        );
    }

    #[cfg(test)]
    pub(super) fn record_static_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        self.record_local_static_run(instruction_address, execution_mode, run);
    }

    pub(super) fn record_local_static_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        self.record_static_run_page_entry(instruction_address, execution_mode, run);
        if prepared_register_entry_page_slot(instruction_address, execution_mode).is_some() {
            return;
        }

        self.record_unpaged_static_run(instruction_address, execution_mode, run);
    }

    fn record_unpaged_static_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        self.materialize_shared_static_prepared_image_for_mutation();
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        match self.keys.binary_search(&key) {
            Ok(block_index) => {
                let execution_block_handle = self.execution_block_handles[block_index];
                self.execution_block_arena_mut()
                    .get_mut(execution_block_handle)
                    .record_run(run);
            }
            Err(block_index) => {
                let execution_block_handle = self
                    .execution_block_arena_mut()
                    .insert(GbaMachineArm7tdmiExecutionBlock::from_run(run));
                self.keys.insert(block_index, key);
                self.execution_block_handles
                    .insert(block_index, execution_block_handle);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn static_runs(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiExecutionBlock {
        self.execution_block(self.static_run_handle(instruction_address, execution_mode))
    }

    pub(super) fn static_run_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> ArenaHandle {
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) {
            return self
                .static_run_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .map(|page| page[slot_index])
                .unwrap_or_else(ArenaHandle::dummy);
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        self.static_run_keys()
            .binary_search(&key)
            .ok()
            .and_then(|block_index| self.static_run_handles().get(block_index))
            .copied()
            .unwrap_or_else(ArenaHandle::dummy)
    }

    #[cfg(test)]
    fn static_prepared_execution_block_span(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        if max_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        }

        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        };
        let Some(page) = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
        else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        };
        let first_handle = page[slot_index];
        self.static_prepared_execution_block_span_from_handle(instruction_address, execution_mode, first_handle, max_count)
    }

    pub(super) fn static_prepared_execution_block_span_from_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_handle: ArenaHandle,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        if max_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        }
        if !self.execution_block_arena().is_valid_handle(first_handle) {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        }
        let first_candidate = self.prepared_static_entry_span_candidate_for_handle(first_handle, instruction_address, execution_mode, 0);
        let first_member = first_candidate.member;
        let first_op_count = first_member.op_count();
        if first_op_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::default();
        }
        if !Self::prepared_static_entry_exit_contract_is_fallthrough(instruction_address, execution_mode, first_op_count, first_candidate.exit_contract) {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::from_first_member(first_member);
        }

        let mut span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::from_first_member(first_member);
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return span;
        };
        let Some(page) = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
        else {
            return span;
        };
        let mut span_op_count = first_op_count;
        while span.count() < max_count {
            let next_slot_index = slot_index.saturating_add(span_op_count as usize);
            if next_slot_index >= page.len() {
                break;
            }

            let next_handle = page[next_slot_index];
            if !self.execution_block_arena().is_valid_handle(next_handle) {
                break;
            }
            let next_instruction_address = instruction_address.wrapping_add(u32::from(span_op_count) * u32::from(execution_mode.instruction_width_bytes()));
            let next_candidate = self.prepared_static_entry_span_candidate_for_handle(next_handle, next_instruction_address, execution_mode, span_op_count);
            let next_member = next_candidate.member;
            let next_op_count = next_member.op_count();
            if next_op_count == 0 {
                break;
            }
            if !Self::prepared_static_entry_exit_contract_is_fallthrough(next_instruction_address, execution_mode, next_op_count, next_candidate.exit_contract)
            {
                if Self::prepared_static_entry_exit_contract_is_dynamic_terminal(
                    next_instruction_address,
                    execution_mode,
                    next_op_count,
                    next_candidate.exit_contract,
                ) {
                    span.push_member(next_member);
                }
                break;
            }

            if !span.push_member(next_member) {
                break;
            }
            let Some(next_span_op_count) = span_op_count.checked_add(next_op_count) else {
                break;
            };
            span_op_count = next_span_op_count;
        }

        span
    }

    fn prepared_static_entry_span_candidate_for_handle(
        &self,
        execution_block_handle: ArenaHandle,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        block_op_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
        let execution_block = self.execution_block(execution_block_handle);
        let op_count = execution_block.prepared_static_entry_op_count();
        let backend_kind = if execution_block.has_prepared_memory_entry() {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory
        } else {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
        };
        let memory_entry_kind = execution_block.prepared_memory_entry().kind();
        let memory_effect_layout = execution_block.prepared_static_entry_memory_effect_layout();
        let exit_contract = execution_block.prepared_static_entry_exit_contract();
        let descriptor_instruction_count = Self::prepared_static_entry_descriptor_instruction_count_for_exit_contract(exit_contract, op_count);
        let static_exit_program_counter =
            Self::prepared_static_entry_static_exit_program_counter_for_exit_contract(exit_contract, instruction_address, execution_mode, op_count);
        let member = GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::new(
            execution_block_handle,
            execution_block.prepared_register_payload_handle(),
            execution_block.prepared_direct_memory_payload_handle(),
            execution_block.prepared_memory_payload_handle(),
            execution_block.prepared_bulk_memory_plan_handle(),
            backend_kind,
            memory_entry_kind,
            memory_effect_layout,
            exit_contract,
            block_op_offset,
            instruction_address,
            execution_mode,
            op_count,
            descriptor_instruction_count,
            static_exit_program_counter,
        );
        GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate { member, exit_contract }
    }

    #[cfg(test)]
    fn prepared_static_entry_op_count_for_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> u16 {
        self.execution_block(execution_block_handle)
            .prepared_static_entry_op_count()
    }

    const fn prepared_static_entry_descriptor_instruction_count_for_exit_contract(
        exit_contract: EffectGraphPreparedExitContract,
        op_count: u16,
    ) -> u16 {
        if op_count == 0 {
            return 0;
        }
        if exit_contract.has_dynamic_exit() {
            op_count.saturating_add(1)
        } else {
            op_count
        }
    }

    fn prepared_static_entry_static_exit_program_counter_for_exit_contract(
        exit_contract: EffectGraphPreparedExitContract,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) -> u32 {
        let fallback = u32::try_from(static_fallthrough_program_counter_for_prepared_entry(
            instruction_address,
            execution_mode,
            op_count,
        ))
        .unwrap_or_else(|_| instruction_address.wrapping_add(u32::from(op_count).saturating_mul(execution_mode.instruction_width_bytes())));
        if !exit_contract.is_static_fallthrough() {
            return fallback;
        }
        u32::try_from(exit_contract.fallthrough_program_counter()).unwrap_or(fallback)
    }

    fn prepared_static_entry_exit_contract_is_fallthrough(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> bool {
        if op_count == 0 {
            return false;
        }

        if exit_contract.is_noop() {
            return true;
        }
        exit_contract.is_static_fallthrough()
            && exit_contract.fallthrough_program_counter()
                == static_fallthrough_program_counter_for_prepared_entry(instruction_address, execution_mode, op_count)
    }

    fn prepared_static_entry_exit_contract_is_dynamic_terminal(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> bool {
        if op_count == 0 {
            return false;
        }

        if !exit_contract.has_dynamic_exit() {
            return false;
        }

        exit_contract.terminal_instruction_address()
            == u64::from(instruction_address).saturating_add(u64::from(op_count).saturating_mul(u64::from(execution_mode.instruction_width_bytes())))
    }

    pub(super) fn execution_block(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiExecutionBlock {
        *self.execution_block_arena().get(execution_block_handle)
    }

    #[cfg(test)]
    pub(super) fn prepared_register_entry_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.prepared_register_effect_payload(instruction_address, execution_mode)
            .op_count()
    }

    #[cfg(test)]
    pub(super) fn prepared_register_effect_payload(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        if let Some(payload_handle) = self.prepared_register_payload_page_handle(instruction_address, execution_mode) {
            return *self
                .static_prepared()
                .prepared_register_payload_arena
                .get(payload_handle);
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared();
        static_prepared
            .prepared_register_payload_keys
            .binary_search(&key)
            .ok()
            .and_then(|payload_index| {
                static_prepared
                    .prepared_register_payload_handles
                    .get(payload_index)
            })
            .map(|payload_handle| {
                *static_prepared
                    .prepared_register_payload_arena
                    .get(*payload_handle)
            })
            .unwrap_or_default()
    }

    pub(super) fn prepared_register_effect_payload_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        *self
            .static_prepared()
            .prepared_register_payload_arena
            .get(payload_handle)
    }

    #[cfg(test)]
    pub(super) fn record_static_prepared_register_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) {
        if payload.op_count() == 0 {
            return;
        }
        let op_count = payload.op_count();
        let exit_contract = payload.exit_contract();
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) {
            let payload_handle =
                self.record_static_prepared_register_effect_payload_page_slot(execution_mode, page_index, slot_index, payload, ArenaHandle::dummy());
            self.record_static_prepared_register_payload_execution_block_handle(instruction_address, execution_mode, payload_handle, op_count, exit_contract);
            return;
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared_mut();
        let payload_handle = match static_prepared
            .prepared_register_payload_keys
            .binary_search(&key)
        {
            Ok(payload_index) => {
                let payload_handle = static_prepared.prepared_register_payload_handles[payload_index];
                *static_prepared
                    .prepared_register_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            Err(payload_index) => {
                let payload_handle = static_prepared.prepared_register_payload_arena.insert(payload);
                static_prepared
                    .prepared_register_payload_keys
                    .insert(payload_index, key);
                static_prepared
                    .prepared_register_payload_handles
                    .insert(payload_index, payload_handle);
                payload_handle
            }
        };
        self.record_static_prepared_register_payload_execution_block_handle(instruction_address, execution_mode, payload_handle, op_count, exit_contract);
    }

    pub(super) fn attach_static_prepared_register_payload_entry(
        &mut self,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }
        let execution_block = self.execution_block_arena_mut().get_mut(execution_block_handle);
        execution_block.record_run(run);
        if !payload_handle.is_dummy() {
            execution_block.record_prepared_register_payload_handle(payload_handle, run.op_count(), exit_contract);
        }
    }

    pub(super) fn record_unpaged_static_prepared_register_payload_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) {
        if payload.op_count() == 0 {
            return;
        }
        self.record_unpaged_static_run(instruction_address, execution_mode, run);
        self.record_unpaged_static_prepared_register_effect_payload(instruction_address, execution_mode, payload);
    }

    fn record_unpaged_static_prepared_register_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared_mut();
        match static_prepared
            .prepared_register_payload_keys
            .binary_search(&key)
        {
            Ok(payload_index) => {
                let payload_handle = static_prepared.prepared_register_payload_handles[payload_index];
                *static_prepared
                    .prepared_register_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            Err(payload_index) => {
                let payload_handle = static_prepared.prepared_register_payload_arena.insert(payload);
                static_prepared
                    .prepared_register_payload_keys
                    .insert(payload_index, key);
                static_prepared
                    .prepared_register_payload_handles
                    .insert(payload_index, payload_handle);
                payload_handle
            }
        }
    }

    fn record_static_prepared_register_effect_payload_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
        assigned_payload_handle: ArenaHandle,
    ) -> ArenaHandle {
        if self
            .static_prepared()
            .prepared_register_payload_arena
            .is_valid_handle(assigned_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_register_payload_arena
                .get_mut(assigned_payload_handle) = payload;
            self.record_prepared_register_payload_page_slot_handle(execution_mode, page_index, slot_index, assigned_payload_handle);
            return assigned_payload_handle;
        }

        let payload_handle = match self
            .prepared_register_payload_page_slot_handle(execution_mode, page_index, slot_index)
            .filter(|payload_handle| !payload_handle.is_dummy())
        {
            Some(payload_handle) => {
                *self
                    .static_prepared_mut()
                    .prepared_register_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            None => self
                .static_prepared_mut()
                .prepared_register_payload_arena
                .insert(payload),
        };
        self.record_prepared_register_payload_page_slot_handle(execution_mode, page_index, slot_index, payload_handle);
        payload_handle
    }

    fn record_static_prepared_register_effect_payload_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        let existing_payload_handle = {
            let page = self
                .prepared_register_payload_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .expect("prepared register payload page exists for ensured import page group");
            page[slot_index]
        };

        if !existing_payload_handle.is_dummy() {
            *self
                .static_prepared_mut()
                .prepared_register_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        let payload_handle = self
            .static_prepared_mut()
            .prepared_register_payload_arena
            .insert(payload);
        let page = self.prepared_register_payload_pages_mut(execution_mode)[page_index]
            .as_mut()
            .expect("prepared register payload page exists for ensured import page group");
        page[slot_index] = payload_handle;
        payload_handle
    }

    #[cfg(test)]
    fn record_static_prepared_register_payload_execution_block_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload_handle: ArenaHandle,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if payload_handle.is_dummy() {
            return;
        }
        let Some(execution_block_handle) = self.static_run_page_execution_block_handle_for_recording(instruction_address, execution_mode) else {
            return;
        };
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_prepared_register_payload_handle(payload_handle, op_count, exit_contract);
    }

    #[cfg(test)]
    fn prepared_register_payload_page_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        self.prepared_register_payload_page_slot_handle(execution_mode, page_index, slot_index)
    }

    fn prepared_register_payload_page_slot_handle(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> Option<ArenaHandle> {
        self.prepared_register_payload_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
    }

    fn record_prepared_register_payload_page_slot_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload_handle: ArenaHandle,
    ) {
        let pages = self.prepared_register_payload_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_handle_page);
        let page = pages[page_index]
            .as_mut()
            .expect("prepared register payload page exists after ensure");
        page[slot_index] = payload_handle;
    }

    fn prepared_register_payload_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.static_prepared().arm_prepared_register_payload_pages,
            ArmExecutionMode::Thumb => &self.static_prepared().thumb_prepared_register_payload_pages,
        }
    }

    fn prepared_register_payload_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.static_prepared_mut().arm_prepared_register_payload_pages,
            ArmExecutionMode::Thumb => &mut self.static_prepared_mut().thumb_prepared_register_payload_pages,
        }
    }

    #[cfg(test)]
    pub(super) fn prepared_direct_memory_effect_payload(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        if let Some(payload_handle) = self.prepared_direct_memory_payload_page_handle(instruction_address, execution_mode) {
            return *self
                .static_prepared()
                .prepared_direct_memory_payload_arena
                .get(payload_handle);
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared();
        static_prepared
            .prepared_direct_memory_payload_keys
            .binary_search(&key)
            .ok()
            .and_then(|payload_index| {
                static_prepared
                    .prepared_direct_memory_payload_handles
                    .get(payload_index)
            })
            .map(|payload_handle| {
                *static_prepared
                    .prepared_direct_memory_payload_arena
                    .get(*payload_handle)
            })
            .unwrap_or_default()
    }

    pub(super) fn prepared_direct_memory_effect_payload_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        *self
            .static_prepared()
            .prepared_direct_memory_payload_arena
            .get(payload_handle)
    }

    #[cfg(test)]
    pub(super) fn record_static_prepared_direct_memory_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) {
        if payload.op_count() == 0 {
            return;
        }
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) {
            let payload_handle =
                self.record_static_prepared_direct_memory_effect_payload_page_slot(execution_mode, page_index, slot_index, payload, ArenaHandle::dummy());
            self.record_static_prepared_direct_memory_payload_execution_block_handle(instruction_address, execution_mode, payload_handle);
            return;
        }

        self.record_unpaged_static_prepared_direct_memory_effect_payload(instruction_address, execution_mode, payload);
    }

    fn record_unpaged_static_prepared_direct_memory_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared_mut();
        match static_prepared
            .prepared_direct_memory_payload_keys
            .binary_search(&key)
        {
            Ok(payload_index) => {
                let payload_handle = static_prepared.prepared_direct_memory_payload_handles[payload_index];
                *static_prepared
                    .prepared_direct_memory_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            Err(payload_index) => {
                let payload_handle = static_prepared
                    .prepared_direct_memory_payload_arena
                    .insert(payload);
                static_prepared
                    .prepared_direct_memory_payload_keys
                    .insert(payload_index, key);
                static_prepared
                    .prepared_direct_memory_payload_handles
                    .insert(payload_index, payload_handle);
                payload_handle
            }
        }
    }

    fn clear_unpaged_static_prepared_direct_memory_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared_mut();
        if let Ok(payload_index) = static_prepared
            .prepared_direct_memory_payload_keys
            .binary_search(&key)
        {
            static_prepared
                .prepared_direct_memory_payload_keys
                .remove(payload_index);
            static_prepared
                .prepared_direct_memory_payload_handles
                .remove(payload_index);
        }
    }

    fn record_static_prepared_direct_memory_effect_payload_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        assigned_payload_handle: ArenaHandle,
    ) -> ArenaHandle {
        if self
            .static_prepared()
            .prepared_direct_memory_payload_arena
            .is_valid_handle(assigned_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_direct_memory_payload_arena
                .get_mut(assigned_payload_handle) = payload;
            self.record_prepared_direct_memory_payload_page_slot_handle(execution_mode, page_index, slot_index, assigned_payload_handle);
            return assigned_payload_handle;
        }

        let payload_handle = match self
            .prepared_direct_memory_payload_page_slot_handle(execution_mode, page_index, slot_index)
            .filter(|payload_handle| !payload_handle.is_dummy())
        {
            Some(payload_handle) => {
                *self
                    .static_prepared_mut()
                    .prepared_direct_memory_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            None => self
                .static_prepared_mut()
                .prepared_direct_memory_payload_arena
                .insert(payload),
        };
        self.record_prepared_direct_memory_payload_page_slot_handle(execution_mode, page_index, slot_index, payload_handle);
        payload_handle
    }

    fn record_static_prepared_direct_memory_effect_payload_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        let existing_payload_handle = {
            let page = self
                .prepared_direct_memory_payload_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .expect("prepared direct-memory payload page exists for ensured import page group");
            page[slot_index]
        };

        if !existing_payload_handle.is_dummy() {
            *self
                .static_prepared_mut()
                .prepared_direct_memory_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        let payload_handle = self
            .static_prepared_mut()
            .prepared_direct_memory_payload_arena
            .insert(payload);
        let page = self.prepared_direct_memory_payload_pages_mut(execution_mode)[page_index]
            .as_mut()
            .expect("prepared direct-memory payload page exists for ensured import page group");
        page[slot_index] = payload_handle;
        payload_handle
    }

    fn clear_static_prepared_direct_memory_effect_payload_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) {
        let pages = match execution_mode {
            ArmExecutionMode::Arm => {
                &mut self
                    .static_prepared_mut()
                    .arm_prepared_direct_memory_payload_pages
            }
            ArmExecutionMode::Thumb => {
                &mut self
                    .static_prepared_mut()
                    .thumb_prepared_direct_memory_payload_pages
            }
        };
        if let Some(page) = pages.get_mut(page_index).and_then(Option::as_mut) {
            page[slot_index] = ArenaHandle::dummy();
        }
    }

    #[cfg(test)]
    fn record_static_prepared_direct_memory_payload_execution_block_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy() {
            return;
        }
        let Some(execution_block_handle) = self.static_run_page_execution_block_handle_for_recording(instruction_address, execution_mode) else {
            return;
        };
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_prepared_direct_memory_payload_handle(payload_handle);
    }

    #[cfg(test)]
    fn prepared_direct_memory_payload_page_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        self.prepared_direct_memory_payload_page_slot_handle(execution_mode, page_index, slot_index)
    }

    fn prepared_direct_memory_payload_page_slot_handle(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> Option<ArenaHandle> {
        self.prepared_direct_memory_payload_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
    }

    fn record_prepared_direct_memory_payload_page_slot_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload_handle: ArenaHandle,
    ) {
        let pages = self.prepared_direct_memory_payload_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_handle_page);
        let page = pages[page_index]
            .as_mut()
            .expect("prepared direct-memory payload page exists after ensure");
        page[slot_index] = payload_handle;
    }

    fn prepared_direct_memory_payload_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.static_prepared().arm_prepared_direct_memory_payload_pages,
            ArmExecutionMode::Thumb => {
                &self
                    .static_prepared()
                    .thumb_prepared_direct_memory_payload_pages
            }
        }
    }

    fn prepared_direct_memory_payload_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => {
                &mut self
                    .static_prepared_mut()
                    .arm_prepared_direct_memory_payload_pages
            }
            ArmExecutionMode::Thumb => {
                &mut self
                    .static_prepared_mut()
                    .thumb_prepared_direct_memory_payload_pages
            }
        }
    }

    #[cfg(test)]
    pub(super) fn prepared_memory_entry(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return GbaMachineArm7tdmiPreparedMemoryEntry::default();
        };
        self.prepared_block_memory_entry_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| GbaMachineArm7tdmiPreparedMemoryEntry::from_packed(page[slot_index]))
            .unwrap_or_default()
    }

    pub(super) fn prepared_static_entry_is_runtime_suppressed(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.prepared_static_runtime_feedback
            .entry_is_runtime_suppressed(instruction_address, execution_mode)
    }

    pub(super) fn prepared_static_runtime_min_cycle_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        self.prepared_static_runtime_feedback
            .runtime_min_cycle_count(instruction_address, execution_mode)
    }

    #[cfg(test)]
    pub(super) fn prepared_static_runtime_feedback_pages_are_materialized(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.prepared_static_runtime_feedback
            .entry_pages_are_materialized(instruction_address, execution_mode)
    }

    pub(super) fn record_prepared_static_entry_runtime_reject(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_reject(instruction_address, execution_mode);
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_until_suppressed(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_reject_until_suppressed(instruction_address, execution_mode);
    }

    pub(super) fn record_prepared_static_entry_runtime_success(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_success(instruction_address, execution_mode, cycle_count);
    }

    pub(super) fn record_prepared_static_entry_runtime_cycle_floor(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        cycle_count: u32,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_cycle_floor(instruction_address, execution_mode, cycle_count);
    }

    fn select_static_prepared_memory_entry_for_page_slot(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        incoming_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        incoming_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let existing_entry = self
            .prepared_block_memory_entry_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| GbaMachineArm7tdmiPreparedMemoryEntry::from_packed(page[slot_index]))
            .unwrap_or_default();
        let existing_payload = self.prepared_memory_effect_payload_for_page_slot(instruction_address, execution_mode, page_index, slot_index);
        select_static_prepared_memory_entry(existing_entry, existing_payload, incoming_entry, incoming_layout)
    }

    fn select_static_prepared_memory_entry_for_ensured_page_slot(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        incoming_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        incoming_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let page = self
            .prepared_block_memory_entry_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .expect("prepared memory entry page exists for ensured import page group");
        let existing_entry = GbaMachineArm7tdmiPreparedMemoryEntry::from_packed(page[slot_index]);
        let existing_payload = self.prepared_memory_effect_payload_for_ensured_page_slot(execution_mode, page_index, slot_index);
        select_static_prepared_memory_entry(existing_entry, existing_payload, incoming_entry, incoming_layout)
    }

    fn record_static_prepared_memory_entry_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        selected_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    ) {
        let pages = self.prepared_block_memory_entry_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_memory_entry_page);
        let page = pages[page_index]
            .as_mut()
            .expect("prepared memory entry page exists after ensure");
        page[slot_index] = selected_entry.packed();
    }

    fn record_static_prepared_memory_entry_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        selected_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    ) {
        let page = self.prepared_block_memory_entry_pages_mut(execution_mode)[page_index]
            .as_mut()
            .expect("prepared memory entry page exists for ensured import page group");
        page[slot_index] = selected_entry.packed();
    }

    #[cfg(test)]
    pub(super) fn record_static_prepared_memory_entry_with_layout(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) {
        self.record_static_prepared_memory_entry_with_layout_and_exit_contract(
            instruction_address,
            execution_mode,
            kind,
            op_count,
            memory_effect_layout,
            static_fallthrough_exit_contract_for_prepared_entry(instruction_address, execution_mode, op_count),
        );
    }

    #[cfg(test)]
    pub(super) fn record_static_prepared_memory_entry_with_layout_and_exit_contract(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if !prepared_static_entry_exit_contract_is_valid_for_entry(instruction_address, execution_mode, op_count, exit_contract) {
            return;
        }
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let selected_entry = self.select_static_prepared_memory_entry_for_page_slot(
            instruction_address,
            execution_mode,
            page_index,
            slot_index,
            incoming_entry,
            memory_effect_layout,
        );

        self.record_static_prepared_memory_entry_page_slot(execution_mode, page_index, slot_index, selected_entry);
        if selected_entry == incoming_entry {
            self.record_static_prepared_memory_execution_block_entry(instruction_address, execution_mode, selected_entry, memory_effect_layout, exit_contract);
            self.record_static_prepared_memory_effect_payload(
                instruction_address,
                execution_mode,
                GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract),
            );
        }
    }

    pub(super) fn attach_static_prepared_block_memory_payload_entry(
        &mut self,
        execution_block_handle: ArenaHandle,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        direct_memory_payload_handle: ArenaHandle,
        memory_payload_handle: ArenaHandle,
        bulk_memory_plan_handle: ArenaHandle,
    ) {
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }

        let execution_block = self.execution_block_arena_mut().get_mut(execution_block_handle);
        if selected_memory_entry.op_count() != 0 {
            execution_block.record_prepared_memory_entry(selected_memory_entry, memory_effect_layout, exit_contract);
        }
        if !memory_payload_handle.is_dummy() {
            execution_block.record_prepared_memory_payload_handle(memory_payload_handle);
        }
        if selected_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory && !direct_memory_payload_handle.is_dummy() {
            execution_block.record_prepared_direct_memory_payload_handle(direct_memory_payload_handle);
        } else {
            execution_block.record_prepared_direct_memory_payload_handle(ArenaHandle::dummy());
        }
        if selected_memory_entry_accepts_bulk_memory_plan_handle(selected_memory_entry, bulk_memory_plan_handle) {
            execution_block.record_prepared_bulk_memory_plan_handle(bulk_memory_plan_handle);
        } else {
            execution_block.record_prepared_bulk_memory_plan_handle(ArenaHandle::dummy());
        }
    }

    pub(super) fn record_unpaged_static_prepared_block_memory_payload_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) {
        let selected_memory_entry = self.record_unpaged_static_prepared_memory_entry_with_layout_and_exit_contract(
            instruction_address,
            execution_mode,
            kind,
            op_count,
            memory_effect_layout,
            exit_contract,
        );
        if selected_memory_entry_accepts_direct_memory_payload(selected_memory_entry, direct_memory_payload) {
            self.record_unpaged_static_prepared_direct_memory_effect_payload(instruction_address, execution_mode, direct_memory_payload);
        } else {
            self.clear_unpaged_static_prepared_direct_memory_effect_payload(instruction_address, execution_mode);
        }
    }

    fn record_unpaged_static_prepared_memory_entry_with_layout_and_exit_contract(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let existing_payload = self.prepared_memory_effect_payload_for_key(instruction_address, execution_mode);
        let existing_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(existing_payload.kind(), existing_payload.op_count());
        let selected_entry = select_static_prepared_memory_entry(existing_entry, existing_payload, incoming_entry, memory_effect_layout);

        if selected_entry == incoming_entry {
            self.record_unpaged_static_prepared_memory_effect_payload(
                instruction_address,
                execution_mode,
                GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract),
            );
        }
        selected_entry
    }

    #[cfg(test)]
    pub(super) fn prepared_memory_effect_payload(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) {
            return self.prepared_memory_effect_payload_for_page_slot(instruction_address, execution_mode, page_index, slot_index);
        }

        self.prepared_memory_effect_payload_for_key(instruction_address, execution_mode)
    }

    fn prepared_memory_effect_payload_for_page_slot(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        if let Some(payload_handle) = self.prepared_memory_payload_page_slot_handle(execution_mode, page_index, slot_index) {
            return *self
                .static_prepared()
                .prepared_memory_payload_arena
                .get(payload_handle);
        }

        self.prepared_memory_effect_payload_for_key(instruction_address, execution_mode)
    }

    fn prepared_memory_effect_payload_for_ensured_page_slot(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        let page = self
            .prepared_memory_payload_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .expect("prepared memory payload page exists for ensured import page group");
        *self
            .static_prepared()
            .prepared_memory_payload_arena
            .get(page[slot_index])
    }

    fn prepared_memory_effect_payload_for_key(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared();
        static_prepared
            .prepared_memory_payload_keys
            .binary_search(&key)
            .ok()
            .and_then(|payload_index| {
                static_prepared
                    .prepared_memory_payload_handles
                    .get(payload_index)
            })
            .map(|payload_handle| {
                *static_prepared
                    .prepared_memory_payload_arena
                    .get(*payload_handle)
            })
            .unwrap_or_default()
    }

    pub(super) fn prepared_memory_effect_payload_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        *self
            .static_prepared()
            .prepared_memory_payload_arena
            .get(payload_handle)
    }

    #[cfg(test)]
    pub(super) fn clear_static_prepared_memory_payload_lookup_for_test(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        let static_prepared = self.static_prepared_mut();
        static_prepared.prepared_memory_payload_keys.clear();
        static_prepared.prepared_memory_payload_handles.clear();
        match execution_mode {
            ArmExecutionMode::Arm => static_prepared.arm_prepared_memory_payload_pages.clear(),
            ArmExecutionMode::Thumb => static_prepared.thumb_prepared_memory_payload_pages.clear(),
        }
    }

    #[cfg(test)]
    fn record_static_prepared_memory_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    ) {
        if payload.op_count() == 0 {
            return;
        }
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) {
            let payload_handle =
                self.record_static_prepared_memory_effect_payload_page_slot(execution_mode, page_index, slot_index, payload, ArenaHandle::dummy());
            self.record_static_prepared_memory_payload_execution_block_handle(instruction_address, execution_mode, payload_handle);
            return;
        }

        self.record_unpaged_static_prepared_memory_effect_payload(instruction_address, execution_mode, payload);
    }

    fn record_unpaged_static_prepared_memory_effect_payload(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }

        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        let static_prepared = self.static_prepared_mut();
        match static_prepared.prepared_memory_payload_keys.binary_search(&key) {
            Ok(payload_index) => {
                let payload_handle = static_prepared.prepared_memory_payload_handles[payload_index];
                *static_prepared
                    .prepared_memory_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            Err(payload_index) => {
                let payload_handle = static_prepared.prepared_memory_payload_arena.insert(payload);
                static_prepared
                    .prepared_memory_payload_keys
                    .insert(payload_index, key);
                static_prepared
                    .prepared_memory_payload_handles
                    .insert(payload_index, payload_handle);
                payload_handle
            }
        }
    }

    fn record_static_prepared_memory_effect_payload_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
        assigned_payload_handle: ArenaHandle,
    ) -> ArenaHandle {
        if self
            .static_prepared()
            .prepared_memory_payload_arena
            .is_valid_handle(assigned_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_memory_payload_arena
                .get_mut(assigned_payload_handle) = payload;
            self.record_prepared_memory_payload_page_slot_handle(execution_mode, page_index, slot_index, assigned_payload_handle);
            return assigned_payload_handle;
        }

        let payload_handle = match self
            .prepared_memory_payload_page_slot_handle(execution_mode, page_index, slot_index)
            .filter(|payload_handle| !payload_handle.is_dummy())
        {
            Some(payload_handle) => {
                *self
                    .static_prepared_mut()
                    .prepared_memory_payload_arena
                    .get_mut(payload_handle) = payload;
                payload_handle
            }
            None => self
                .static_prepared_mut()
                .prepared_memory_payload_arena
                .insert(payload),
        };
        self.record_prepared_memory_payload_page_slot_handle(execution_mode, page_index, slot_index, payload_handle);
        payload_handle
    }

    fn record_static_prepared_memory_effect_payload_ensured_page_slot(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    ) -> ArenaHandle {
        let existing_payload_handle = {
            let page = self
                .prepared_memory_payload_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .expect("prepared memory payload page exists for ensured import page group");
            page[slot_index]
        };

        if !existing_payload_handle.is_dummy() {
            *self
                .static_prepared_mut()
                .prepared_memory_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        let payload_handle = self
            .static_prepared_mut()
            .prepared_memory_payload_arena
            .insert(payload);
        let page = self.prepared_memory_payload_pages_mut(execution_mode)[page_index]
            .as_mut()
            .expect("prepared memory payload page exists for ensured import page group");
        page[slot_index] = payload_handle;
        payload_handle
    }

    #[cfg(test)]
    fn record_static_prepared_memory_payload_execution_block_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy() {
            return;
        }
        let Some(execution_block_handle) = self.static_run_page_execution_block_handle_for_recording(instruction_address, execution_mode) else {
            return;
        };
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_prepared_memory_payload_handle(payload_handle);
    }

    fn prepared_memory_payload_page_slot_handle(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> Option<ArenaHandle> {
        self.prepared_memory_payload_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
    }

    fn record_prepared_memory_payload_page_slot_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        payload_handle: ArenaHandle,
    ) {
        let pages = self.prepared_memory_payload_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_handle_page);
        let page = pages[page_index]
            .as_mut()
            .expect("prepared memory payload page exists after ensure");
        page[slot_index] = payload_handle;
    }

    fn prepared_memory_payload_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.static_prepared().arm_prepared_memory_payload_pages,
            ArmExecutionMode::Thumb => &self.static_prepared().thumb_prepared_memory_payload_pages,
        }
    }

    fn prepared_memory_payload_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedPayloadHandlePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.static_prepared_mut().arm_prepared_memory_payload_pages,
            ArmExecutionMode::Thumb => &mut self.static_prepared_mut().thumb_prepared_memory_payload_pages,
        }
    }

    fn record_static_run_page_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        let Some(execution_block_handle) = self.static_run_page_execution_block_handle_for_recording(instruction_address, execution_mode) else {
            return;
        };
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_run(run);
    }

    #[cfg(test)]
    fn record_static_prepared_memory_execution_block_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if prepared_memory_entry.op_count() == 0 {
            return;
        }
        let Some(execution_block_handle) = self.static_run_page_execution_block_handle_for_recording(instruction_address, execution_mode) else {
            return;
        };
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_prepared_memory_entry(prepared_memory_entry, memory_effect_layout, exit_contract);
    }

    fn static_run_page_execution_block_handle_for_recording(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        self.static_run_page_execution_block_handle_for_page_slot_for_recording(instruction_address, execution_mode, page_index, slot_index)
    }

    fn static_run_page_execution_block_handle_for_page_slot_for_recording(
        &mut self,
        _instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> Option<ArenaHandle> {
        let pages = self.static_run_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_handle_page);
        let existing_execution_block_handle = {
            let page = pages[page_index]
                .as_ref()
                .expect("static run page exists after ensure");
            page[slot_index]
        };

        if !existing_execution_block_handle.is_dummy() {
            return Some(existing_execution_block_handle);
        }

        let execution_block_handle = self
            .execution_block_arena_mut()
            .insert(GbaMachineArm7tdmiExecutionBlock::default());
        let pages = self.static_run_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_handle_page);
        let page = pages[page_index]
            .as_mut()
            .expect("static run page exists after ensure");
        page[slot_index] = execution_block_handle;
        Some(execution_block_handle)
    }

    fn static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(
        &mut self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> ArenaHandle {
        let existing_execution_block_handle = {
            let page = self
                .static_run_pages(execution_mode)
                .get(page_index)
                .and_then(Option::as_ref)
                .expect("static run page exists for ensured import page group");
            page[slot_index]
        };

        if !existing_execution_block_handle.is_dummy() {
            return existing_execution_block_handle;
        }

        let execution_block_handle = self
            .execution_block_arena_mut()
            .insert(GbaMachineArm7tdmiExecutionBlock::default());
        let page = self.static_run_pages_mut(execution_mode)[page_index]
            .as_mut()
            .expect("static run page exists for ensured import page group");
        page[slot_index] = execution_block_handle;
        execution_block_handle
    }

    fn static_run_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiExecutionBlockHandlePage>] {
        let shared_image = self.shared_static_prepared_image.as_ref();
        match execution_mode {
            ArmExecutionMode::Arm => shared_image.map_or(&self.arm_static_run_pages, |image| &image.arm_static_run_pages),
            ArmExecutionMode::Thumb => shared_image.map_or(&self.thumb_static_run_pages, |image| &image.thumb_static_run_pages),
        }
    }

    fn static_run_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>> {
        self.materialize_shared_static_prepared_image_for_mutation();
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_static_run_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_static_run_pages,
        }
    }

    fn prepared_block_memory_entry_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedMemoryEntryPage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.static_prepared().arm_prepared_block_memory_entry_pages,
            ArmExecutionMode::Thumb => &self.static_prepared().thumb_prepared_block_memory_entry_pages,
        }
    }

    fn prepared_block_memory_entry_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedMemoryEntryPage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.static_prepared_mut().arm_prepared_block_memory_entry_pages,
            ArmExecutionMode::Thumb => {
                &mut self
                    .static_prepared_mut()
                    .thumb_prepared_block_memory_entry_pages
            }
        }
    }
}

const fn effect_instruction_set_for_execution_mode(execution_mode: ArmExecutionMode) -> EffectInstructionSet {
    match execution_mode {
        ArmExecutionMode::Arm => EffectInstructionSet::ARM7TDMI_ARM,
        ArmExecutionMode::Thumb => EffectInstructionSet::ARM7TDMI_THUMB,
    }
}

pub(super) const fn static_fallthrough_exit_contract_for_prepared_entry(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
) -> EffectGraphPreparedExitContract {
    EffectGraphPreparedExitContract::static_fallthrough(static_fallthrough_program_counter_for_prepared_entry(
        instruction_address,
        execution_mode,
        op_count,
    ))
}

pub(super) const fn static_fallthrough_program_counter_for_prepared_entry(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
) -> u64 {
    let instruction_width = match execution_mode {
        ArmExecutionMode::Arm => 4,
        ArmExecutionMode::Thumb => 2,
    };
    (instruction_address as u64).wrapping_add(
        (op_count as u64)
            .saturating_add(2)
            .saturating_mul(instruction_width),
    )
}

const fn prepared_static_entry_exit_contract_is_valid_for_entry(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
    exit_contract: EffectGraphPreparedExitContract,
) -> bool {
    if op_count == 0 {
        return false;
    }

    if exit_contract.is_noop() {
        return true;
    }

    if exit_contract.is_static_fallthrough() {
        return exit_contract.fallthrough_program_counter()
            == static_fallthrough_program_counter_for_prepared_entry(instruction_address, execution_mode, op_count);
    }

    if !exit_contract.has_dynamic_exit() {
        return false;
    }

    exit_contract.terminal_instruction_address()
        == (instruction_address as u64).saturating_add((op_count as u64).saturating_mul(execution_mode.instruction_width_bytes() as u64))
}

pub(super) fn prepared_register_entry_page_slot(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> Option<(usize, usize)> {
    let local_offset = instruction_address.checked_sub(GBA_ARM7TDMI_STATIC_ROM_BASE_ADDRESS)? as usize;
    let instruction_width = execution_mode.instruction_width_bytes() as usize;
    if local_offset % instruction_width != 0 {
        return None;
    }
    let page_index = local_offset / GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT;
    let page_byte_offset = local_offset % GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT;
    Some((page_index, page_byte_offset / instruction_width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_common_effect_graph_representations::EffectGraphMemoryEffectKind;

    fn test_prepared_register_payload(op_count: usize) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        let op = GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
            destination_register_index: 0,
            base_register_index: 0,
            immediate_offset: 4,
        });
        let ops = vec![op; op_count];
        GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&ops)
    }

    #[test]
    fn prepared_direct_memory_payload_accepts_full_mask_width_memory_runs() {
        let payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            64,
            u64::MAX,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );

        assert_eq!(payload.op_count(), 64);
        assert_eq!(payload.memory_op_count(), 64);
        assert!(payload.is_memory_op_offset(63));
        assert!(!payload.is_memory_op_offset(64));
    }

    #[test]
    fn executable_effect_block_key_orders_by_mode_address_and_generation() {
        let older_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Thumb, 1);
        let newer_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Thumb, 2);
        let later_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0002, ArmExecutionMode::Thumb, 1);
        let arm_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Arm, 1);

        assert!(arm_key < older_thumb_key);
        assert!(older_thumb_key < later_thumb_key);
        assert!(older_thumb_key < newer_thumb_key);
    }

    #[test]
    fn prepared_block_span_is_empty_for_dummy_handle_or_zero_count() {
        let dummy_span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(ArenaHandle::dummy(), 5);
        let zero_count_span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(ArenaHandle::new(7, 3), 0);

        assert!(dummy_span.is_empty());
        assert_eq!(dummy_span.first_handle(), ArenaHandle::dummy());
        assert_eq!(dummy_span.count(), 0);
        assert!(zero_count_span.is_empty());
        assert_eq!(zero_count_span.first_handle(), ArenaHandle::dummy());
        assert_eq!(zero_count_span.count(), 0);
    }

    #[test]
    fn prepared_block_span_keeps_static_entry_range_descriptor() {
        let first_handle = ArenaHandle::new(11, 4);
        let span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(first_handle, 5);

        assert!(!span.is_empty());
        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 5);
        assert_eq!(span.handle_at_offset(0), first_handle);
        assert_eq!(span.handle_at_offset(4), ArenaHandle::new(11, 8));
        assert_eq!(span.handle_at_offset(5), ArenaHandle::dummy());
        assert_eq!(
            span.member_at_offset(0).backend_kind(),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
        );
        assert_eq!(span.member_at_offset(0).op_count(), 1);
        assert_eq!(span.member_at_offset(0).descriptor_instruction_count(), 1);
        assert_eq!(span.member_at_offset(0).block_op_offset(), 0);
        assert_eq!(span.member_at_offset(0).instruction_address(), 0);
        assert_eq!(span.member_at_offset(0).static_exit_program_counter(), 0);
    }

    #[test]
    fn prepared_block_span_count_is_capped_to_owned_inline_handles() {
        let first_handle = ArenaHandle::new(11, 4);
        let span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(first_handle, 64);

        assert_eq!(span.count(), GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT as u16);
        assert_eq!(
            span.handle_at_offset(GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT as u16 - 1),
            ArenaHandle::new(11, 11)
        );
        assert_eq!(
            span.handle_at_offset(GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT as u16),
            ArenaHandle::dummy()
        );
    }

    #[test]
    fn executable_effect_block_table_keeps_largest_static_runs_by_execution_block() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(4).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(5).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2).unwrap(),
        );

        assert_eq!(table.keys.len(), table.execution_block_handles.len());
        assert!(table.keys.is_empty());
        let stored_runs = table.static_runs(0x0800_0000, ArmExecutionMode::Thumb);
        assert_eq!(
            stored_runs.direct_memory_plan(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(4)
        );
        assert_eq!(stored_runs.register_tape(), GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(5));
        assert_eq!(
            table
                .static_runs(0x0800_0002, ArmExecutionMode::Thumb)
                .direct_memory_plan(),
            None
        );
        assert_eq!(
            table
                .static_runs(0x0800_0002, ArmExecutionMode::Thumb)
                .register_tape(),
            None
        );
    }

    #[test]
    fn prepared_register_entry_op_count_ignores_register_tape_until_payload_is_published() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(8).unwrap(),
        );
        table.record_static_run(
            0x0800_0002,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(8).unwrap(),
        );
        table.record_static_run(
            0x0800_0002,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(3).unwrap(),
        );

        assert_eq!(table.prepared_register_entry_op_count(0x0800_0000, ArmExecutionMode::Thumb), 0);
        assert_eq!(table.prepared_register_entry_op_count(0x0800_0002, ArmExecutionMode::Thumb), 0);

        table.record_static_prepared_register_effect_payload(0x0800_0002, ArmExecutionMode::Thumb, test_prepared_register_payload(3));

        assert_eq!(table.prepared_register_entry_op_count(0x0800_0002, ArmExecutionMode::Thumb), 3);
    }

    #[test]
    fn static_rom_runs_are_available_from_page_slots_without_sorted_lookup() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0004,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(6).unwrap(),
        );
        table.record_static_run(
            0x0800_0004,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2).unwrap(),
        );
        table.keys.clear();
        table.execution_block_handles.clear();

        let stored_runs = table.static_runs(0x0800_0004, ArmExecutionMode::Thumb);
        assert_eq!(
            stored_runs.direct_memory_plan(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(6)
        );
        assert_eq!(stored_runs.register_tape(), GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2));
        assert_eq!(
            table.static_runs(0x0800_0006, ArmExecutionMode::Thumb),
            GbaMachineArm7tdmiExecutionBlock::default()
        );
    }

    #[test]
    fn static_rom_run_page_slots_expose_stable_execution_block_handles() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3).unwrap(),
        );
        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);

        table.record_static_run(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(4).unwrap(),
        );

        assert!(!first_handle.is_dummy());
        assert_eq!(table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb), first_handle);
        assert_eq!(
            table.execution_block(first_handle).direct_memory_plan(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3)
        );
        assert_eq!(
            table.execution_block(first_handle).register_tape(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(4)
        );
        assert_eq!(table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb), ArenaHandle::dummy());
        assert_eq!(table.execution_block(ArenaHandle::dummy()), GbaMachineArm7tdmiExecutionBlock::default());
    }

    #[test]
    fn static_rom_run_page_slots_expose_conservative_prepared_execution_block_spans() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000E, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let second_handle = table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb);
        let skipped_slot_handle = table.static_run_handle(0x0800_000C, ArmExecutionMode::Thumb);
        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let capped_span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 1);
        let dummy_span = table.static_prepared_execution_block_span(0x0800_000C, ArmExecutionMode::Thumb, 8);

        assert!(!span.is_empty());
        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 2);
        assert_eq!(span.handle_at_offset(0), first_handle);
        assert_eq!(span.handle_at_offset(1), second_handle);
        assert_eq!(span.handle_at_offset(2), ArenaHandle::dummy());
        assert_eq!(
            span.member_at_offset(0).backend_kind(),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
        );
        assert_eq!(span.member_at_offset(0).op_count(), 1);
        assert_eq!(span.member_at_offset(0).descriptor_instruction_count(), 1);
        assert_eq!(span.member_at_offset(0).block_op_offset(), 0);
        assert_eq!(span.member_at_offset(0).instruction_address(), 0x0800_0008);
        assert_eq!(span.member_at_offset(0).static_exit_program_counter(), 0x0800_000E);
        assert!(!second_handle.is_dummy());
        assert_eq!(skipped_slot_handle, ArenaHandle::dummy());
        assert_eq!(capped_span.count(), 1);
        assert!(dummy_span.is_empty());
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_ignore_unprepared_static_runs() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_run(
            0x0800_000A,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
        table.record_static_prepared_register_effect_payload(0x0800_000C, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let stale_run_handle = table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb);
        let later_prepared_handle = table.static_run_handle(0x0800_000C, ArmExecutionMode::Thumb);
        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);

        assert!(!first_handle.is_dummy());
        assert!(!stale_run_handle.is_dummy());
        assert!(!later_prepared_handle.is_dummy());
        assert_eq!(table.prepared_static_entry_op_count_for_handle(stale_run_handle), 0);
        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 1);
        assert_eq!(span.handle_at_offset(1), ArenaHandle::dummy());
    }

    #[test]
    fn static_rom_prepared_execution_block_span_from_handle_keeps_entry_when_page_lookup_is_stale() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let second_handle = table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb);
        assert!(!first_handle.is_dummy());
        assert!(!second_handle.is_dummy());

        table.thumb_static_run_pages.clear();

        let pc_lookup_span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let handle_span = table.static_prepared_execution_block_span_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle, 8);

        assert!(pc_lookup_span.is_empty());
        assert_eq!(handle_span.first_handle(), first_handle);
        assert_eq!(handle_span.count(), 1);
        assert_eq!(handle_span.handle_at_offset(1), ArenaHandle::dummy());
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_do_not_require_arena_contiguous_handles() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        table.record_static_prepared_register_effect_payload(0x0800_0020, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        let second_handle = table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb);
        let unrelated_handle = table.static_run_handle(0x0800_0020, ArmExecutionMode::Thumb);

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);

        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 2);
        assert_eq!(span.handle_at_offset(1), second_handle);
        assert_ne!(second_handle, unrelated_handle);
        assert_ne!(first_handle.index().saturating_add(1), second_handle.index());
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_do_not_join_overlapping_multi_op_entries() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(2));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);

        assert_eq!(span.first_handle(), table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert_eq!(span.count(), 1);
        assert_eq!(table.prepared_static_entry_op_count_for_handle(span.first_handle()), 2);
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_join_non_overlapping_multi_op_fallthrough_entries() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(2));
        table.record_static_prepared_register_effect_payload(0x0800_000C, ArmExecutionMode::Thumb, test_prepared_register_payload(3));

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);

        assert_eq!(span.first_handle(), table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert_eq!(span.count(), 2);
        assert_eq!(span.handle_at_offset(1), table.static_run_handle(0x0800_000C, ArmExecutionMode::Thumb));
    }

    #[test]
    fn static_rom_prepared_execution_block_span_members_carry_execution_facts() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000A,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::fill(2, 1, 4, 2, 0),
        );

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let register_member = span.member_at_offset(0);
        let block_memory_member = span.member_at_offset(1);

        assert_eq!(span.count(), 2);
        assert_eq!(register_member.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly);
        assert_eq!(register_member.block_op_offset(), 0);
        assert_eq!(register_member.instruction_address(), 0x0800_0008);
        assert_eq!(register_member.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(register_member.op_count(), 1);
        assert_eq!(register_member.descriptor_instruction_count(), 1);
        assert_eq!(register_member.static_exit_program_counter(), 0x0800_000E);
        assert_eq!(block_memory_member.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory);
        assert_eq!(block_memory_member.block_op_offset(), 1);
        assert_eq!(block_memory_member.instruction_address(), 0x0800_000A);
        assert_eq!(block_memory_member.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(block_memory_member.op_count(), 2);
        assert_eq!(block_memory_member.descriptor_instruction_count(), 2);
        assert_eq!(block_memory_member.static_exit_program_counter(), 0x0800_0012);
    }

    #[test]
    fn static_rom_prepared_execution_block_span_descriptor_summarizes_executable_range() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(2));
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000C,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            3,
            EffectGraphMemoryEffectLayout::fill(3, 1, 4, 2, 0),
        );

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let descriptor = span.descriptor();

        assert_eq!(descriptor.first_handle(), table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert_eq!(descriptor.entry_instruction_address(), 0x0800_0008);
        assert_eq!(descriptor.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(descriptor.block_count(), 2);
        assert_eq!(descriptor.op_count(), 5);
        assert_eq!(descriptor.descriptor_instruction_count(), 5);
        assert_eq!(descriptor.backend_mix(), GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Mixed);
        assert_eq!(descriptor.memory_effect_kind_mask(), EffectGraphMemoryEffectKind::Write.effect_mask());
        assert_eq!(descriptor.known_memory_layout_count(), 1);
        assert_eq!(descriptor.memory_transfer_byte_count(), 8);
        assert!(!descriptor.is_uniform_dense_memory_candidate());
        assert_eq!(
            GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::default().backend_mix(),
            GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Empty
        );
        assert_eq!(descriptor.static_exit_program_counter(), 0x0800_0016);
    }

    #[test]
    fn static_rom_prepared_execution_block_span_descriptor_tracks_uniform_backend_mix() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            EffectGraphMemoryEffectLayout::fill(2, 1, 4, 2, 0),
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000C,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            3,
            EffectGraphMemoryEffectLayout::fill(3, 1, 4, 2, 0),
        );

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let descriptor = span.descriptor();

        assert_eq!(descriptor.first_handle(), table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert_eq!(descriptor.block_count(), 2);
        assert_eq!(descriptor.op_count(), 5);
        assert_eq!(descriptor.backend_mix(), GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::BlockMemory);
        assert_eq!(descriptor.memory_effect_kind_mask(), EffectGraphMemoryEffectKind::Write.effect_mask());
        assert_eq!(descriptor.known_memory_layout_count(), 2);
        assert_eq!(descriptor.memory_transfer_byte_count(), 16);
        assert!(!descriptor.is_uniform_dense_memory_candidate());
        assert_eq!(descriptor.static_exit_program_counter(), 0x0800_0016);
    }

    #[test]
    fn static_rom_prepared_execution_block_span_descriptor_marks_uniform_dense_memory_candidates() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            EffectGraphMemoryEffectLayout::copy(0, 1, 2, 4, 2, 0, 16),
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000C,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            3,
            EffectGraphMemoryEffectLayout::copy(0, 1, 2, 4, 3, 8, 24),
        );

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let descriptor = span.descriptor();

        assert_eq!(descriptor.block_count(), 2);
        assert_eq!(descriptor.op_count(), 5);
        assert_eq!(descriptor.backend_mix(), GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::BlockMemory);
        assert_eq!(
            descriptor.memory_effect_kind_mask(),
            EffectGraphMemoryEffectKind::Read.effect_mask() | EffectGraphMemoryEffectKind::Write.effect_mask()
        );
        assert_eq!(descriptor.known_memory_layout_count(), 2);
        assert_eq!(descriptor.memory_transfer_byte_count(), 20);
        assert!(descriptor.is_uniform_dense_memory_candidate());
        assert_eq!(descriptor.static_exit_program_counter(), 0x0800_0016);
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_stop_at_dynamic_exits() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let dynamic_exit = EffectGraphPreparedExitContract::unconditional_branch(0x0800_0008, 0xE001, 0x0800_0020);
        let branch_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops_with_exit_contract(
            &[
                GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
                    destination_register_index: 0,
                    base_register_index: 0,
                    immediate_offset: 4,
                }),
            ],
            dynamic_exit,
        );
        let fallthrough_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
                destination_register_index: 1,
                base_register_index: 1,
                immediate_offset: 4,
            }),
        ]);

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, branch_payload);
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, fallthrough_payload);

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);

        assert_eq!(span.first_handle(), table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert_eq!(span.count(), 1);
        assert_eq!(span.member_at_offset(0).op_count(), 1);
        assert_eq!(span.member_at_offset(0).descriptor_instruction_count(), 2);
        assert_eq!(span.member_at_offset(0).instruction_address(), 0x0800_0008);
        assert_eq!(span.member_at_offset(0).static_exit_program_counter(), 0x0800_000E);
    }

    #[test]
    fn static_rom_prepared_memory_entries_expose_execution_block_handles() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let memory_effect_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 3, 0b0110, 0x21, 4, 2);

        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000C,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            memory_effect_layout,
        );

        let execution_block_handle = table.static_run_handle(0x0800_000C, ArmExecutionMode::Thumb);
        let prepared_memory_entry = table
            .execution_block(execution_block_handle)
            .prepared_memory_entry();
        assert!(!execution_block_handle.is_dummy());
        assert_eq!(prepared_memory_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(prepared_memory_entry.op_count(), 2);
    }

    #[test]
    fn static_rom_payloads_are_available_from_page_handles_without_sorted_lookup() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
                destination_register_index: 0,
                base_register_index: 0,
                immediate_offset: 4,
            }),
        ]);
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            1,
            1,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );
        let memory_layout = EffectGraphMemoryEffectLayout::fill(1, 2, 4, 2, 0);

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, register_payload);
        table.record_static_prepared_direct_memory_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, direct_memory_payload);
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            memory_layout,
        );
        assert!(
            table
                .static_prepared()
                .prepared_register_payload_keys
                .is_empty()
        );
        assert!(
            table
                .static_prepared()
                .prepared_register_payload_handles
                .is_empty()
        );
        assert!(
            table
                .static_prepared()
                .prepared_direct_memory_payload_keys
                .is_empty()
        );
        assert!(
            table
                .static_prepared()
                .prepared_direct_memory_payload_handles
                .is_empty()
        );
        assert!(table.static_prepared().prepared_memory_payload_keys.is_empty());
        assert!(
            table
                .static_prepared()
                .prepared_memory_payload_handles
                .is_empty()
        );
        table
            .static_prepared_mut()
            .prepared_register_payload_keys
            .clear();
        table
            .static_prepared_mut()
            .prepared_register_payload_handles
            .clear();
        table
            .static_prepared_mut()
            .prepared_direct_memory_payload_keys
            .clear();
        table
            .static_prepared_mut()
            .prepared_direct_memory_payload_handles
            .clear();
        table.static_prepared_mut().prepared_memory_payload_keys.clear();
        table
            .static_prepared_mut()
            .prepared_memory_payload_handles
            .clear();

        assert_eq!(
            table
                .prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb)
                .op_count(),
            1
        );
        assert_eq!(
            table
                .prepared_direct_memory_effect_payload(0x0800_0008, ArmExecutionMode::Thumb)
                .memory_op_count(),
            1
        );
        let memory_payload = table.prepared_memory_effect_payload(0x0800_0008, ArmExecutionMode::Thumb);
        assert_eq!(memory_payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory);
        assert_eq!(memory_payload.op_count(), 2);
        assert_eq!(memory_payload.memory_effect_layout(), memory_layout);
        assert_eq!(
            memory_payload.exit_contract(),
            static_fallthrough_exit_contract_for_prepared_entry(0x0800_0008, ArmExecutionMode::Thumb, 2)
        );
    }

    #[test]
    fn execution_blocks_carry_prepared_payload_handles_without_pc_lookup() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let register_payload = GbaMachineArm7tdmiPreparedRegisterEffectPayload::from_ops(&[
            GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(ThumbAddressOperationEffect::AddToRegister {
                destination_register_index: 0,
                base_register_index: 0,
                immediate_offset: 4,
            }),
        ]);
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            1,
            1,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );
        let memory_layout = EffectGraphMemoryEffectLayout::fill(1, 2, 4, 2, 0);

        table.record_static_run(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, register_payload);
        table.record_static_prepared_direct_memory_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, direct_memory_payload);
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            memory_layout,
        );

        let execution_block = table.execution_block(table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb));
        assert!(!execution_block.prepared_register_payload_handle().is_dummy());
        assert!(
            !execution_block
                .prepared_direct_memory_payload_handle()
                .is_dummy()
        );
        assert!(!execution_block.prepared_memory_payload_handle().is_dummy());

        table
            .static_prepared_mut()
            .prepared_register_payload_keys
            .clear();
        table
            .static_prepared_mut()
            .prepared_register_payload_handles
            .clear();
        table
            .static_prepared_mut()
            .thumb_prepared_register_payload_pages
            .clear();
        table
            .static_prepared_mut()
            .prepared_direct_memory_payload_keys
            .clear();
        table
            .static_prepared_mut()
            .prepared_direct_memory_payload_handles
            .clear();
        table
            .static_prepared_mut()
            .thumb_prepared_direct_memory_payload_pages
            .clear();
        table.static_prepared_mut().prepared_memory_payload_keys.clear();
        table
            .static_prepared_mut()
            .prepared_memory_payload_handles
            .clear();
        table
            .static_prepared_mut()
            .thumb_prepared_memory_payload_pages
            .clear();

        assert_eq!(
            table
                .prepared_register_effect_payload_for_handle(execution_block.prepared_register_payload_handle())
                .op_count(),
            1
        );
        assert_eq!(
            table
                .prepared_direct_memory_effect_payload_for_handle(execution_block.prepared_direct_memory_payload_handle())
                .memory_op_count(),
            1
        );
        let memory_payload = table.prepared_memory_effect_payload_for_handle(execution_block.prepared_memory_payload_handle());
        assert_eq!(memory_payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory);
        assert_eq!(memory_payload.op_count(), 2);
        assert_eq!(memory_payload.memory_effect_layout(), memory_layout);
    }

    #[test]
    fn prepared_memory_entry_packs_kind_and_count_with_zero_as_dummy() {
        let dummy = GbaMachineArm7tdmiPreparedMemoryEntry::default();
        let dense_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory, 7);
        let block_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory, 9);

        assert_eq!(dummy.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::None);
        assert_eq!(dummy.op_count(), 0);
        assert_eq!(dense_entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory);
        assert_eq!(dense_entry.op_count(), 7);
        assert_eq!(GbaMachineArm7tdmiPreparedMemoryEntry::from_packed(block_entry.packed()), block_entry);
    }

    #[test]
    fn prepared_memory_entry_table_keeps_kind_for_longest_entry() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            EffectGraphMemoryEffectLayout::none(),
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            4,
            EffectGraphMemoryEffectLayout::none(),
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Arm,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            3,
            EffectGraphMemoryEffectLayout::none(),
        );

        let entry = table.prepared_memory_entry(0x0800_0000, ArmExecutionMode::Arm);
        assert_eq!(entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(entry.op_count(), 4);
    }

    #[test]
    fn prepared_memory_entry_table_prefers_copy_payload_over_nearby_direct_memory() {
        let copy_layout = EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0);
        let direct_layout = EffectGraphMemoryEffectLayout::direct_read(3, 0, 4, 0);

        for direct_first in [true, false] {
            let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

            if direct_first {
                table.record_static_prepared_memory_entry_with_layout(
                    0x0800_0000,
                    ArmExecutionMode::Thumb,
                    GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                    11,
                    direct_layout,
                );
            }
            table.record_static_prepared_memory_entry_with_layout(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                10,
                copy_layout,
            );
            if !direct_first {
                table.record_static_prepared_memory_entry_with_layout(
                    0x0800_0000,
                    ArmExecutionMode::Thumb,
                    GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                    11,
                    direct_layout,
                );
            }

            let entry = table.prepared_memory_entry(0x0800_0000, ArmExecutionMode::Thumb);
            assert_eq!(entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
            assert_eq!(entry.op_count(), 10);

            let payload = table.prepared_memory_effect_payload(0x0800_0000, ArmExecutionMode::Thumb);
            assert_eq!(payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
            assert_eq!(payload.op_count(), 10);
            assert_eq!(payload.memory_effect_layout(), copy_layout);
        }
    }

    #[test]
    fn prepared_memory_payload_table_keeps_layout_for_longest_entry_with_dummy_default() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let short_layout = EffectGraphMemoryEffectLayout::fill(1, 2, 4, 2, 0);
        let long_layout = EffectGraphMemoryEffectLayout::block_memory(3, 0x00A5, 0x0000_0000_0000_7531, 4, 4);

        assert_eq!(
            table
                .prepared_memory_effect_payload(0x0800_0000, ArmExecutionMode::Thumb)
                .op_count(),
            0
        );

        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            short_layout,
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            4,
            long_layout,
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            3,
            short_layout,
        );

        let payload = table.prepared_memory_effect_payload(0x0800_0000, ArmExecutionMode::Thumb);
        assert_eq!(payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(payload.op_count(), 4);
        assert_eq!(payload.memory_effect_layout(), long_layout);
        assert_eq!(
            payload.exit_contract(),
            static_fallthrough_exit_contract_for_prepared_entry(0x0800_0000, ArmExecutionMode::Thumb, 4)
        );
        assert_eq!(payload.memory_effect_layout().ordered_data_register_index(0), Some(1));
        assert_eq!(payload.memory_effect_layout().ordered_data_register_index(3), Some(7));
    }

    #[test]
    fn unpaged_static_prepared_payload_fallback_records_key_payloads_without_pages() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0200_0000;
        let register_payload = test_prepared_register_payload(3);
        let direct_layout = EffectGraphMemoryEffectLayout::direct_read(11, 0, 4, 0);
        let copy_layout = EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0);
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            11,
            0x7FF,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );

        table.record_unpaged_static_prepared_register_payload_entry(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(3).unwrap(),
            register_payload,
        );
        table.record_unpaged_static_prepared_block_memory_payload_entry(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            11,
            direct_layout,
            static_fallthrough_exit_contract_for_prepared_entry(instruction_address, ArmExecutionMode::Thumb, 11),
            direct_memory_payload,
        );
        table.record_unpaged_static_prepared_block_memory_payload_entry(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            10,
            copy_layout,
            static_fallthrough_exit_contract_for_prepared_entry(instruction_address, ArmExecutionMode::Thumb, 10),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );

        let execution_block_handle = table.static_run_handle(instruction_address, ArmExecutionMode::Thumb);
        let memory_payload = table.prepared_memory_effect_payload(instruction_address, ArmExecutionMode::Thumb);
        assert!(!execution_block_handle.is_dummy());
        assert_eq!(
            table
                .prepared_register_effect_payload(instruction_address, ArmExecutionMode::Thumb)
                .op_count(),
            3
        );
        assert_eq!(
            table
                .prepared_direct_memory_effect_payload(instruction_address, ArmExecutionMode::Thumb)
                .op_count(),
            0
        );
        assert_eq!(memory_payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(memory_payload.op_count(), 10);
        assert_eq!(memory_payload.memory_effect_layout(), copy_layout);
        assert!(table.thumb_static_run_pages.is_empty());
        assert!(
            table
                .static_prepared
                .thumb_prepared_register_payload_pages
                .is_empty()
        );
        assert!(
            table
                .static_prepared
                .thumb_prepared_direct_memory_payload_pages
                .is_empty()
        );
        assert!(
            table
                .static_prepared
                .thumb_prepared_memory_payload_pages
                .is_empty()
        );
    }

    #[test]
    fn executable_effect_block_table_recycles_execution_block_storage_on_clear() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2).unwrap(),
        );
        let execution_block_capacity = table.execution_block_arena.capacity();

        table.clear();
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3).unwrap(),
        );

        assert_eq!(table.execution_block_arena.capacity(), execution_block_capacity);
        assert_eq!(
            table
                .static_runs(0x0800_0000, ArmExecutionMode::Thumb)
                .direct_memory_plan(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3)
        );
    }

    #[test]
    fn executable_effect_block_table_reserves_key_handle_and_execution_block_storage_together() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.reserve_static_run_capacity(4);

        assert!(table.keys.capacity() >= 4);
        assert!(table.execution_block_handles.capacity() >= 4);
        assert!(table.execution_block_arena.capacity() >= 5);
    }

    #[test]
    fn executable_effect_block_table_reserves_after_page_backed_arena_entries() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        for payload_offset_index in 0..15u32 {
            let instruction_address = 0x0800_0000 + payload_offset_index * 2;
            table.record_static_run(
                instruction_address,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
            );
            table.record_static_prepared_register_effect_payload(instruction_address, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        }

        let execution_block_arena_len = table.execution_block_arena.len();
        let register_payload_arena_len = table.static_prepared.prepared_register_payload_arena.len();

        table.reserve_static_run_capacity(8);
        table.reserve_static_prepared_payload_capacity(8, 0, 0);

        assert!(table.execution_block_arena.capacity() >= execution_block_arena_len + 8);
        assert!(table.static_prepared.prepared_register_payload_arena.capacity() >= register_payload_arena_len + 8);
    }

    #[test]
    fn static_prepared_payload_import_staging_allocates_page_slots_once() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let register_payload_import = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![register_payload_import], vec![block_memory_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let bulk_memory_plan_handle = ArenaHandle::new(5, 7);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| bulk_memory_plan_handle);
        let register_staged_payload_import = staged_payload_imports.register_payload_imports()[0];
        let block_memory_staged_payload_import = staged_payload_imports.block_memory_payload_imports()[0];
        let register_execution_block_handle = register_staged_payload_import.execution_block_handle();
        let register_payload_handle = register_staged_payload_import.payload_handle();
        let block_memory_execution_block_handle = block_memory_staged_payload_import.execution_block_handle();
        let direct_memory_payload_handle = block_memory_staged_payload_import.direct_memory_payload_handle();
        let memory_payload_handle = block_memory_staged_payload_import.memory_payload_handle();
        assert!(
            block_memory_staged_payload_import
                .bulk_memory_plan_handle()
                .is_dummy()
        );
        let execution_block_arena_len_after_staging = table.execution_block_arena.len();
        let register_payload_arena_len_after_staging = table.static_prepared.prepared_register_payload_arena.len();
        let direct_memory_payload_arena_len_after_staging = table.static_prepared.prepared_direct_memory_payload_arena.len();
        let memory_payload_arena_len_after_staging = table.static_prepared.prepared_memory_payload_arena.len();

        assert_eq!(
            table
                .prepared_register_effect_payload_for_handle(register_payload_handle)
                .op_count(),
            1
        );
        assert!(direct_memory_payload_handle.is_dummy());

        table.attach_static_prepared_register_payload_entry(
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
            register_execution_block_handle,
            register_payload_handle,
            register_payload_import.entry_import().exit_contract(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            block_memory_execution_block_handle,
            block_memory_staged_payload_import.selected_memory_entry(),
            block_memory_staged_payload_import.selected_memory_effect_layout(),
            block_memory_staged_payload_import.selected_exit_contract(),
            direct_memory_payload_handle,
            memory_payload_handle,
            block_memory_staged_payload_import.bulk_memory_plan_handle(),
        );

        assert!(!register_execution_block_handle.is_dummy());
        assert!(!register_payload_handle.is_dummy());
        assert!(!block_memory_execution_block_handle.is_dummy());
        assert!(!memory_payload_handle.is_dummy());
        assert_eq!(table.execution_block_arena.len(), execution_block_arena_len_after_staging);
        assert_eq!(
            table.static_prepared.prepared_register_payload_arena.len(),
            register_payload_arena_len_after_staging
        );
        assert_eq!(
            table.static_prepared.prepared_direct_memory_payload_arena.len(),
            direct_memory_payload_arena_len_after_staging
        );
        assert_eq!(
            table.static_prepared.prepared_memory_payload_arena.len(),
            memory_payload_arena_len_after_staging
        );
        assert_eq!(table.static_run_handle(0x0800_0000, ArmExecutionMode::Thumb), register_execution_block_handle);
        assert_eq!(
            table.static_run_handle(0x0800_0002, ArmExecutionMode::Thumb),
            block_memory_execution_block_handle
        );
    }

    #[test]
    fn imported_static_prepared_image_installs_payloads_without_runtime_feedback() {
        let mut source_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let mut target_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
                GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
                test_prepared_register_payload(1),
            )],
            Vec::new(),
        );

        source_table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        source_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports, |_, _| ArenaHandle::dummy());
        let imported_image = source_table.imported_static_prepared_image(None);
        assert!(target_table.install_imported_static_prepared_image(Arc::clone(&imported_image), None));

        let source_handle = source_table.static_run_handle(0x0800_0000, ArmExecutionMode::Thumb);
        let target_handle = target_table.static_run_handle(0x0800_0000, ArmExecutionMode::Thumb);
        assert!(!source_handle.is_dummy());
        assert_eq!(source_handle, target_handle);
        assert_eq!(Arc::strong_count(&imported_image), 2);
        assert!(target_table.shared_static_prepared_image.is_some());
        assert!(target_table.keys.is_empty());
        assert!(target_table.execution_block_handles.is_empty());
        assert!(
            target_table
                .static_prepared
                .prepared_register_payload_handles
                .is_empty()
        );
        assert_eq!(source_table.execution_block(source_handle), target_table.execution_block(target_handle));
        assert_eq!(
            target_table
                .prepared_register_effect_payload_for_handle(
                    target_table
                        .execution_block(target_handle)
                        .prepared_register_payload_handle()
                )
                .op_count(),
            1
        );
        assert!(!target_table.prepared_static_runtime_feedback_pages_are_materialized(0x0800_0000, ArmExecutionMode::Thumb));
    }

    #[test]
    fn imported_static_prepared_image_rejects_mismatched_static_identity() {
        let mut source_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let mut target_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let source_identity = GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(&[0x01, 0x02, 0x03, 0x04]);
        let target_identity = GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(&[0x01, 0x02, 0x03, 0x05]);
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
                GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
                test_prepared_register_payload(1),
            )],
            Vec::new(),
        );

        source_table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        source_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports, |_, _| ArenaHandle::dummy());
        let imported_image = source_table.imported_static_prepared_image(Some(source_identity));

        assert!(!target_table.install_imported_static_prepared_image(Arc::clone(&imported_image), Some(target_identity)));
        assert!(target_table.shared_static_prepared_image.is_none());
        assert!(
            target_table
                .static_run_handle(0x0800_0000, ArmExecutionMode::Thumb)
                .is_dummy()
        );

        assert!(target_table.install_imported_static_prepared_image(imported_image, Some(source_identity)));
        assert!(
            !target_table
                .static_run_handle(0x0800_0000, ArmExecutionMode::Thumb)
                .is_dummy()
        );
    }

    #[test]
    fn static_prepared_payload_batch_group_import_reserves_storage_and_materializes_pages_at_staging() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let register_payload_import = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_3000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let register_payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![register_payload_import], Vec::new());
        let block_memory_payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![block_memory_payload_import]);
        let payload_import_batch_group =
            GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new(vec![register_payload_imports, block_memory_payload_imports], 2);

        table.reserve_static_prepared_payload_import_summary_capacity(payload_import_batch_group.summary());

        let (register_page_index, _) = prepared_register_entry_page_slot(0x0800_0000, ArmExecutionMode::Thumb).expect("register import should be page-backed");
        let (block_memory_page_index, _) =
            prepared_register_entry_page_slot(0x0800_3000, ArmExecutionMode::Thumb).expect("block-memory import should be page-backed");
        assert!(table.execution_block_arena.capacity() >= 3);
        assert!(table.static_prepared.prepared_register_payload_arena.capacity() >= 2);
        assert!(
            table
                .static_prepared
                .prepared_direct_memory_payload_arena
                .capacity()
                >= 2
        );
        assert!(table.static_prepared.prepared_memory_payload_arena.capacity() >= 2);
        assert!(table.thumb_static_run_pages[register_page_index].is_none());
        assert!(table.static_prepared.thumb_prepared_register_payload_pages[register_page_index].is_none());
        assert!(table.thumb_static_run_pages[block_memory_page_index].is_none());
        assert!(table.static_prepared.thumb_prepared_block_memory_entry_pages[block_memory_page_index].is_none());
        assert!(table.static_prepared.thumb_prepared_direct_memory_payload_pages[block_memory_page_index].is_none());
        assert!(table.static_prepared.thumb_prepared_memory_payload_pages[block_memory_page_index].is_none());

        table.import_static_prepared_payload_batch_group_after_capacity_reserve(&payload_import_batch_group, |_, _| ArenaHandle::dummy());

        assert!(table.thumb_static_run_pages[register_page_index].is_some());
        assert!(table.static_prepared.thumb_prepared_register_payload_pages[register_page_index].is_some());
        assert!(table.thumb_static_run_pages[block_memory_page_index].is_some());
        assert!(table.static_prepared.thumb_prepared_block_memory_entry_pages[block_memory_page_index].is_some());
        assert!(table.static_prepared.thumb_prepared_direct_memory_payload_pages[block_memory_page_index].is_some());
        assert!(table.static_prepared.thumb_prepared_memory_payload_pages[block_memory_page_index].is_some());
    }

    #[test]
    fn static_prepared_payload_import_summary_carries_address_mode_and_page_ranges() {
        let arm_payload_import = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Arm, 1),
            test_prepared_register_payload(1),
        );
        let thumb_payload_import = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_3000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![thumb_payload_import, arm_payload_import], vec![block_memory_payload_import]);
        let summary = payload_imports.summary();
        let (arm_page_index, _) = prepared_register_entry_page_slot(0x0800_0000, ArmExecutionMode::Arm).expect("ARM import should be page-backed");
        let (thumb_page_index, _) = prepared_register_entry_page_slot(0x0800_3000, ArmExecutionMode::Thumb).expect("Thumb import should be page-backed");

        assert_eq!(summary.payload_import_batch_count(), 1);
        assert_eq!(summary.run_count(), 3);
        assert_eq!(summary.register_payload_count(), 2);
        assert_eq!(summary.block_memory_payload_count(), 1);
        assert_eq!(summary.arm_payload_count(), 1);
        assert_eq!(summary.thumb_payload_count(), 2);
        assert_eq!(summary.first_instruction_address(), Some(0x0800_0000));
        assert_eq!(summary.last_instruction_address(), Some(0x0800_3000));
        assert_eq!(summary.first_page_index(), Some(arm_page_index.min(thumb_page_index)));
        assert_eq!(summary.last_page_index(), Some(arm_page_index.max(thumb_page_index)));
    }

    #[test]
    fn static_prepared_payload_imports_are_grouped_by_page() {
        let register_payload_page_one = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let register_payload_page_zero = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload_page_zero = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );

        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![register_payload_page_one, register_payload_page_zero],
            vec![block_memory_payload_page_zero],
        );

        assert_eq!(payload_imports.page_group_count(), 2);
        assert_eq!(payload_imports.register_payload_imports[0], register_payload_page_zero);
        assert_eq!(payload_imports.register_payload_imports[1], register_payload_page_one);
        assert_eq!(payload_imports.page_groups[0].execution_mode, ArmExecutionMode::Thumb);
        assert_eq!(payload_imports.page_groups[0].page_index, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_count, 1);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_count, 1);
        assert_eq!(payload_imports.page_groups[1].execution_mode, ArmExecutionMode::Thumb);
        assert_eq!(payload_imports.page_groups[1].page_index, 1);
        assert_eq!(payload_imports.page_groups[1].register_payload_start, 1);
        assert_eq!(payload_imports.page_groups[1].register_payload_count, 1);
        assert_eq!(payload_imports.page_groups[1].block_memory_payload_count, 0);
    }

    #[test]
    fn static_prepared_payload_ordered_shard_finish_preserves_single_page_mode_layout() {
        let register_payload_first = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_9000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let register_payload_second = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_9002, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_9004, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let mut payload_imports_builder = GbaMachineArm7tdmiPreparedPayloadImportBuilder::with_capacity(2, 1);
        payload_imports_builder.push_register_payload_import(register_payload_first);
        payload_imports_builder.push_register_payload_import(register_payload_second);
        payload_imports_builder.push_block_memory_payload_import(block_memory_payload);
        let (page_index, _) = prepared_register_entry_page_slot(0x0800_9000, ArmExecutionMode::Thumb).expect("test address should be page-backed");

        let payload_imports = payload_imports_builder
            .finish_ordered_shard_if_non_empty(GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page {
                execution_mode: ArmExecutionMode::Thumb,
                page_index,
            })
            .expect("ordered shard should finish");

        assert_eq!(payload_imports.register_payload_imports[0], register_payload_first);
        assert_eq!(payload_imports.register_payload_imports[1], register_payload_second);
        assert_eq!(payload_imports.block_memory_payload_imports[0], block_memory_payload);
        assert_eq!(payload_imports.register_unpaged_start, 2);
        assert_eq!(payload_imports.block_memory_unpaged_start, 1);
        assert_eq!(payload_imports.page_group_count(), 1);
        assert_eq!(payload_imports.page_groups[0].execution_mode, ArmExecutionMode::Thumb);
        assert_eq!(payload_imports.page_groups[0].page_index, page_index);
        assert_eq!(payload_imports.page_groups[0].register_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_count, 2);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_count, 1);
    }

    #[test]
    fn static_prepared_payload_page_groups_keep_mixed_modes_contiguous() {
        let arm_payload_first = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Arm, 1),
            test_prepared_register_payload(1),
        );
        let thumb_payload_between_arm_slots = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let arm_payload_second = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0004, ArmExecutionMode::Arm, 1),
            test_prepared_register_payload(1),
        );
        let arm_block_memory_payload = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0008, ArmExecutionMode::Arm, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let thumb_block_memory_payload = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_000A, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );

        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![
                arm_payload_first,
                thumb_payload_between_arm_slots,
                arm_payload_second,
            ],
            vec![thumb_block_memory_payload, arm_block_memory_payload],
        );

        assert_eq!(payload_imports.page_group_count(), 2);
        assert_eq!(payload_imports.register_payload_imports[0], arm_payload_first);
        assert_eq!(payload_imports.register_payload_imports[1], arm_payload_second);
        assert_eq!(payload_imports.register_payload_imports[2], thumb_payload_between_arm_slots);
        assert_eq!(payload_imports.block_memory_payload_imports[0], arm_block_memory_payload);
        assert_eq!(payload_imports.block_memory_payload_imports[1], thumb_block_memory_payload);
        assert_eq!(payload_imports.page_groups[0].execution_mode, ArmExecutionMode::Arm);
        assert_eq!(payload_imports.page_groups[0].page_index, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_count, 2);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_count, 1);
        assert_eq!(payload_imports.page_groups[1].execution_mode, ArmExecutionMode::Thumb);
        assert_eq!(payload_imports.page_groups[1].page_index, 0);
        assert_eq!(payload_imports.page_groups[1].register_payload_start, 2);
        assert_eq!(payload_imports.page_groups[1].register_payload_count, 1);
        assert_eq!(payload_imports.page_groups[1].block_memory_payload_start, 1);
        assert_eq!(payload_imports.page_groups[1].block_memory_payload_count, 1);
    }

    #[test]
    fn static_prepared_payload_imports_keep_unpaged_payloads_in_tail() {
        let page_backed_register_payload = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let unpaged_register_payload = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0200_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let page_backed_block_memory_payload = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0004, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let unpaged_block_memory_payload = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0200_0002, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );

        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![unpaged_register_payload, page_backed_register_payload],
            vec![unpaged_block_memory_payload, page_backed_block_memory_payload],
        );

        assert_eq!(payload_imports.page_group_count(), 1);
        assert_eq!(payload_imports.register_payload_imports[0], page_backed_register_payload);
        assert_eq!(payload_imports.block_memory_payload_imports[0], page_backed_block_memory_payload);
        assert_eq!(payload_imports.unpaged_register_payload_imports(), &[unpaged_register_payload]);
        assert_eq!(payload_imports.unpaged_block_memory_payload_imports(), &[unpaged_block_memory_payload]);
        assert_eq!(payload_imports.page_groups[0].register_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].register_payload_count, 1);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_start, 0);
        assert_eq!(payload_imports.page_groups[0].block_memory_payload_count, 1);
    }

    #[test]
    fn static_prepared_payload_imports_order_unpaged_payload_tails_by_address() {
        let unpaged_register_payload_low = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0200_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let unpaged_register_payload_high = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0200_0020, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let unpaged_block_memory_payload_low = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0200_0002, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let unpaged_block_memory_payload_high = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0200_0022, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );

        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(
            vec![unpaged_register_payload_high, unpaged_register_payload_low],
            vec![
                unpaged_block_memory_payload_high,
                unpaged_block_memory_payload_low,
            ],
        );

        assert_eq!(
            payload_imports.unpaged_register_payload_imports(),
            &[unpaged_register_payload_low, unpaged_register_payload_high]
        );
        assert_eq!(
            payload_imports.unpaged_block_memory_payload_imports(),
            &[
                unpaged_block_memory_payload_low,
                unpaged_block_memory_payload_high
            ]
        );
    }

    #[test]
    fn static_prepared_payload_import_reuses_table_staging_buffers() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let register_payload_import = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let block_memory_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
                1,
                1,
                GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
                false,
            ),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![register_payload_import], vec![block_memory_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports, |_, _| ArenaHandle::dummy());
        let register_staging_capacity = table
            .prepared_payload_import_staging
            .register_payload_imports
            .capacity();
        let block_memory_staging_capacity = table
            .prepared_payload_import_staging
            .block_memory_payload_imports
            .capacity();

        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports, |_, _| ArenaHandle::dummy());

        assert_eq!(
            table
                .prepared_payload_import_staging
                .register_payload_imports
                .capacity(),
            register_staging_capacity
        );
        assert_eq!(
            table
                .prepared_payload_import_staging
                .block_memory_payload_imports
                .capacity(),
            block_memory_staging_capacity
        );
        assert_eq!(
            table
                .prepared_register_effect_payload(0x0800_0000, ArmExecutionMode::Thumb)
                .op_count(),
            1
        );
        assert_eq!(
            table
                .prepared_memory_effect_payload(0x0800_0002, ArmExecutionMode::Thumb)
                .op_count(),
            1
        );
    }

    #[test]
    fn static_prepared_payload_batch_group_import_keeps_unpaged_tails_after_all_pages() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let unpaged_register_payload = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0200_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(1),
        );
        let page_backed_register_payload = GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
            GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1),
            test_prepared_register_payload(2),
        );
        let unpaged_payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![unpaged_register_payload], Vec::new());
        let page_payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(vec![page_backed_register_payload], Vec::new());
        let payload_import_batch_group = GbaMachineArm7tdmiPreparedPayloadImportBatchGroup::new(vec![unpaged_payload_imports, page_payload_imports], 2);

        assert_eq!(payload_import_batch_group.page_group_count(), 1);
        table.reserve_static_prepared_payload_import_summary_capacity(payload_import_batch_group.summary());
        table.import_static_prepared_payload_batch_group_after_capacity_reserve(&payload_import_batch_group, |_, _| ArenaHandle::dummy());

        assert_eq!(
            table
                .prepared_register_effect_payload(0x0200_0000, ArmExecutionMode::Thumb)
                .op_count(),
            1
        );
        assert_eq!(
            table
                .prepared_register_effect_payload(0x0800_0000, ArmExecutionMode::Thumb)
                .op_count(),
            2
        );
    }

    #[test]
    fn static_prepared_payload_import_stages_direct_payload_only_for_selected_direct_memory_entry() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            1,
            1,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );
        let direct_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
            ),
            direct_memory_payload,
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![direct_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| ArenaHandle::dummy());
        let staged_direct_import = staged_payload_imports.block_memory_payload_imports()[0];
        let direct_memory_payload_handle = staged_direct_import.direct_memory_payload_handle();

        assert_eq!(
            staged_direct_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        );
        assert!(!direct_memory_payload_handle.is_dummy());
        assert_eq!(
            table
                .prepared_direct_memory_effect_payload_for_handle(direct_memory_payload_handle)
                .memory_op_count(),
            1
        );
    }

    #[test]
    fn static_prepared_payload_import_clears_direct_payload_when_later_selection_is_block_memory() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0800_0000;
        let direct_layout = EffectGraphMemoryEffectLayout::direct_read(3, 0, 4, 0);
        let copy_layout = EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0);
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            11,
            0x7FF,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );
        let direct_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                instruction_address,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                11,
                direct_layout,
            ),
            direct_memory_payload,
        );
        let copy_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                instruction_address,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                10,
                copy_layout,
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![direct_payload_import, copy_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| ArenaHandle::dummy());
        let staged_direct_import = staged_payload_imports.block_memory_payload_imports()[0];
        let staged_copy_import = staged_payload_imports.block_memory_payload_imports()[1];

        assert!(!staged_direct_import.direct_memory_payload_handle().is_dummy());
        assert_eq!(
            staged_copy_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert!(staged_copy_import.direct_memory_payload_handle().is_dummy());

        table.attach_static_prepared_block_memory_payload_entry(
            staged_direct_import.execution_block_handle(),
            staged_direct_import.selected_memory_entry(),
            staged_direct_import.selected_memory_effect_layout(),
            staged_direct_import.selected_exit_contract(),
            staged_direct_import.direct_memory_payload_handle(),
            staged_direct_import.memory_payload_handle(),
            staged_direct_import.bulk_memory_plan_handle(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            staged_copy_import.execution_block_handle(),
            staged_copy_import.selected_memory_entry(),
            staged_copy_import.selected_memory_effect_layout(),
            staged_copy_import.selected_exit_contract(),
            staged_copy_import.direct_memory_payload_handle(),
            staged_copy_import.memory_payload_handle(),
            staged_copy_import.bulk_memory_plan_handle(),
        );

        let execution_block = table.execution_block(staged_copy_import.execution_block_handle());
        assert_eq!(
            execution_block.prepared_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert!(
            execution_block
                .prepared_direct_memory_payload_handle()
                .is_dummy()
        );
    }

    #[test]
    fn static_prepared_payload_import_stages_bulk_plan_only_for_selected_dense_memory_entry() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let dense_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(0x0800_0000, ArmExecutionMode::Thumb, 4),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![dense_payload_import]);
        let bulk_memory_plan_handle = ArenaHandle::new(5, 7);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| bulk_memory_plan_handle);
        let staged_dense_import = staged_payload_imports.block_memory_payload_imports()[0];

        assert_eq!(
            staged_dense_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
        );
        assert_eq!(staged_dense_import.bulk_memory_plan_handle(), bulk_memory_plan_handle);
    }

    #[test]
    fn static_prepared_payload_import_clears_bulk_plan_when_later_selection_is_block_memory() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0800_0000;
        let dense_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(instruction_address, ArmExecutionMode::Thumb, 4),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let block_memory_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(instruction_address, ArmExecutionMode::Thumb, 8),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![dense_payload_import, block_memory_payload_import]);
        let bulk_memory_plan_handle = ArenaHandle::new(5, 7);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| bulk_memory_plan_handle);
        let staged_dense_import = staged_payload_imports.block_memory_payload_imports()[0];
        let staged_block_import = staged_payload_imports.block_memory_payload_imports()[1];

        assert_eq!(
            staged_dense_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
        );
        assert_eq!(staged_dense_import.bulk_memory_plan_handle(), bulk_memory_plan_handle);
        assert_eq!(
            staged_block_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert!(staged_block_import.bulk_memory_plan_handle().is_dummy());

        table.attach_static_prepared_block_memory_payload_entry(
            staged_dense_import.execution_block_handle(),
            staged_dense_import.selected_memory_entry(),
            staged_dense_import.selected_memory_effect_layout(),
            staged_dense_import.selected_exit_contract(),
            staged_dense_import.direct_memory_payload_handle(),
            staged_dense_import.memory_payload_handle(),
            staged_dense_import.bulk_memory_plan_handle(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            staged_block_import.execution_block_handle(),
            staged_block_import.selected_memory_entry(),
            staged_block_import.selected_memory_effect_layout(),
            staged_block_import.selected_exit_contract(),
            staged_block_import.direct_memory_payload_handle(),
            staged_block_import.memory_payload_handle(),
            staged_block_import.bulk_memory_plan_handle(),
        );

        let execution_block = table.execution_block(staged_block_import.execution_block_handle());
        assert_eq!(
            execution_block.prepared_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert!(execution_block.prepared_bulk_memory_plan_handle().is_dummy());
    }

    #[test]
    fn static_prepared_staged_payload_import_uses_staged_memory_payload_for_same_slot_selection() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let copy_layout = EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0);
        let direct_layout = EffectGraphMemoryEffectLayout::direct_read(3, 0, 4, 0);
        let copy_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
                10,
                copy_layout,
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let direct_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                11,
                direct_layout,
            ),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![copy_payload_import, direct_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        let staged_payload_imports = table.stage_static_prepared_payload_imports(&payload_imports, |_, _| ArenaHandle::dummy());
        let staged_copy_import = staged_payload_imports.block_memory_payload_imports()[0];
        let staged_direct_import = staged_payload_imports.block_memory_payload_imports()[1];

        assert_eq!(
            staged_copy_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert_eq!(
            staged_direct_import.selected_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory
        );
        assert!(!staged_copy_import.memory_payload_handle().is_dummy());
        assert!(staged_direct_import.memory_payload_handle().is_dummy());

        let entry = table.prepared_memory_entry(0x0800_0000, ArmExecutionMode::Thumb);
        let payload = table.prepared_memory_effect_payload(0x0800_0000, ArmExecutionMode::Thumb);
        assert_eq!(entry.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(entry.op_count(), 10);
        assert_eq!(payload.kind(), GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(payload.memory_effect_layout(), copy_layout);
    }

    #[test]
    fn static_prepared_register_import_page_vector_reserve_materializes_import_pages() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let imports = [
            GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
                GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Arm, 1),
                test_prepared_register_payload(1),
            ),
            GbaMachineArm7tdmiPreparedRegisterPayloadImport::new(
                GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_3000, ArmExecutionMode::Thumb, 2),
                test_prepared_register_payload(2),
            ),
        ];
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(imports.to_vec(), Vec::new());

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);

        assert_eq!(table.arm_static_run_pages.len(), 2);
        assert_eq!(table.thumb_static_run_pages.len(), 4);
        assert_eq!(table.static_prepared.arm_prepared_register_payload_pages.len(), 2);
        assert_eq!(
            table
                .static_prepared
                .thumb_prepared_register_payload_pages
                .len(),
            4
        );
        assert!(table.arm_static_run_pages[0].is_none());
        assert!(table.arm_static_run_pages[1].is_some());
        assert!(table.thumb_static_run_pages[..3].iter().all(Option::is_none));
        assert!(table.thumb_static_run_pages[3].is_some());
        assert!(table.static_prepared.arm_prepared_register_payload_pages[1].is_some());
        assert!(table.static_prepared.thumb_prepared_register_payload_pages[3].is_some());
        assert_eq!(
            table
                .static_prepared
                .arm_prepared_block_memory_entry_pages
                .len(),
            0
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_reject_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_reject_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_success_min_cycle_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_success_min_cycle_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_runtime_cycle_floor_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_runtime_cycle_floor_pages
                .is_empty()
        );
    }

    #[test]
    fn static_prepared_block_memory_import_page_vector_reserve_materializes_import_pages() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let imports = [
            GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
                GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Arm, 1),
                GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
            ),
            GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
                GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(0x0800_4000, ArmExecutionMode::Thumb, 3),
                GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
            ),
        ];
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), imports.to_vec());

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);

        assert_eq!(table.arm_static_run_pages.len(), 3);
        assert_eq!(table.thumb_static_run_pages.len(), 5);
        assert_eq!(
            table
                .static_prepared
                .arm_prepared_block_memory_entry_pages
                .len(),
            3
        );
        assert_eq!(
            table
                .static_prepared
                .thumb_prepared_block_memory_entry_pages
                .len(),
            5
        );
        assert_eq!(
            table
                .static_prepared
                .arm_prepared_direct_memory_payload_pages
                .len(),
            3
        );
        assert_eq!(
            table
                .static_prepared
                .thumb_prepared_direct_memory_payload_pages
                .len(),
            5
        );
        assert_eq!(table.static_prepared.arm_prepared_memory_payload_pages.len(), 3);
        assert_eq!(table.static_prepared.thumb_prepared_memory_payload_pages.len(), 5);
        assert!(table.arm_static_run_pages[..2].iter().all(Option::is_none));
        assert!(table.arm_static_run_pages[2].is_some());
        assert!(table.thumb_static_run_pages[..4].iter().all(Option::is_none));
        assert!(table.thumb_static_run_pages[4].is_some());
        assert!(table.static_prepared.arm_prepared_block_memory_entry_pages[2].is_some());
        assert!(table.static_prepared.thumb_prepared_block_memory_entry_pages[4].is_some());
        assert!(table.static_prepared.arm_prepared_direct_memory_payload_pages[2].is_some());
        assert!(table.static_prepared.thumb_prepared_direct_memory_payload_pages[4].is_some());
        assert!(table.static_prepared.arm_prepared_memory_payload_pages[2].is_some());
        assert!(table.static_prepared.thumb_prepared_memory_payload_pages[4].is_some());
        assert_eq!(table.static_prepared.arm_prepared_register_payload_pages.len(), 0);
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_reject_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_reject_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_success_min_cycle_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_success_min_cycle_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .arm_runtime_cycle_floor_pages
                .is_empty()
        );
        assert!(
            table
                .prepared_static_runtime_feedback
                .thumb_runtime_cycle_floor_pages
                .is_empty()
        );
    }
}
