use common_types::{Arena, ArenaHandle};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::{
    ArmDataProcessingImmediateEffect, ArmDataProcessingRegisterEffect, ThumbAddressOperationEffect, ThumbDataProcessingEffect, ThumbRegisterOperationEffect,
};
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlan, EffectGraphMemoryEffectLayout, EffectGraphPreparedControlEntryContract, EffectGraphPreparedControlEntryKind,
    EffectGraphPreparedEntryKey, EffectGraphPreparedExitContract, EffectGraphPreparedMemoryEntryContract, EffectGraphPreparedMemoryEntryKind,
    EffectGraphPreparedRegisterEntryContract, EffectInstructionSet,
};
use std::sync::Arc;

use crate::gba_machine::arm7tdmi_instruction_addressing::static_instruction_fetch_timing_plan;
use crate::gba_machine::arm7tdmi_prepared_execution_exit::GbaMachineArm7tdmiPreparedExecutionExitKind;
use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT, GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    GbaMachineArm7tdmiPreparedRuntimeSuppressionReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
};

pub(super) const GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION: u32 = 0;
pub(super) const GBA_ARM7TDMI_PREPARED_STATIC_DYNAMIC_EXIT_MIN_CYCLE_BUDGET: u32 = 32;
const GBA_ARM7TDMI_PREPARED_STATIC_DIRECT_MEMORY_DYNAMIC_EXIT_MIN_CYCLE_BUDGET: u32 = 12;
const GBA_ARM7TDMI_STATIC_ROM_BASE_ADDRESS: u32 = 0x0800_0000;
const GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT: usize = 4096;
pub(super) const GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT: usize = GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT / 2;
const GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_KIND_SHIFT: u16 = 14;
const GBA_ARM7TDMI_PREPARED_MEMORY_ENTRY_OP_COUNT_MASK: u16 = 0x3FFF;
const GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD: u8 = 8;
pub(super) const GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT: usize = 64;
pub const GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT: usize = GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT;

type GbaMachineArm7tdmiExecutionBlockHandlePage = Box<[ArenaHandle]>;
type GbaMachineArm7tdmiPreparedPayloadHandlePage = Box<[ArenaHandle]>;
type GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage = Box<[GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadSlot]>;
type GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage = Box<[u16]>;
type GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage = Box<[u8]>;
type GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage = Box<[u8]>;
type GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage = Box<[u16]>;
type GbaMachineArm7tdmiPreparedEntryPageSlot = (usize, usize);
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_HEAD_INDEX_EMPTY: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedLocalArenaHandleSlot {
    owner_handle: ArenaHandle,
    payload_handle: ArenaHandle,
}

impl GbaMachineArm7tdmiPreparedLocalArenaHandleSlot {
    const fn new(
        owner_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) -> Self {
        Self { owner_handle, payload_handle }
    }

    fn payload_handle_for_owner_handle(
        self,
        owner_handle: ArenaHandle,
    ) -> ArenaHandle {
        if self.owner_handle == owner_handle {
            self.payload_handle
        } else {
            ArenaHandle::dummy()
        }
    }
}

#[derive(Debug, Default)]
struct GbaMachineArm7tdmiPreparedLocalArenaHandleSlots {
    slots: Vec<GbaMachineArm7tdmiPreparedLocalArenaHandleSlot>,
}

impl GbaMachineArm7tdmiPreparedLocalArenaHandleSlots {
    fn clear(&mut self) {
        self.slots.clear();
    }

    fn payload_handle_for_owner_handle(
        &self,
        owner_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.slots
            .get(owner_handle.index())
            .copied()
            .map_or_else(ArenaHandle::dummy, |slot| slot.payload_handle_for_owner_handle(owner_handle))
    }

    fn record_payload_handle_for_owner_handle(
        &mut self,
        owner_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy() {
            return;
        }
        let handle_index = owner_handle.index();
        if self.slots.len() <= handle_index {
            self.slots
                .resize(handle_index.saturating_add(1), GbaMachineArm7tdmiPreparedLocalArenaHandleSlot::default());
        }
        self.slots[handle_index] = GbaMachineArm7tdmiPreparedLocalArenaHandleSlot::new(owner_handle, payload_handle);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
    is_suppressed: bool,
    source: Option<GbaMachineArm7tdmiPreparedRuntimeSuppressionSource>,
}

impl GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
    const fn new(
        is_suppressed: bool,
        source: Option<GbaMachineArm7tdmiPreparedRuntimeSuppressionSource>,
    ) -> Self {
        Self { is_suppressed, source }
    }

    pub(super) const fn suppressed_without_source() -> Self {
        Self::new(true, None)
    }

    pub(super) const fn is_suppressed(self) -> bool {
        self.is_suppressed
    }

    pub(super) const fn source(self) -> Option<GbaMachineArm7tdmiPreparedRuntimeSuppressionSource> {
        self.source
    }
}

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
    vec![ArenaHandle::dummy(); GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn new_prepared_static_runtime_reject_page() -> GbaMachineArm7tdmiPreparedStaticRuntimeRejectPage {
    vec![0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn new_prepared_static_runtime_suppression_source_page() -> GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage {
    vec![0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn new_prepared_static_success_min_cycle_page() -> GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage {
    vec![0; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn new_prepared_static_span_head_index_page() -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage {
    vec![GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_HEAD_INDEX_EMPTY; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn encode_prepared_static_runtime_suppression_source(source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource) -> u8 {
    let encoded_index = source
        .reason()
        .index()
        .saturating_mul(GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT)
        .saturating_add(source.entry_class().index())
        .saturating_add(1);
    u8::try_from(encoded_index).unwrap_or(u8::MAX)
}

fn decode_prepared_static_runtime_suppression_source(encoded_source: u8) -> Option<GbaMachineArm7tdmiPreparedRuntimeSuppressionSource> {
    if encoded_source == 0 {
        return None;
    }
    let source_index = usize::from(encoded_source.saturating_sub(1));
    let reason_index = source_index / GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT;
    let entry_class_index = source_index % GBA_MACHINE_ARM7TDMI_PREPARED_EFFECT_BLOCK_ENTRY_CLASS_COUNT;
    let reason = GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ALL
        .get(reason_index)
        .copied()
        .unwrap_or(GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::Unknown);
    let entry_class = GbaMachineArm7tdmiPreparedEffectBlockEntryClass::ALL
        .get(entry_class_index)
        .copied()
        .unwrap_or(GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown);
    Some(GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(reason, entry_class))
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

    pub(super) const fn instruction_address(self) -> u32 {
        self.prepared_entry_key.entry_address() as u32
    }

    pub(super) fn execution_mode(self) -> Option<ArmExecutionMode> {
        match self.prepared_entry_key.instruction_set() {
            EffectInstructionSet::ARM7TDMI_ARM => Some(ArmExecutionMode::Arm),
            EffectInstructionSet::ARM7TDMI_THUMB => Some(ArmExecutionMode::Thumb),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiExecutableEffectBlockKind {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPreparedControlEntryImport {
    execution_mode: ArmExecutionMode,
    contract: EffectGraphPreparedControlEntryContract,
}

impl Default for GbaMachineArm7tdmiPreparedRegisterEntryImport {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            contract: EffectGraphPreparedRegisterEntryContract::default(),
        }
    }
}

impl Default for GbaMachineArm7tdmiPreparedControlEntryImport {
    fn default() -> Self {
        Self {
            execution_mode: ArmExecutionMode::Arm,
            contract: EffectGraphPreparedControlEntryContract::default(),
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
    bulk_memory_plan_handle: ArenaHandle,
    page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedControlPayloadImport {
    entry_import: GbaMachineArm7tdmiPreparedControlEntryImport,
    page_slot: Option<GbaMachineArm7tdmiPreparedEntryPageSlot>,
}

#[derive(Debug, Default)]
pub struct GbaMachineArm7tdmiPreparedPayloadImports {
    register_payload_imports: Box<[GbaMachineArm7tdmiPreparedRegisterPayloadImport]>,
    block_memory_payload_imports: Box<[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]>,
    control_payload_imports: Box<[GbaMachineArm7tdmiPreparedControlPayloadImport]>,
    register_unpaged_start: usize,
    block_memory_unpaged_start: usize,
    control_unpaged_start: usize,
    page_groups: Box<[GbaMachineArm7tdmiPreparedPayloadImportPageGroup]>,
    register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    control_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiPreparedPayloadImportSummary {
    payload_import_batch_count: usize,
    run_count: usize,
    unpaged_run_count: usize,
    register_payload_count: usize,
    unpaged_register_payload_count: usize,
    block_memory_payload_count: usize,
    unpaged_block_memory_payload_count: usize,
    control_payload_count: usize,
    unpaged_control_payload_count: usize,
    arm_payload_count: usize,
    thumb_payload_count: usize,
    first_instruction_address: Option<u32>,
    last_instruction_address: Option<u32>,
    first_page_index: Option<usize>,
    last_page_index: Option<usize>,
    register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    control_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
}

#[derive(Debug, Default)]
pub struct GbaMachineArm7tdmiPreparedPayloadImportBatchGroup {
    payload_import_batches: Box<[GbaMachineArm7tdmiPreparedPayloadImports]>,
    payload_build_shard_count: usize,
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
    control_payload_start: usize,
    control_payload_count: usize,
}

#[derive(Debug, Default)]
#[cfg(test)]
pub(super) struct GbaMachineArm7tdmiStagedPreparedPayloadImports {
    register_payload_imports: Box<[GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport]>,
    block_memory_payload_imports: Box<[GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport]>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg(test)]
pub(super) struct GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
    payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    import_key: GbaMachineArm7tdmiStaticPreparedPayloadImportKey,
    execution_block_handle: ArenaHandle,
    payload_handle: ArenaHandle,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg(test)]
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

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
struct GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
    instruction_address: u32,
    execution_mode_rank: u8,
    payload_kind_rank: u8,
}

pub(super) struct GbaMachineArm7tdmiPreparedPayloadImportBuilder {
    register_payload_imports: Option<Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>>,
    register_payload_capacity_hint: usize,
    block_memory_payload_imports: Option<Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>>,
    block_memory_payload_capacity_hint: usize,
    control_payload_imports: Option<Vec<GbaMachineArm7tdmiPreparedControlPayloadImport>>,
    control_payload_capacity_hint: usize,
}

#[cfg(test)]
#[derive(Default)]
struct GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<T> {
    arm: GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T>,
    thumb: GbaMachineArm7tdmiPreparedPayloadImportModeBuckets<T>,
}

#[cfg(test)]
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
    #[cfg(test)]
    fn from_payload_import_vectors(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        mut block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
        mut control_payload_imports: Vec<GbaMachineArm7tdmiPreparedControlPayloadImport>,
    ) -> Self {
        block_memory_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        control_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        let (register_payload_imports, register_unpaged_start, register_page_reserve) =
            order_static_prepared_register_payload_imports(register_payload_imports);
        let (block_memory_payload_imports, block_memory_unpaged_start, block_memory_page_reserve) =
            order_static_prepared_block_memory_payload_imports(block_memory_payload_imports);
        let (control_payload_imports, control_unpaged_start, control_page_reserve) = order_static_prepared_control_payload_imports(control_payload_imports);

        let page_groups =
            collect_static_prepared_payload_import_page_groups(&register_payload_imports, &block_memory_payload_imports, &control_payload_imports);

        let mut payload_imports = Self {
            register_payload_imports: register_payload_imports.into_boxed_slice(),
            block_memory_payload_imports: block_memory_payload_imports.into_boxed_slice(),
            control_payload_imports: control_payload_imports.into_boxed_slice(),
            register_unpaged_start,
            block_memory_unpaged_start,
            control_unpaged_start,
            page_groups: page_groups.into_boxed_slice(),
            register_page_reserve,
            block_memory_page_reserve,
            control_page_reserve,
            summary: GbaMachineArm7tdmiPreparedPayloadImportSummary::default(),
        };
        payload_imports.summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::from_payload_imports(&payload_imports);
        payload_imports
    }

    fn from_ordered_shard_payload_import_vectors(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        mut block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
        mut control_payload_imports: Vec<GbaMachineArm7tdmiPreparedControlPayloadImport>,
        layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
    ) -> Self {
        block_memory_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        control_payload_imports.retain(|payload_import| payload_import.entry_import().has_valid_exit_contract());
        let (
            register_unpaged_start,
            block_memory_unpaged_start,
            control_unpaged_start,
            register_page_reserve,
            block_memory_page_reserve,
            control_page_reserve,
            page_groups,
        ) = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => {
                (0, 0, 0, Default::default(), Default::default(), Default::default(), Vec::new())
            }
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { execution_mode, page_index } => {
                let register_page_reserve = page_reserve_for_payload_import_page(execution_mode, page_index, !register_payload_imports.is_empty());
                let block_memory_page_reserve = page_reserve_for_payload_import_page(execution_mode, page_index, !block_memory_payload_imports.is_empty());
                let control_page_reserve = page_reserve_for_payload_import_page(execution_mode, page_index, !control_payload_imports.is_empty());
                let page_groups = vec![GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
                    execution_mode,
                    page_index,
                    register_payload_start: 0,
                    register_payload_count: register_payload_imports.len(),
                    block_memory_payload_start: 0,
                    block_memory_payload_count: block_memory_payload_imports.len(),
                    control_payload_start: 0,
                    control_payload_count: control_payload_imports.len(),
                }];
                (
                    register_payload_imports.len(),
                    block_memory_payload_imports.len(),
                    control_payload_imports.len(),
                    register_page_reserve,
                    block_memory_page_reserve,
                    control_page_reserve,
                    page_groups,
                )
            }
        };

        let mut payload_imports = Self {
            register_payload_imports: register_payload_imports.into_boxed_slice(),
            block_memory_payload_imports: block_memory_payload_imports.into_boxed_slice(),
            control_payload_imports: control_payload_imports.into_boxed_slice(),
            register_unpaged_start,
            block_memory_unpaged_start,
            control_unpaged_start,
            page_groups: page_groups.into_boxed_slice(),
            register_page_reserve,
            block_memory_page_reserve,
            control_page_reserve,
            summary: GbaMachineArm7tdmiPreparedPayloadImportSummary::default(),
        };
        payload_imports.summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::from_ordered_shard_payload_imports(&payload_imports, layout);
        payload_imports
    }

    #[cfg(test)]
    pub(super) fn new(
        register_payload_imports: Vec<GbaMachineArm7tdmiPreparedRegisterPayloadImport>,
        block_memory_payload_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport>,
    ) -> Self {
        Self::from_payload_import_vectors(register_payload_imports, block_memory_payload_imports, Vec::new())
    }

    pub fn payload_count(&self) -> usize {
        self.register_payload_imports
            .len()
            .saturating_add(self.block_memory_payload_imports.len())
            .saturating_add(self.control_payload_imports.len())
    }

    pub fn is_empty(&self) -> bool {
        self.payload_count() == 0
    }

    fn has_page_groups(&self) -> bool {
        !self.page_groups.is_empty()
    }

    fn has_unpaged_payload_imports(&self) -> bool {
        self.register_unpaged_start < self.register_payload_imports.len()
            || self.block_memory_unpaged_start < self.block_memory_payload_imports.len()
            || self.control_unpaged_start < self.control_payload_imports.len()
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

    fn control_payload_imports_for_page_group(
        &self,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
    ) -> &[GbaMachineArm7tdmiPreparedControlPayloadImport] {
        let start = page_group.control_payload_start;
        let end = start.saturating_add(page_group.control_payload_count);
        self.control_payload_imports.get(start..end).unwrap_or_default()
    }

    fn unpaged_register_payload_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterPayloadImport] {
        &self.register_payload_imports[self.register_unpaged_start..]
    }

    fn unpaged_block_memory_payload_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport] {
        &self.block_memory_payload_imports[self.block_memory_unpaged_start..]
    }

    fn unpaged_control_payload_imports(&self) -> &[GbaMachineArm7tdmiPreparedControlPayloadImport] {
        &self.control_payload_imports[self.control_unpaged_start..]
    }

    #[cfg(test)]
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
        for payload_import in self.control_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            summary.observe_entry(entry_import.instruction_address(), entry_import.execution_mode(), payload_import.page_slot());
        }
        summary
    }

    fn ordered_shard_instruction_address_range(&self) -> (Option<u32>, Option<u32>) {
        let first_register_address = self
            .register_payload_imports
            .first()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let first_block_memory_address = self
            .block_memory_payload_imports
            .first()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let first_control_address = self
            .control_payload_imports
            .first()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let first_instruction_address = first_register_address
            .into_iter()
            .chain(first_block_memory_address)
            .chain(first_control_address)
            .min();

        let last_register_address = self
            .register_payload_imports
            .last()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let last_block_memory_address = self
            .block_memory_payload_imports
            .last()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let last_control_address = self
            .control_payload_imports
            .last()
            .map(|payload_import| payload_import.entry_import().instruction_address());
        let last_instruction_address = last_register_address
            .into_iter()
            .chain(last_block_memory_address)
            .chain(last_control_address)
            .max();

        (first_instruction_address, last_instruction_address)
    }

    pub const fn summary(&self) -> GbaMachineArm7tdmiPreparedPayloadImportSummary {
        self.summary
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportShardLayout {
    const fn execution_mode(self) -> ArmExecutionMode {
        match self {
            Self::Page { execution_mode, .. } | Self::Unpaged { execution_mode } => execution_mode,
        }
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportSummary {
    #[cfg(test)]
    fn from_payload_imports(payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports) -> Self {
        if payload_imports.is_empty() {
            return Self::default();
        }
        Self {
            payload_import_batch_count: 1,
            run_count: payload_imports.payload_count(),
            unpaged_run_count: payload_imports
                .unpaged_register_payload_imports()
                .len()
                .saturating_add(payload_imports.unpaged_block_memory_payload_imports().len())
                .saturating_add(payload_imports.unpaged_control_payload_imports().len()),
            register_payload_count: payload_imports.register_payload_imports.len(),
            unpaged_register_payload_count: payload_imports.unpaged_register_payload_imports().len(),
            block_memory_payload_count: payload_imports.block_memory_payload_imports.len(),
            unpaged_block_memory_payload_count: payload_imports.unpaged_block_memory_payload_imports().len(),
            control_payload_count: payload_imports.control_payload_imports.len(),
            unpaged_control_payload_count: payload_imports.unpaged_control_payload_imports().len(),
            register_page_reserve: payload_imports.register_page_reserve,
            block_memory_page_reserve: payload_imports.block_memory_page_reserve,
            control_page_reserve: payload_imports.control_page_reserve,
            ..payload_imports.payload_range_summary()
        }
    }

    fn from_ordered_shard_payload_imports(
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        layout: GbaMachineArm7tdmiPreparedPayloadImportShardLayout,
    ) -> Self {
        if payload_imports.is_empty() {
            return Self::default();
        }

        let execution_mode = layout.execution_mode();
        let run_count = payload_imports.payload_count();
        let (first_instruction_address, last_instruction_address) = payload_imports.ordered_shard_instruction_address_range();
        let page_index = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { page_index, .. } => Some(page_index),
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => None,
        };
        let (arm_payload_count, thumb_payload_count) = match execution_mode {
            ArmExecutionMode::Arm => (run_count, 0),
            ArmExecutionMode::Thumb => (0, run_count),
        };
        let unpaged_register_payload_count = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => payload_imports.register_payload_imports.len(),
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { .. } => 0,
        };
        let unpaged_block_memory_payload_count = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => payload_imports.block_memory_payload_imports.len(),
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { .. } => 0,
        };
        let unpaged_control_payload_count = match layout {
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Unpaged { .. } => payload_imports.control_payload_imports.len(),
            GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page { .. } => 0,
        };

        Self {
            payload_import_batch_count: 1,
            run_count,
            unpaged_run_count: unpaged_register_payload_count
                .saturating_add(unpaged_block_memory_payload_count)
                .saturating_add(unpaged_control_payload_count),
            register_payload_count: payload_imports.register_payload_imports.len(),
            unpaged_register_payload_count,
            block_memory_payload_count: payload_imports.block_memory_payload_imports.len(),
            unpaged_block_memory_payload_count,
            control_payload_count: payload_imports.control_payload_imports.len(),
            unpaged_control_payload_count,
            arm_payload_count,
            thumb_payload_count,
            first_instruction_address,
            last_instruction_address,
            first_page_index: page_index,
            last_page_index: page_index,
            register_page_reserve: payload_imports.register_page_reserve,
            block_memory_page_reserve: payload_imports.block_memory_page_reserve,
            control_page_reserve: payload_imports.control_page_reserve,
        }
    }

    pub const fn payload_import_batch_count(self) -> usize {
        self.payload_import_batch_count
    }

    pub const fn run_count(self) -> usize {
        self.run_count
    }

    const fn has_unpaged_payload_imports(self) -> bool {
        self.unpaged_run_count != 0
    }

    const fn has_page_payload_imports(self) -> bool {
        self.first_page_index.is_some()
    }

    pub const fn register_payload_count(self) -> usize {
        self.register_payload_count
    }

    pub const fn block_memory_payload_count(self) -> usize {
        self.block_memory_payload_count
    }

    pub const fn control_payload_count(self) -> usize {
        self.control_payload_count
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
        self.unpaged_run_count = self.unpaged_run_count.saturating_add(other.unpaged_run_count);
        self.register_payload_count = self
            .register_payload_count
            .saturating_add(other.register_payload_count);
        self.unpaged_register_payload_count = self
            .unpaged_register_payload_count
            .saturating_add(other.unpaged_register_payload_count);
        self.block_memory_payload_count = self
            .block_memory_payload_count
            .saturating_add(other.block_memory_payload_count);
        self.unpaged_block_memory_payload_count = self
            .unpaged_block_memory_payload_count
            .saturating_add(other.unpaged_block_memory_payload_count);
        self.control_payload_count = self
            .control_payload_count
            .saturating_add(other.control_payload_count);
        self.unpaged_control_payload_count = self
            .unpaged_control_payload_count
            .saturating_add(other.unpaged_control_payload_count);
        self.arm_payload_count = self.arm_payload_count.saturating_add(other.arm_payload_count);
        self.thumb_payload_count = self
            .thumb_payload_count
            .saturating_add(other.thumb_payload_count);
        self.merge_instruction_address_range(other);
        self.merge_page_range(other);
        self.register_page_reserve.merge(other.register_page_reserve);
        self.block_memory_page_reserve
            .merge(other.block_memory_page_reserve);
        self.control_page_reserve.merge(other.control_page_reserve);
    }

    #[cfg(test)]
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
    #[cfg(test)]
    pub fn new(
        payload_import_batches: Vec<GbaMachineArm7tdmiPreparedPayloadImports>,
        payload_build_shard_count: usize,
    ) -> Self {
        let mut summary = GbaMachineArm7tdmiPreparedPayloadImportSummary::default();
        for payload_imports in &payload_import_batches {
            summary.merge(payload_imports.summary());
        }
        Self::new_with_summary(payload_import_batches, payload_build_shard_count, summary)
    }

    pub fn new_with_summary(
        payload_import_batches: Vec<GbaMachineArm7tdmiPreparedPayloadImports>,
        payload_build_shard_count: usize,
        summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
    ) -> Self {
        Self {
            payload_import_batches: payload_import_batches.into_boxed_slice(),
            payload_build_shard_count,
            summary,
        }
    }

    fn into_payload_import_batches(self) -> Box<[GbaMachineArm7tdmiPreparedPayloadImports]> {
        self.payload_import_batches
    }

    pub const fn payload_build_shard_count(&self) -> usize {
        self.payload_build_shard_count
    }

    pub const fn summary(&self) -> GbaMachineArm7tdmiPreparedPayloadImportSummary {
        self.summary
    }

    #[cfg(test)]
    fn page_group_count(&self) -> usize {
        self.payload_import_batches
            .iter()
            .map(|payload_imports| payload_imports.page_groups.len())
            .sum()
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
            control_payload_start: 0,
            control_payload_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedPayloadImportPageGroup {
    #[cfg(test)]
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
            control_payload_start: 0,
            control_payload_count: 0,
        }
    }

    #[cfg(test)]
    const fn key(self) -> (usize, u8) {
        (self.page_index, prepared_payload_import_execution_mode_rank(self.execution_mode))
    }

    const fn has_register_payloads(self) -> bool {
        self.register_payload_count != 0
    }

    const fn has_block_memory_payloads(self) -> bool {
        self.block_memory_payload_count != 0
    }

    const fn has_control_payloads(self) -> bool {
        self.control_payload_count != 0
    }

    #[cfg(test)]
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
        if other.control_payload_count != 0 {
            if self.control_payload_count == 0 {
                self.control_payload_start = other.control_payload_start;
            } else {
                self.control_payload_start = self.control_payload_start.min(other.control_payload_start);
            }
            self.control_payload_count = self
                .control_payload_count
                .saturating_add(other.control_payload_count);
        }
    }
}

#[cfg(test)]
impl GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn payload_handle(self) -> ArenaHandle {
        self.payload_handle
    }
}

#[cfg(test)]
impl GbaMachineArm7tdmiStagedPreparedBlockMemoryPayloadImport {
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
    const INITIAL_CAPACITY_LIMIT: usize = 16;

    pub(super) fn with_capacity(
        register_payload_count: usize,
        block_memory_payload_count: usize,
        control_payload_count: usize,
    ) -> Self {
        Self {
            register_payload_imports: None,
            register_payload_capacity_hint: register_payload_count,
            block_memory_payload_imports: None,
            block_memory_payload_capacity_hint: block_memory_payload_count,
            control_payload_imports: None,
            control_payload_capacity_hint: control_payload_count,
        }
    }

    pub(super) fn push_register_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    ) {
        self.register_payload_imports
            .get_or_insert_with(|| Vec::with_capacity(Self::initial_capacity(self.register_payload_capacity_hint)))
            .push(payload_import);
    }

    pub(super) fn push_block_memory_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
    ) {
        if !payload_import.entry_import().has_valid_exit_contract() {
            return;
        }
        self.block_memory_payload_imports
            .get_or_insert_with(|| Vec::with_capacity(Self::initial_capacity(self.block_memory_payload_capacity_hint)))
            .push(payload_import);
    }

    pub(super) fn push_control_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedControlPayloadImport,
    ) {
        if !payload_import.entry_import().has_valid_exit_contract() {
            return;
        }
        self.control_payload_imports
            .get_or_insert_with(|| Vec::with_capacity(Self::initial_capacity(self.control_payload_capacity_hint)))
            .push(payload_import);
    }

    const fn initial_capacity(capacity_hint: usize) -> usize {
        if capacity_hint < Self::INITIAL_CAPACITY_LIMIT {
            capacity_hint
        } else {
            Self::INITIAL_CAPACITY_LIMIT
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.register_payload_imports
            .as_ref()
            .map_or(true, Vec::is_empty)
            && self
                .block_memory_payload_imports
                .as_ref()
                .map_or(true, Vec::is_empty)
            && self
                .control_payload_imports
                .as_ref()
                .map_or(true, Vec::is_empty)
    }

    #[cfg(test)]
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

        let register_payload_imports = self.register_payload_imports.unwrap_or_default();
        let block_memory_payload_imports = self.block_memory_payload_imports.unwrap_or_default();
        let control_payload_imports = self.control_payload_imports.unwrap_or_default();
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::from_ordered_shard_payload_import_vectors(
            register_payload_imports,
            block_memory_payload_imports,
            control_payload_imports,
            layout,
        );
        (!payload_imports.is_empty()).then_some(payload_imports)
    }

    #[cfg(test)]
    pub(super) fn finish(self) -> GbaMachineArm7tdmiPreparedPayloadImports {
        GbaMachineArm7tdmiPreparedPayloadImports::from_payload_import_vectors(
            self.register_payload_imports.unwrap_or_default(),
            self.block_memory_payload_imports.unwrap_or_default(),
            self.control_payload_imports.unwrap_or_default(),
        )
    }
}

#[cfg(test)]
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

#[cfg(test)]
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
    #[cfg(test)]
    pub(super) fn new(
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> Self {
        Self::new_with_bulk_memory_plan_handle(entry_import, direct_memory_payload, ArenaHandle::dummy())
    }

    pub(super) fn new_with_bulk_memory_plan_handle(
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        bulk_memory_plan_handle: ArenaHandle,
    ) -> Self {
        Self {
            entry_import,
            direct_memory_payload,
            bulk_memory_plan_handle,
            page_slot: prepared_register_entry_page_slot(entry_import.instruction_address(), entry_import.execution_mode()),
        }
    }

    pub(super) const fn entry_import(self) -> GbaMachineArm7tdmiPreparedBlockMemoryEntryImport {
        self.entry_import
    }

    pub(super) const fn direct_memory_payload(self) -> GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload {
        self.direct_memory_payload
    }

    pub(super) const fn bulk_memory_plan_handle(self) -> ArenaHandle {
        self.bulk_memory_plan_handle
    }

    pub(super) const fn page_slot(self) -> Option<GbaMachineArm7tdmiPreparedEntryPageSlot> {
        self.page_slot
    }
}

impl GbaMachineArm7tdmiPreparedControlPayloadImport {
    pub(super) fn new(entry_import: GbaMachineArm7tdmiPreparedControlEntryImport) -> Self {
        Self {
            entry_import,
            page_slot: prepared_register_entry_page_slot(entry_import.instruction_address(), entry_import.execution_mode()),
        }
    }

    pub(super) const fn entry_import(self) -> GbaMachineArm7tdmiPreparedControlEntryImport {
        self.entry_import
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

    pub(super) const fn kind(&self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.kind
    }

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) const fn memory_effect_layout(&self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub(super) const fn exit_contract(&self) -> EffectGraphPreparedExitContract {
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
    #[cfg(test)]
    pub(super) fn from_ops(ops: &[GbaMachineArm7tdmiPreparedRegisterEffectOp]) -> Self {
        Self::from_ops_with_exit_contract(ops, EffectGraphPreparedExitContract::none())
    }

    #[cfg(test)]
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

    pub(super) fn from_trusted_initialized_ops_with_exit_contract(
        ops: [GbaMachineArm7tdmiPreparedRegisterEffectOp; GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT],
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if op_count == 0 || usize::from(op_count) > GBA_ARM7TDMI_PREPARED_REGISTER_PAYLOAD_MAX_OP_COUNT {
            return Self::default();
        }
        Self { op_count, ops, exit_contract }
    }

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) fn op(
        &self,
        op_offset: usize,
    ) -> GbaMachineArm7tdmiPreparedRegisterEffectOp {
        if op_offset >= usize::from(self.op_count) {
            return GbaMachineArm7tdmiPreparedRegisterEffectOp::None;
        }
        self.ops[op_offset]
    }

    pub(super) const fn exit_contract(&self) -> EffectGraphPreparedExitContract {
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

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) const fn memory_op_offset(&self) -> u16 {
        self.memory_op_mask.trailing_zeros() as u16
    }

    pub(super) const fn memory_op_count(&self) -> u16 {
        self.memory_op_mask.count_ones() as u16
    }

    pub(super) const fn is_memory_op_offset(
        &self,
        op_offset: u16,
    ) -> bool {
        op_offset < u64::BITS as u16 && self.memory_op_mask & (1u64 << op_offset) != 0
    }

    pub(super) const fn register_op_start_offset(&self) -> u16 {
        self.register_op_start_offset
    }

    pub(super) const fn requires_opcode_direct_execution(&self) -> bool {
        self.requires_opcode_direct_execution
    }

    pub(super) const fn register_ops(&self) -> &GbaMachineArm7tdmiPreparedRegisterEffectPayload {
        &self.register_ops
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

    #[cfg(test)]
    pub(super) const fn from_packed(packed: u16) -> Self {
        Self { packed }
    }

    pub(super) const fn max_by_op_count(
        self,
        other: Self,
    ) -> Self {
        if other.op_count() > self.op_count() { other } else { self }
    }

    #[cfg(test)]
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

impl GbaMachineArm7tdmiPreparedControlEntryImport {
    pub const fn new_terminal_branch(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        instruction_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        let entry_key = EffectGraphPreparedEntryKey::new(
            instruction_address as u64,
            effect_instruction_set_for_execution_mode(execution_mode),
            GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION as u64,
        );
        Self {
            execution_mode,
            contract: EffectGraphPreparedControlEntryContract::terminal_branch(entry_key, instruction_count, exit_contract),
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.contract.entry_key().entry_address() as u32
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn kind(self) -> EffectGraphPreparedControlEntryKind {
        self.contract.kind()
    }

    pub const fn instruction_count(self) -> u16 {
        self.contract.instruction_count()
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.contract.exit_contract()
    }

    pub const fn is_noop(self) -> bool {
        self.contract.is_noop()
    }

    pub const fn has_valid_exit_contract(self) -> bool {
        if self.instruction_count() == 0 || self.exit_contract().is_noop() || !self.exit_contract().has_dynamic_exit() {
            return false;
        }
        self.exit_contract().terminal_instruction_address() == self.instruction_address() as u64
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
    register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    bulk_memory_plan: EffectGraphBulkMemoryPlan,
    runtime_safe_op_count: u16,
}

impl GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
    pub(super) const fn new(
        register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
        bulk_memory_plan: EffectGraphBulkMemoryPlan,
        runtime_safe_op_count: u16,
    ) -> Self {
        Self {
            register_tape,
            bulk_memory_plan,
            runtime_safe_op_count,
        }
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts {
    op_count: u16,
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
    register_or_control_noop_without_dynamic_control_exit: bool,
    entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    exit_contract: EffectGraphPreparedExitContract,
    descriptor_instruction_count: u16,
    prepared_execution_exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
    allows_trusted_static_exit: bool,
    static_min_cycle_budget_floor: u32,
    direct_memory_first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts {
    fn default() -> Self {
        Self::dummy()
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts {
    const fn dummy() -> Self {
        Self {
            op_count: 0,
            backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
            memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
            block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::None,
            direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None,
            foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::None,
            register_or_control_noop_without_dynamic_control_exit: false,
            entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
            exit_contract: EffectGraphPreparedExitContract::none(),
            descriptor_instruction_count: 0,
            prepared_execution_exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough,
            allows_trusted_static_exit: false,
            static_min_cycle_budget_floor: 0,
            direct_memory_first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::NONE,
        }
    }

    fn new(
        execution_mode: ArmExecutionMode,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        op_count: u16,
        direct_memory_payload: Option<GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload>,
    ) -> Self {
        if op_count == 0 {
            return Self::dummy();
        }
        let block_memory_backend_route = GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::for_entry(execution_mode, memory_entry_kind, memory_effect_layout);
        let foreground_entry_route = GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::for_entry(backend_kind, memory_entry_kind);
        let register_or_control_noop_without_dynamic_control_exit = foreground_entry_route.register_or_control_noop_without_dynamic_control_exit(exit_contract);
        let entry_class = foreground_entry_route.entry_class();
        let (direct_memory_payload_route, direct_memory_first_op_cycle_floor) = if memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        {
            let direct_memory_payload = direct_memory_payload.unwrap_or_default();
            (
                GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::for_entry(memory_entry_kind, memory_effect_layout, direct_memory_payload),
                GbaMachineArm7tdmiExecutableEffectBlockTable::prepared_static_entry_direct_memory_first_op_cycle_floor(
                    memory_entry_kind,
                    memory_effect_layout,
                    direct_memory_payload,
                ),
            )
        } else {
            (
                GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None,
                GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default(),
            )
        };
        let descriptor_instruction_count = GbaMachineArm7tdmiExecutableEffectBlockTable::prepared_static_entry_descriptor_instruction_count_for_exit_contract(
            backend_kind,
            exit_contract,
            op_count,
        );
        Self {
            op_count,
            backend_kind,
            memory_entry_kind,
            memory_effect_layout,
            block_memory_backend_route,
            direct_memory_payload_route,
            foreground_entry_route,
            register_or_control_noop_without_dynamic_control_exit,
            entry_class,
            exit_contract,
            descriptor_instruction_count,
            prepared_execution_exit_kind: GbaMachineArm7tdmiExecutableEffectBlockTable::prepared_static_entry_prepared_execution_exit_kind(
                op_count,
                descriptor_instruction_count,
            ),
            allows_trusted_static_exit: GbaMachineArm7tdmiExecutableEffectBlockTable::prepared_static_entry_allows_trusted_static_exit(
                memory_effect_layout,
                exit_contract,
            ),
            static_min_cycle_budget_floor: GbaMachineArm7tdmiExecutableEffectBlockTable::prepared_static_entry_static_min_cycle_budget_floor(
                memory_entry_kind,
                memory_effect_layout,
                exit_contract,
                op_count,
            ),
            direct_memory_first_op_cycle_floor,
        }
    }

    const fn is_dummy(self) -> bool {
        self.op_count == 0 || self.descriptor_instruction_count == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiExecutionBlock {
    register_tape_op_count: u16,
    prepared_register_op_count: u16,
    prepared_memory_effect_layout: EffectGraphMemoryEffectLayout,
    prepared_exit_contract: EffectGraphPreparedExitContract,
    prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
    prepared_control_instruction_count: u16,
    prepared_register_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_memory_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
    cached_prepared_member_facts: GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts,
}

impl GbaMachineArm7tdmiExecutionBlock {
    const fn from_run(run: GbaMachineArm7tdmiExecutableEffectBlockRun) -> Self {
        match run.kind() {
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape => Self {
                register_tape_op_count: run.op_count(),
                prepared_register_op_count: 0,
                prepared_memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
                prepared_exit_contract: EffectGraphPreparedExitContract::none(),
                prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry { packed: 0 },
                prepared_control_instruction_count: 0,
                prepared_register_payload_handle: ArenaHandle::dummy(),
                prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
                prepared_memory_payload_handle: ArenaHandle::dummy(),
                prepared_bulk_memory_plan_handle: ArenaHandle::dummy(),
                cached_prepared_member_facts: GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts::dummy(),
            },
        }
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
        } else if self.prepared_register_op_count != 0 {
            self.prepared_register_op_count
        } else {
            self.prepared_control_instruction_count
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

    const fn cached_prepared_member_facts(self) -> GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts {
        self.cached_prepared_member_facts
    }

    const fn has_prepared_memory_entry(self) -> bool {
        self.prepared_memory_entry.op_count() != 0
    }

    const fn has_prepared_register_entry(self) -> bool {
        self.prepared_register_op_count != 0
    }

    const fn has_prepared_control_entry(self) -> bool {
        self.prepared_control_instruction_count != 0
    }

    fn record_run(
        &mut self,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        match run.kind() {
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape => {
                self.register_tape_op_count = self.register_tape_op_count.max(run.op_count());
            }
        }
    }

    fn record_prepared_memory_entry(
        &mut self,
        execution_mode: ArmExecutionMode,
        prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        direct_memory_payload: Option<GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload>,
    ) {
        self.prepared_memory_entry = prepared_memory_entry;
        self.prepared_memory_effect_layout = memory_effect_layout;
        self.prepared_exit_contract = exit_contract;
        self.cached_prepared_member_facts = GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts::new(
            execution_mode,
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory,
            prepared_memory_entry.kind(),
            memory_effect_layout,
            exit_contract,
            prepared_memory_entry.op_count(),
            direct_memory_payload,
        );
    }

    fn record_prepared_register_payload_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        payload_handle: ArenaHandle,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        self.prepared_register_payload_handle = payload_handle;
        self.prepared_register_op_count = op_count;
        self.prepared_exit_contract = exit_contract;
        if !self.has_prepared_memory_entry() {
            self.cached_prepared_member_facts = GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts::new(
                execution_mode,
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
                EffectGraphMemoryEffectLayout::none(),
                exit_contract,
                op_count,
                None,
            );
        }
    }

    fn record_prepared_control_entry(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        self.prepared_control_instruction_count = instruction_count;
        if !self.has_prepared_memory_entry() && !self.has_prepared_register_entry() {
            self.prepared_exit_contract = exit_contract;
            self.cached_prepared_member_facts = GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts::new(
                execution_mode,
                GbaMachineArm7tdmiPreparedExecutionBackendKind::Control,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
                EffectGraphMemoryEffectLayout::none(),
                exit_contract,
                instruction_count,
                None,
            );
        }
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
    prepared_register_execution_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_direct_memory_execution_payload_handle: ArenaHandle,
    prepared_block_memory_execution_payload_handle: ArenaHandle,
    prepared_control_execution_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
    register_or_control_noop_without_dynamic_control_exit: bool,
    entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    exit_contract: EffectGraphPreparedExitContract,
    block_op_offset: u16,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    op_count: u16,
    descriptor_instruction_count: u16,
    prepared_execution_exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
    allows_trusted_static_exit: bool,
    static_min_cycle_budget_floor: u32,
    direct_memory_first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor,
    static_exit_program_counter: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute {
    #[default]
    None,
    ThumbSingleRegisterCopy,
    ArmBlockTransfer,
    ThumbStoreMultiple,
    ThumbLoadMultiple,
    ProbeOrder,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute {
    #[default]
    None,
    RegisterOrSpan,
    DirectMemoryEntry,
    BlockMemoryEntry,
    ControlEntry,
    Span,
}

impl GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute {
    const fn for_entry(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    ) -> Self {
        match memory_entry_kind {
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory => Self::DirectMemoryEntry,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory => Self::BlockMemoryEntry,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory => Self::Span,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::None => match backend_kind {
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => Self::RegisterOrSpan,
                GbaMachineArm7tdmiPreparedExecutionBackendKind::Control => Self::ControlEntry,
                GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => Self::None,
            },
        }
    }

    const fn register_or_control_noop_without_dynamic_control_exit(
        self,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> bool {
        match self {
            Self::RegisterOrSpan => true,
            Self::ControlEntry => !exit_contract.has_dynamic_exit(),
            _ => false,
        }
    }

    const fn entry_class(self) -> GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
        match self {
            Self::RegisterOrSpan => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
            Self::DirectMemoryEntry => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::DirectMemory,
            Self::BlockMemoryEntry => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BlockMemory,
            Self::Span => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit,
            Self::ControlEntry | Self::None => GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
        }
    }
}

impl GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute {
    pub(super) fn for_entry(
        execution_mode: ArmExecutionMode,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Self {
        if memory_entry_kind != GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory {
            return Self::None;
        }
        if !memory_effect_layout.is_known() {
            return Self::ProbeOrder;
        }
        if !memory_effect_layout.is_block_effect() && memory_effect_layout.is_read_effect() && memory_effect_layout.is_write_effect() {
            return Self::ThumbSingleRegisterCopy;
        }
        if !memory_effect_layout.is_block_effect() {
            return Self::ProbeOrder;
        }

        match execution_mode {
            ArmExecutionMode::Arm => Self::ArmBlockTransfer,
            ArmExecutionMode::Thumb if memory_effect_layout.is_write_effect() && !memory_effect_layout.is_read_effect() => Self::ThumbStoreMultiple,
            ArmExecutionMode::Thumb if memory_effect_layout.is_read_effect() && !memory_effect_layout.is_write_effect() => Self::ThumbLoadMultiple,
            ArmExecutionMode::Thumb => Self::ProbeOrder,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute {
    #[default]
    None,
    LayoutSingleMemoryOp,
    OpcodeDirect,
}

impl GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute {
    pub(super) const fn allows_layout_entry_probe(self) -> bool {
        !matches!(self, Self::OpcodeDirect)
    }

    fn for_entry(
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> Self {
        if memory_entry_kind != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory || direct_memory_payload.op_count() == 0 {
            return Self::None;
        }
        if direct_memory_payload.requires_opcode_direct_execution() || !memory_effect_layout.is_known() || direct_memory_payload.memory_op_count() != 1 {
            return Self::OpcodeDirect;
        }
        Self::LayoutSingleMemoryOp
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind {
    #[default]
    None,
    RegisterPrefix,
    Load,
    Store,
    OpcodeDirectMemoryAccess,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor {
    kind: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind,
    base_register_index: u8,
    start_offset: u32,
    access_byte_width: u8,
}

impl Default for GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor {
    fn default() -> Self {
        Self::NONE
    }
}

impl GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor {
    const NONE: Self = Self {
        kind: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::None,
        base_register_index: 0,
        start_offset: 0,
        access_byte_width: 0,
    };

    const fn register_prefix() -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::RegisterPrefix,
            base_register_index: 0,
            start_offset: 0,
            access_byte_width: 0,
        }
    }

    const fn memory_access(
        kind: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind,
        base_register_index: u8,
        start_offset: u32,
        access_byte_width: u8,
    ) -> Self {
        Self {
            kind,
            base_register_index,
            start_offset,
            access_byte_width,
        }
    }

    const fn opcode_direct_memory_access() -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::OpcodeDirectMemoryAccess,
            base_register_index: 0,
            start_offset: 0,
            access_byte_width: 0,
        }
    }

    pub(super) const fn kind(self) -> GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind {
        self.kind
    }

    pub(super) const fn has_runtime_floor(self) -> bool {
        !matches!(self.kind, GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::None)
    }

    pub(super) const fn base_register_index(self) -> u8 {
        self.base_register_index
    }

    pub(super) const fn start_offset(self) -> u32 {
        self.start_offset
    }

    pub(super) const fn access_byte_width(self) -> u8 {
        self.access_byte_width
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
    member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
    fn default() -> Self {
        Self::DUMMY
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
    const DUMMY: Self = Self {
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY,
    };
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadSlot {
    slot_index: u16,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadSlot {
    const fn new(
        slot_index: u16,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    ) -> Self {
        Self { slot_index, span_head }
    }
}

struct GbaMachineArm7tdmiMaterializedStaticRunSpanHeadPages {
    span_head_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]>,
    span_head_index_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage>]>,
}

#[derive(Debug, Default)]
struct GbaMachineArm7tdmiLocalizedStaticRunSpanHeadPages {
    arm: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]>,
    thumb: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
    member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    successor_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
    fn default() -> Self {
        Self::DUMMY
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
    const DUMMY: Self = Self {
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY,
        successor_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY,
    };

    pub(super) const fn new(
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        successor_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> Self {
        Self { member, successor_member }
    }

    pub(super) const fn is_dummy(self) -> bool {
        self.member.is_dummy()
    }

    pub(super) const fn member(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.member
    }

    pub(super) const fn can_extend_span(self) -> bool {
        !self.member.is_dummy() && !self.successor_member.is_dummy()
    }

    pub(super) const fn successor_member(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.successor_member
    }
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
    fn default() -> Self {
        Self::DUMMY
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
    pub(super) const DUMMY: Self = Self {
        execution_block_handle: ArenaHandle::dummy(),
        prepared_register_payload_handle: ArenaHandle::dummy(),
        prepared_register_execution_payload_handle: ArenaHandle::dummy(),
        prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
        prepared_direct_memory_execution_payload_handle: ArenaHandle::dummy(),
        prepared_block_memory_execution_payload_handle: ArenaHandle::dummy(),
        prepared_control_execution_payload_handle: ArenaHandle::dummy(),
        prepared_bulk_memory_plan_handle: ArenaHandle::dummy(),
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
        memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
        block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::None,
        direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None,
        foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::None,
        register_or_control_noop_without_dynamic_control_exit: false,
        entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass::Unknown,
        exit_contract: EffectGraphPreparedExitContract::none(),
        block_op_offset: 0,
        instruction_address: 0,
        execution_mode: ArmExecutionMode::Arm,
        instruction_fetch_timing_plan: static_instruction_fetch_timing_plan(0, ArmExecutionMode::Arm),
        op_count: 0,
        descriptor_instruction_count: 0,
        prepared_execution_exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough,
        allows_trusted_static_exit: false,
        static_min_cycle_budget_floor: 0,
        direct_memory_first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::NONE,
        static_exit_program_counter: 0,
    };

    const fn new(
        execution_block_handle: ArenaHandle,
        prepared_register_payload_handle: ArenaHandle,
        prepared_register_execution_payload_handle: ArenaHandle,
        prepared_direct_memory_payload_handle: ArenaHandle,
        prepared_direct_memory_execution_payload_handle: ArenaHandle,
        prepared_block_memory_execution_payload_handle: ArenaHandle,
        prepared_control_execution_payload_handle: ArenaHandle,
        prepared_bulk_memory_plan_handle: ArenaHandle,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
        direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
        foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
        register_or_control_noop_without_dynamic_control_exit: bool,
        entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
        exit_contract: EffectGraphPreparedExitContract,
        block_op_offset: u16,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        op_count: u16,
        descriptor_instruction_count: u16,
        prepared_execution_exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
        allows_trusted_static_exit: bool,
        static_min_cycle_budget_floor: u32,
        direct_memory_first_op_cycle_floor: GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            execution_block_handle,
            prepared_register_payload_handle,
            prepared_register_execution_payload_handle,
            prepared_direct_memory_payload_handle,
            prepared_direct_memory_execution_payload_handle,
            prepared_block_memory_execution_payload_handle,
            prepared_control_execution_payload_handle,
            prepared_bulk_memory_plan_handle,
            backend_kind,
            memory_entry_kind,
            memory_effect_layout,
            block_memory_backend_route,
            direct_memory_payload_route,
            foreground_entry_route,
            register_or_control_noop_without_dynamic_control_exit,
            entry_class,
            exit_contract,
            block_op_offset,
            instruction_address,
            execution_mode,
            instruction_fetch_timing_plan,
            op_count,
            descriptor_instruction_count,
            prepared_execution_exit_kind,
            allows_trusted_static_exit,
            static_min_cycle_budget_floor,
            direct_memory_first_op_cycle_floor,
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
            ArenaHandle::dummy(),
            ArenaHandle::dummy(),
            ArenaHandle::dummy(),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::None,
            EffectGraphMemoryEffectLayout::none(),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::None,
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None,
            GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan,
            true,
            GbaMachineArm7tdmiPreparedEffectBlockEntryClass::RegisterPayload,
            EffectGraphPreparedExitContract::none(),
            handle_offset,
            0,
            ArmExecutionMode::Arm,
            static_instruction_fetch_timing_plan(0, ArmExecutionMode::Arm),
            1,
            1,
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough,
            true,
            1,
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::NONE,
            0,
        )
    }

    pub(super) const fn is_dummy(&self) -> bool {
        self.execution_block_handle.is_dummy() || self.op_count == 0 || self.descriptor_instruction_count == 0
    }

    pub(super) const fn execution_block_handle(&self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn prepared_register_payload_handle(&self) -> ArenaHandle {
        self.prepared_register_payload_handle
    }

    pub(super) const fn prepared_register_execution_payload_handle(&self) -> ArenaHandle {
        self.prepared_register_execution_payload_handle
    }

    pub(super) const fn prepared_direct_memory_payload_handle(&self) -> ArenaHandle {
        self.prepared_direct_memory_payload_handle
    }

    pub(super) const fn prepared_direct_memory_execution_payload_handle(&self) -> ArenaHandle {
        self.prepared_direct_memory_execution_payload_handle
    }

    pub(super) const fn prepared_block_memory_execution_payload_handle(&self) -> ArenaHandle {
        self.prepared_block_memory_execution_payload_handle
    }

    pub(super) const fn prepared_control_execution_payload_handle(&self) -> ArenaHandle {
        self.prepared_control_execution_payload_handle
    }

    const fn without_local_prepared_payload_handles(mut self) -> Self {
        self.prepared_register_execution_payload_handle = ArenaHandle::dummy();
        self.prepared_direct_memory_execution_payload_handle = ArenaHandle::dummy();
        self.prepared_block_memory_execution_payload_handle = ArenaHandle::dummy();
        self.prepared_control_execution_payload_handle = ArenaHandle::dummy();
        self.prepared_bulk_memory_plan_handle = ArenaHandle::dummy();
        self
    }

    const fn with_prepared_register_execution_payload_handle(
        mut self,
        payload_handle: ArenaHandle,
    ) -> Self {
        self.prepared_register_execution_payload_handle = payload_handle;
        self
    }

    const fn with_prepared_direct_memory_execution_payload_handle(
        mut self,
        payload_handle: ArenaHandle,
    ) -> Self {
        self.prepared_direct_memory_execution_payload_handle = payload_handle;
        self
    }

    const fn with_prepared_control_execution_payload_handle(
        mut self,
        payload_handle: ArenaHandle,
    ) -> Self {
        self.prepared_control_execution_payload_handle = payload_handle;
        self
    }

    const fn with_block_op_offset(
        mut self,
        block_op_offset: u16,
    ) -> Self {
        self.block_op_offset = block_op_offset;
        self
    }

    const fn with_prepared_block_memory_execution_payload_handle(
        mut self,
        payload_handle: ArenaHandle,
    ) -> Self {
        self.prepared_block_memory_execution_payload_handle = payload_handle;
        self
    }

    const fn with_prepared_bulk_memory_plan_handle(
        mut self,
        plan_handle: ArenaHandle,
    ) -> Self {
        self.prepared_bulk_memory_plan_handle = plan_handle;
        self
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(&self) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handle
    }

    pub(super) const fn backend_kind(&self) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
        self.backend_kind
    }

    pub(super) const fn memory_entry_kind(&self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.memory_entry_kind
    }

    pub(super) const fn memory_effect_layout(&self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub(super) const fn block_memory_backend_route(&self) -> GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute {
        self.block_memory_backend_route
    }

    pub(super) const fn direct_memory_payload_route(&self) -> GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute {
        self.direct_memory_payload_route
    }

    pub(super) const fn foreground_entry_route(&self) -> GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute {
        self.foreground_entry_route
    }

    pub(super) const fn register_or_control_noop_without_dynamic_control_exit(&self) -> bool {
        self.register_or_control_noop_without_dynamic_control_exit
    }

    pub(super) const fn entry_class(&self) -> GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
        self.entry_class
    }

    pub(super) const fn exit_contract(&self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub(super) const fn block_op_offset(&self) -> u16 {
        self.block_op_offset
    }

    pub(super) const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(&self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn instruction_fetch_timing_plan(&self) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        self.instruction_fetch_timing_plan
    }

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) const fn descriptor_instruction_count(&self) -> u16 {
        self.descriptor_instruction_count
    }

    #[cfg(any(test, debug_assertions))]
    pub(super) const fn prepared_execution_exit_kind(&self) -> GbaMachineArm7tdmiPreparedExecutionExitKind {
        self.prepared_execution_exit_kind
    }

    pub(super) const fn allows_trusted_static_exit(&self) -> bool {
        self.allows_trusted_static_exit
    }

    pub(super) const fn static_min_cycle_budget_floor(&self) -> u32 {
        self.static_min_cycle_budget_floor
    }

    pub(super) const fn direct_memory_first_op_cycle_floor(&self) -> GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor {
        self.direct_memory_first_op_cycle_floor
    }

    pub(super) const fn static_exit_program_counter(&self) -> u32 {
        self.static_exit_program_counter
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    count: u16,
    descriptor: GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor,
    inline_members: [GbaMachineArm7tdmiPreparedExecutionBlockSpanMember; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT],
}

pub(super) const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT: usize = 16;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_REGISTER_ONLY_BACKEND_BIT: u8 = 1 << 0;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_BACKEND_BIT: u8 = 1 << 1;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_CONTROL_BACKEND_BIT: u8 = 1 << 2;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_ENTRY_BIT: u8 = 1 << 0;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DENSE_MEMORY_ENTRY_BIT: u8 = 1 << 1;
const GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_DIRECT_MEMORY_ENTRY_BIT: u8 = 1 << 2;

const fn prepared_execution_block_span_backend_kind_bit(backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind) -> u8 {
    match backend_kind {
        GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_REGISTER_ONLY_BACKEND_BIT,
        GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_BLOCK_MEMORY_BACKEND_BIT,
        GbaMachineArm7tdmiPreparedExecutionBackendKind::Control => GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_CONTROL_BACKEND_BIT,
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
    Control,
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
        Self::DUMMY
    }
}

impl GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
    const DUMMY: Self = Self {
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
    };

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

    fn with_appended_member(
        self,
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> Option<Self> {
        if member.is_dummy() {
            return None;
        }

        if self.is_empty() {
            if member.block_op_offset() != 0 {
                return None;
            }
            let memory_entry_kind_mask = if member.memory_entry_kind().is_noop() {
                0
            } else {
                prepared_execution_block_span_memory_entry_kind_bit(member.memory_entry_kind())
            };
            let memory_effect_kind_mask = if member.memory_entry_kind().is_noop() {
                0
            } else {
                member.memory_effect_layout().memory_effect_mask()
            };
            let known_memory_layout_count = if !member.memory_entry_kind().is_noop() && member.memory_effect_layout().is_known() {
                1
            } else {
                0
            };
            let memory_transfer_byte_count = if !member.memory_entry_kind().is_noop() {
                member.memory_effect_layout().transfer_byte_count()
            } else {
                0
            };
            return Some(Self::new(
                member.execution_block_handle(),
                member.instruction_address(),
                member.execution_mode(),
                1,
                member.op_count(),
                member.descriptor_instruction_count(),
                prepared_execution_block_span_backend_kind_bit(member.backend_kind()),
                memory_entry_kind_mask,
                memory_effect_kind_mask,
                known_memory_layout_count,
                memory_transfer_byte_count,
                member.static_exit_program_counter(),
            ));
        }

        if member.block_op_offset() != self.op_count {
            return None;
        }

        let member_descriptor_instruction_end = member
            .block_op_offset()
            .checked_add(member.descriptor_instruction_count())?;
        let block_count = self.block_count.checked_add(1)?;
        let op_count = self.op_count.checked_add(member.op_count())?;
        let mut memory_entry_kind_mask = self.memory_entry_kind_mask;
        let mut memory_effect_kind_mask = self.memory_effect_kind_mask;
        let mut known_memory_layout_count = self.known_memory_layout_count;
        let mut memory_transfer_byte_count = self.memory_transfer_byte_count;
        if !member.memory_entry_kind().is_noop() {
            memory_entry_kind_mask |= prepared_execution_block_span_memory_entry_kind_bit(member.memory_entry_kind());
            memory_effect_kind_mask |= member.memory_effect_layout().memory_effect_mask();
            if member.memory_effect_layout().is_known() {
                known_memory_layout_count = known_memory_layout_count.saturating_add(1);
                memory_transfer_byte_count = memory_transfer_byte_count.saturating_add(member.memory_effect_layout().transfer_byte_count());
            }
        }

        Some(Self::new(
            self.first_handle,
            self.entry_instruction_address,
            self.execution_mode,
            block_count,
            op_count,
            self.descriptor_instruction_count
                .max(member_descriptor_instruction_end),
            self.backend_kind_mask | prepared_execution_block_span_backend_kind_bit(member.backend_kind()),
            memory_entry_kind_mask,
            memory_effect_kind_mask,
            known_memory_layout_count,
            memory_transfer_byte_count,
            member.static_exit_program_counter(),
        ))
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
            GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_CONTROL_BACKEND_BIT => GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Control,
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
            | GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Control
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
    const DUMMY: Self = Self {
        count: 0,
        descriptor: GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::DUMMY,
        inline_members: [GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT],
    };

    #[cfg(test)]
    pub(super) fn new(
        first_handle: ArenaHandle,
        count: u16,
    ) -> Self {
        if first_handle.is_dummy() || count == 0 {
            return Self::DUMMY;
        }

        let mut span = Self::DUMMY;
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
        if first_member.is_dummy() {
            return Self::DUMMY;
        }
        let Some(descriptor) = GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor::DUMMY.with_appended_member(first_member) else {
            return Self::DUMMY;
        };
        let mut inline_members = [GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT];
        inline_members[0] = first_member;
        Self {
            count: 1,
            descriptor,
            inline_members,
        }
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
        let Some(descriptor) = self.descriptor.with_appended_member(member) else {
            return false;
        };
        *inline_member = member;
        self.count = self.count.saturating_add(1);
        self.descriptor = descriptor;
        true
    }

    #[cfg(test)]
    pub(super) const fn first_handle(&self) -> ArenaHandle {
        self.descriptor.first_handle()
    }

    pub(super) const fn count(&self) -> u16 {
        self.count
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.descriptor.is_empty() || self.count == 0
    }

    pub(super) const fn descriptor(&self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
        self.descriptor
    }

    #[cfg(test)]
    pub(super) fn handle_at_offset(
        &self,
        handle_offset: u16,
    ) -> ArenaHandle {
        self.member_at_offset(handle_offset).execution_block_handle()
    }

    pub(super) fn member_at_offset(
        &self,
        handle_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        if self.is_empty() || handle_offset >= self.count {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY;
        }

        self.inline_members
            .get(handle_offset as usize)
            .copied()
            .unwrap_or(GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY)
    }
}

impl Default for GbaMachineArm7tdmiPreparedExecutionBlockSpan {
    fn default() -> Self {
        Self::DUMMY
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedPageVectorReserve {
    arm_page_count: usize,
    thumb_page_count: usize,
}

impl GbaMachineArm7tdmiPreparedPageVectorReserve {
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

    pub(super) const fn merged(
        self,
        other: Self,
    ) -> Self {
        Self {
            arm_page_count: if self.arm_page_count > other.arm_page_count {
                self.arm_page_count
            } else {
                other.arm_page_count
            },
            thumb_page_count: if self.thumb_page_count > other.thumb_page_count {
                self.thumb_page_count
            } else {
                other.thumb_page_count
            },
        }
    }

    pub(super) fn reserve_vecs<T>(
        self,
        arm_pages: &mut Vec<Option<T>>,
        thumb_pages: &mut Vec<Option<T>>,
    ) {
        reserve_prepared_page_vec_len(arm_pages, self.arm_page_count);
        reserve_prepared_page_vec_len(thumb_pages, self.thumb_page_count);
    }

    pub(super) fn reserve_vecs_exact<T>(
        self,
        arm_pages: &mut Vec<Option<T>>,
        thumb_pages: &mut Vec<Option<T>>,
    ) {
        reserve_prepared_page_vec_len_exact(arm_pages, self.arm_page_count);
        reserve_prepared_page_vec_len_exact(thumb_pages, self.thumb_page_count);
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

fn reserve_prepared_page_vec_len_exact<T>(
    pages: &mut Vec<Option<T>>,
    page_count: usize,
) {
    if pages.len() < page_count {
        pages.reserve_exact(page_count.saturating_sub(pages.len()));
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

fn static_prepared_control_import_key(payload_import: GbaMachineArm7tdmiPreparedControlPayloadImport) -> GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
    let entry_import = payload_import.entry_import();
    GbaMachineArm7tdmiStaticPreparedPayloadImportKey {
        instruction_address: entry_import.instruction_address(),
        execution_mode_rank: prepared_payload_import_execution_mode_rank(entry_import.execution_mode()),
        payload_kind_rank: 2,
    }
}

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
fn order_static_prepared_control_payload_imports(
    payload_imports: Vec<GbaMachineArm7tdmiPreparedControlPayloadImport>
) -> (
    Vec<GbaMachineArm7tdmiPreparedControlPayloadImport>,
    usize,
    GbaMachineArm7tdmiPreparedPageVectorReserve,
) {
    let mut page_buckets: Vec<GbaMachineArm7tdmiPreparedPayloadImportPageBuckets<GbaMachineArm7tdmiPreparedControlPayloadImport>> = Vec::new();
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
    sort_unpaged_control_payload_imports_by_instruction_address(&mut unpaged_arm_payload_imports);
    sort_unpaged_control_payload_imports_by_instruction_address(&mut unpaged_thumb_payload_imports);
    ordered_payload_imports.append(&mut unpaged_arm_payload_imports);
    ordered_payload_imports.append(&mut unpaged_thumb_payload_imports);

    (ordered_payload_imports, unpaged_start, page_reserve)
}

#[cfg(test)]
fn sort_unpaged_register_payload_imports_by_instruction_address(payload_imports: &mut [GbaMachineArm7tdmiPreparedRegisterPayloadImport]) {
    if register_payload_imports_are_ordered_by_instruction_address(payload_imports) {
        return;
    }
    payload_imports.sort_by_key(|payload_import| payload_import.entry_import().instruction_address());
}

#[cfg(test)]
fn register_payload_imports_are_ordered_by_instruction_address(payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport]) -> bool {
    payload_imports
        .windows(2)
        .all(|payload_import_pair| payload_import_pair[0].entry_import().instruction_address() <= payload_import_pair[1].entry_import().instruction_address())
}

#[cfg(test)]
fn sort_unpaged_block_memory_payload_imports_by_instruction_address(payload_imports: &mut [GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]) {
    if block_memory_payload_imports_are_ordered_by_instruction_address(payload_imports) {
        return;
    }
    payload_imports.sort_by_key(|payload_import| payload_import.entry_import().instruction_address());
}

#[cfg(test)]
fn block_memory_payload_imports_are_ordered_by_instruction_address(payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport]) -> bool {
    payload_imports
        .windows(2)
        .all(|payload_import_pair| payload_import_pair[0].entry_import().instruction_address() <= payload_import_pair[1].entry_import().instruction_address())
}

#[cfg(test)]
fn sort_unpaged_control_payload_imports_by_instruction_address(payload_imports: &mut [GbaMachineArm7tdmiPreparedControlPayloadImport]) {
    if control_payload_imports_are_ordered_by_instruction_address(payload_imports) {
        return;
    }
    payload_imports.sort_by_key(|payload_import| payload_import.entry_import().instruction_address());
}

#[cfg(test)]
fn control_payload_imports_are_ordered_by_instruction_address(payload_imports: &[GbaMachineArm7tdmiPreparedControlPayloadImport]) -> bool {
    payload_imports
        .windows(2)
        .all(|payload_import_pair| payload_import_pair[0].entry_import().instruction_address() <= payload_import_pair[1].entry_import().instruction_address())
}

#[cfg(test)]
fn collect_static_prepared_payload_import_page_groups(
    register_payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport],
    block_memory_payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport],
    control_payload_imports: &[GbaMachineArm7tdmiPreparedControlPayloadImport],
) -> Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup> {
    let mut register_page_groups = Vec::new();
    append_static_prepared_register_payload_import_page_groups(register_payload_imports, &mut register_page_groups);
    let mut block_memory_page_groups = Vec::new();
    append_static_prepared_block_memory_payload_import_page_groups(block_memory_payload_imports, &mut block_memory_page_groups);
    let mut control_page_groups = Vec::new();
    append_static_prepared_control_payload_import_page_groups(control_payload_imports, &mut control_page_groups);
    merge_ordered_static_prepared_payload_import_page_groups(
        merge_ordered_static_prepared_payload_import_page_groups(register_page_groups, block_memory_page_groups),
        control_page_groups,
    )
}

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
fn append_static_prepared_control_payload_import_page_groups(
    control_payload_imports: &[GbaMachineArm7tdmiPreparedControlPayloadImport],
    page_groups: &mut Vec<GbaMachineArm7tdmiPreparedPayloadImportPageGroup>,
) {
    let mut payload_index = 0usize;
    while payload_index < control_payload_imports.len() {
        let payload_import = control_payload_imports[payload_index];
        let entry_import = payload_import.entry_import();
        let Some((page_index, _)) = payload_import.page_slot() else {
            payload_index += 1;
            continue;
        };
        let mut page_group = GbaMachineArm7tdmiPreparedPayloadImportPageGroup::new(entry_import.execution_mode(), page_index);
        page_group.control_payload_start = payload_index;
        while payload_index < control_payload_imports.len() {
            let next_payload_import = control_payload_imports[payload_index];
            if next_payload_import.entry_import().execution_mode() != entry_import.execution_mode()
                || next_payload_import
                    .page_slot()
                    .map(|(next_page_index, _)| next_page_index)
                    != Some(page_index)
            {
                break;
            }
            page_group.control_payload_count = page_group.control_payload_count.saturating_add(1);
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
    arm_suppression_source_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage>>,
    thumb_suppression_source_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage>>,
    arm_success_min_cycle_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    thumb_success_min_cycle_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    arm_runtime_cycle_floor_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
    thumb_runtime_cycle_floor_pages: Vec<Option<GbaMachineArm7tdmiPreparedStaticSuccessMinCyclePage>>,
}

impl GbaMachineArm7tdmiPreparedStaticRuntimeFeedbackTable {
    fn clear(&mut self) {
        self.arm_reject_pages.clear();
        self.thumb_reject_pages.clear();
        self.arm_suppression_source_pages.clear();
        self.thumb_suppression_source_pages.clear();
        self.arm_success_min_cycle_pages.clear();
        self.thumb_success_min_cycle_pages.clear();
        self.arm_runtime_cycle_floor_pages.clear();
        self.thumb_runtime_cycle_floor_pages.clear();
    }

    fn runtime_suppression(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
        let reject_pages = self.reject_pages(execution_mode);
        if reject_pages.is_empty() {
            return GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::default();
        }
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::default();
        };
        let is_suppressed = reject_pages
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD)
            .unwrap_or(false);
        if !is_suppressed {
            return GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::default();
        }
        let source = self
            .suppression_source_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .and_then(|page| decode_prepared_static_runtime_suppression_source(page[slot_index]));
        GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::new(true, source)
    }

    fn runtime_is_suppressed(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        let reject_pages = self.reject_pages(execution_mode);
        if reject_pages.is_empty() {
            return false;
        }
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return false;
        };
        reject_pages
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD)
            .unwrap_or(false)
    }

    fn runtime_min_cycle_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return 0;
        };
        let success_min_cycle_count = self
            .success_min_cycle_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| u32::from(page[slot_index]))
            .unwrap_or(0);
        let runtime_cycle_floor = self
            .runtime_cycle_floor_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| u32::from(page[slot_index]))
            .unwrap_or(0);
        success_min_cycle_count.max(runtime_cycle_floor)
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

    fn record_runtime_reject(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        let is_suppressed = {
            let pages = self.reject_pages_mut(execution_mode);
            ensure_prepared_page(pages, page_index, new_prepared_static_runtime_reject_page);
            let page = pages[page_index]
                .as_mut()
                .expect("runtime reject page exists after ensure");
            page[slot_index] = page[slot_index].saturating_add(1);
            page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD
        };
        if is_suppressed {
            self.record_runtime_suppression_source(page_index, slot_index, execution_mode, suppression_source);
        }
    }

    fn record_runtime_reject_until_suppressed(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        {
            let pages = self.reject_pages_mut(execution_mode);
            ensure_prepared_page(pages, page_index, new_prepared_static_runtime_reject_page);
            let page = pages[page_index]
                .as_mut()
                .expect("runtime reject page exists after ensure");
            page[slot_index] = GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD;
        }
        self.record_runtime_suppression_source(page_index, slot_index, execution_mode, suppression_source);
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
            if page[slot_index] != 0 {
                page[slot_index] = 0;
            }
        }
        if let Some(page) = self
            .suppression_source_pages_mut(execution_mode)
            .get_mut(page_index)
            .and_then(Option::as_mut)
        {
            if page[slot_index] != 0 {
                page[slot_index] = 0;
            }
        }
        if cycle_count != 0 {
            let clamped_cycle_count = u16::try_from(cycle_count).unwrap_or(u16::MAX);
            let pages = self.success_min_cycle_pages_mut(execution_mode);
            if let Some(page) = pages.get_mut(page_index).and_then(Option::as_mut) {
                let slot = &mut page[slot_index];
                if *slot == 0 || clamped_cycle_count < *slot {
                    *slot = clamped_cycle_count;
                }
                return;
            }
            ensure_prepared_page(pages, page_index, new_prepared_static_success_min_cycle_page);
            let page = pages[page_index]
                .as_mut()
                .expect("success min-cycle page exists after ensure");
            page[slot_index] = clamped_cycle_count;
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

    fn record_runtime_suppression_source(
        &mut self,
        page_index: usize,
        slot_index: usize,
        execution_mode: ArmExecutionMode,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        let encoded_source = encode_prepared_static_runtime_suppression_source(suppression_source);
        let pages = self.suppression_source_pages_mut(execution_mode);
        ensure_prepared_page(pages, page_index, new_prepared_static_runtime_suppression_source_page);
        let page = pages[page_index]
            .as_mut()
            .expect("runtime suppression source page exists after ensure");
        page[slot_index] = encoded_source;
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

    fn suppression_source_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.arm_suppression_source_pages,
            ArmExecutionMode::Thumb => &self.thumb_suppression_source_pages,
        }
    }

    fn suppression_source_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiPreparedStaticRuntimeSuppressionSourcePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_suppression_source_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_suppression_source_pages,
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
    prepared_direct_memory_payload_keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    prepared_direct_memory_payload_handles: Vec<ArenaHandle>,
    prepared_direct_memory_payload_arena: Arena<GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload>,
    prepared_memory_payload_keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    prepared_memory_payload_handles: Vec<ArenaHandle>,
    prepared_memory_payload_arena: Arena<GbaMachineArm7tdmiPreparedMemoryEffectPayload>,
}

impl GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
    fn clear(&mut self) {
        self.prepared_register_payload_keys.clear();
        self.prepared_register_payload_handles.clear();
        self.prepared_register_payload_arena.reset();
        self.prepared_direct_memory_payload_keys.clear();
        self.prepared_direct_memory_payload_handles.clear();
        self.prepared_direct_memory_payload_arena.reset();
        self.prepared_memory_payload_keys.clear();
        self.prepared_memory_payload_handles.clear();
        self.prepared_memory_payload_arena.reset();
    }

    fn shrink_to_fit(&mut self) {
        self.prepared_register_payload_keys.shrink_to_fit();
        self.prepared_register_payload_handles.shrink_to_fit();
        self.prepared_register_payload_arena.shrink_to_fit();
        self.prepared_direct_memory_payload_keys.shrink_to_fit();
        self.prepared_direct_memory_payload_handles.shrink_to_fit();
        self.prepared_direct_memory_payload_arena.shrink_to_fit();
        self.prepared_memory_payload_keys.shrink_to_fit();
        self.prepared_memory_payload_handles.shrink_to_fit();
        self.prepared_memory_payload_arena.shrink_to_fit();
    }
}

#[derive(Debug, Default)]
pub struct GbaMachineArm7tdmiImportedStaticPreparedImage {
    identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    keys: Box<[GbaMachineArm7tdmiExecutableEffectBlockKey]>,
    execution_block_handles: Box<[ArenaHandle]>,
    execution_block_arena: Arena<GbaMachineArm7tdmiExecutionBlock>,
    arm_static_run_pages: Box<[Option<GbaMachineArm7tdmiExecutionBlockHandlePage>]>,
    thumb_static_run_pages: Box<[Option<GbaMachineArm7tdmiExecutionBlockHandlePage>]>,
    arm_static_run_span_head_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]>,
    thumb_static_run_span_head_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]>,
    arm_static_run_span_head_index_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage>]>,
    thumb_static_run_span_head_index_pages: Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage>]>,
    static_prepared: GbaMachineArm7tdmiStaticPreparedEffectBlockTable,
    has_static_prepared_entries: bool,
}

#[derive(Debug, Default)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockTable {
    keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    execution_block_handles: Vec<ArenaHandle>,
    execution_block_arena: Arena<GbaMachineArm7tdmiExecutionBlock>,
    arm_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    thumb_static_run_pages: Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>>,
    static_prepared: GbaMachineArm7tdmiStaticPreparedEffectBlockTable,
    has_local_static_prepared_entries: bool,
    shared_static_prepared_image: Option<Arc<GbaMachineArm7tdmiImportedStaticPreparedImage>>,
    prepared_register_execution_payload_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    prepared_direct_memory_execution_payload_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    prepared_control_execution_payload_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    prepared_block_memory_execution_payload_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    prepared_bulk_memory_plan_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    prepared_span_execution_payload_handles: GbaMachineArm7tdmiPreparedLocalArenaHandleSlots,
    localized_static_run_span_head_pages: Option<Box<GbaMachineArm7tdmiLocalizedStaticRunSpanHeadPages>>,
    prepared_static_runtime_feedback: GbaMachineArm7tdmiPreparedStaticRuntimeFeedbackTable,
}

impl GbaMachineArm7tdmiExecutableEffectBlockTable {
    pub(super) fn clear(&mut self) {
        self.shared_static_prepared_image = None;
        self.clear_local_static_prepared_image_storage();
        self.prepared_static_runtime_feedback.clear();
    }

    fn clear_local_static_prepared_image_storage(&mut self) {
        self.keys.clear();
        self.execution_block_handles.clear();
        self.execution_block_arena.reset();
        self.arm_static_run_pages.clear();
        self.thumb_static_run_pages.clear();
        self.static_prepared.clear();
        self.has_local_static_prepared_entries = false;
        self.prepared_register_execution_payload_handles.clear();
        self.prepared_direct_memory_execution_payload_handles.clear();
        self.prepared_control_execution_payload_handles.clear();
        self.prepared_block_memory_execution_payload_handles.clear();
        self.prepared_bulk_memory_plan_handles.clear();
        self.prepared_span_execution_payload_handles.clear();
        self.clear_localized_static_run_span_head_pages();
    }

    fn clear_localized_static_run_span_head_pages(&mut self) {
        self.localized_static_run_span_head_pages = None;
    }

    fn assert_no_shared_static_prepared_image_for_mutation(&self) {
        debug_assert!(
            self.shared_static_prepared_image.is_none(),
            "shared static prepared images are immutable; mutable static prepared work must use a fresh local table"
        );
    }

    fn execution_block_arena(&self) -> &Arena<GbaMachineArm7tdmiExecutionBlock> {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.execution_block_arena, |image| &image.execution_block_arena)
    }

    fn execution_block_arena_mut(&mut self) -> &mut Arena<GbaMachineArm7tdmiExecutionBlock> {
        self.assert_no_shared_static_prepared_image_for_mutation();
        &mut self.execution_block_arena
    }

    fn static_run_keys(&self) -> &[GbaMachineArm7tdmiExecutableEffectBlockKey] {
        if let Some(image) = self.shared_static_prepared_image.as_ref() {
            &image.keys
        } else {
            &self.keys
        }
    }

    fn static_run_handles(&self) -> &[ArenaHandle] {
        if let Some(image) = self.shared_static_prepared_image.as_ref() {
            &image.execution_block_handles
        } else {
            &self.execution_block_handles
        }
    }

    fn static_prepared(&self) -> &GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(&self.static_prepared, |image| &image.static_prepared)
    }

    fn static_prepared_mut(&mut self) -> &mut GbaMachineArm7tdmiStaticPreparedEffectBlockTable {
        self.assert_no_shared_static_prepared_image_for_mutation();
        &mut self.static_prepared
    }

    fn local_prepared_block_memory_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_block_memory_execution_payload_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    fn local_prepared_register_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_register_execution_payload_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    fn prepared_static_direct_memory_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_direct_memory_execution_payload_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    fn prepared_static_control_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_control_execution_payload_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    fn local_prepared_bulk_memory_plan_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    pub(super) fn prepared_static_span_execution_payload_handle_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.prepared_span_execution_payload_handles
            .payload_handle_for_owner_handle(execution_block_handle)
    }

    fn prepared_block_memory_execution_payload_handle_for_execution_block(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> ArenaHandle {
        self.local_prepared_block_memory_execution_payload_handle_for_execution_block_handle(execution_block_handle)
    }

    fn prepared_bulk_memory_plan_handle_for_execution_block(
        &self,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
    ) -> ArenaHandle {
        let local_plan_handle = self.local_prepared_bulk_memory_plan_handle_for_execution_block_handle(execution_block_handle);
        if !local_plan_handle.is_dummy() {
            return local_plan_handle;
        }
        if self.has_shared_static_prepared_image() {
            return ArenaHandle::dummy();
        }
        execution_block.prepared_bulk_memory_plan_handle()
    }

    fn prepared_block_memory_execution_payload_handle_for_member(
        &self,
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> ArenaHandle {
        let local_payload_handle = self.local_prepared_block_memory_execution_payload_handle_for_execution_block_handle(member.execution_block_handle());
        if !local_payload_handle.is_dummy() {
            return local_payload_handle;
        }
        if self.has_shared_static_prepared_image() {
            return ArenaHandle::dummy();
        }
        member.prepared_block_memory_execution_payload_handle()
    }

    fn prepared_bulk_memory_plan_handle_for_member(
        &self,
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> ArenaHandle {
        let local_plan_handle = self.local_prepared_bulk_memory_plan_handle_for_execution_block_handle(member.execution_block_handle());
        if !local_plan_handle.is_dummy() {
            return local_plan_handle;
        }
        if self.has_shared_static_prepared_image() {
            return ArenaHandle::dummy();
        }
        member.prepared_bulk_memory_plan_handle()
    }

    fn member_with_local_prepared_payload_handles(
        &self,
        member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        if member.is_dummy() {
            return member;
        }
        let member = if member.backend_kind() == GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly {
            member.with_prepared_register_execution_payload_handle(
                self.local_prepared_register_execution_payload_handle_for_execution_block_handle(member.execution_block_handle()),
            )
        } else {
            member
        };
        let member = if member.memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
            member.with_prepared_direct_memory_execution_payload_handle(
                self.prepared_static_direct_memory_execution_payload_handle_for_execution_block_handle(member.execution_block_handle()),
            )
        } else {
            member
        };
        let member = if member.foreground_entry_route() == GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::ControlEntry {
            member.with_prepared_control_execution_payload_handle(
                self.prepared_static_control_execution_payload_handle_for_execution_block_handle(member.execution_block_handle()),
            )
        } else {
            member
        };
        let member = if member.backend_kind() == GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory {
            member.with_prepared_block_memory_execution_payload_handle(self.prepared_block_memory_execution_payload_handle_for_member(member))
        } else {
            member
        };
        if member.memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory {
            member.with_prepared_bulk_memory_plan_handle(self.prepared_bulk_memory_plan_handle_for_member(member))
        } else {
            member
        }
    }

    fn span_head_with_local_prepared_payload_handles(
        &self,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        if span_head.is_dummy() {
            return span_head;
        }
        GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(
            self.member_with_local_prepared_payload_handles(span_head.member()),
            self.member_with_local_prepared_payload_handles(span_head.successor_member()),
        )
    }

    const fn span_head_without_local_prepared_payload_handles(
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        if span_head.is_dummy() {
            return span_head;
        }
        GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(
            span_head.member().without_local_prepared_payload_handles(),
            span_head
                .successor_member()
                .without_local_prepared_payload_handles(),
        )
    }

    fn localized_static_run_span_head_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> Option<&[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]> {
        let localized_static_run_span_head_pages = self.localized_static_run_span_head_pages.as_ref()?;
        let pages = match execution_mode {
            ArmExecutionMode::Arm => localized_static_run_span_head_pages.arm.as_ref(),
            ArmExecutionMode::Thumb => localized_static_run_span_head_pages.thumb.as_ref(),
        };
        (!pages.is_empty()).then_some(pages)
    }

    fn localize_static_run_span_head_pages(
        &self,
        pages: &[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>],
    ) -> Box<[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]> {
        pages
            .iter()
            .map(|page| {
                page.as_ref().map(|page| {
                    page.iter()
                        .copied()
                        .map(|slot| {
                            GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadSlot::new(
                                slot.slot_index,
                                self.span_head_with_local_prepared_payload_handles(slot.span_head),
                            )
                        })
                        .collect::<Vec<_>>()
                        .into_boxed_slice()
                })
            })
            .collect::<Vec<_>>()
            .into_boxed_slice()
    }

    pub(super) fn materialize_shared_static_run_span_head_pages_with_local_payload_handles(&mut self) {
        let Some(image) = self.shared_static_prepared_image.as_ref() else {
            self.clear_localized_static_run_span_head_pages();
            return;
        };
        let arm_static_run_span_head_pages = self.localize_static_run_span_head_pages(&image.arm_static_run_span_head_pages);
        let thumb_static_run_span_head_pages = self.localize_static_run_span_head_pages(&image.thumb_static_run_span_head_pages);
        self.localized_static_run_span_head_pages = Some(Box::new(GbaMachineArm7tdmiLocalizedStaticRunSpanHeadPages {
            arm: arm_static_run_span_head_pages,
            thumb: thumb_static_run_span_head_pages,
        }));
    }

    #[cfg(test)]
    pub(super) fn imported_static_prepared_image(
        &self,
        identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    ) -> Arc<GbaMachineArm7tdmiImportedStaticPreparedImage> {
        if let Some(image) = self.shared_static_prepared_image.as_ref() {
            if image.identity == identity {
                return Arc::clone(image);
            }
        }

        let arm_static_run_span_heads = self.materialized_static_run_span_head_pages(ArmExecutionMode::Arm);
        let thumb_static_run_span_heads = self.materialized_static_run_span_head_pages(ArmExecutionMode::Thumb);

        Arc::new(GbaMachineArm7tdmiImportedStaticPreparedImage {
            identity,
            keys: self.keys.clone().into_boxed_slice(),
            execution_block_handles: self.execution_block_handles.clone().into_boxed_slice(),
            execution_block_arena: self.execution_block_arena.clone(),
            arm_static_run_pages: self.arm_static_run_pages.clone().into_boxed_slice(),
            thumb_static_run_pages: self.thumb_static_run_pages.clone().into_boxed_slice(),
            arm_static_run_span_head_pages: arm_static_run_span_heads.span_head_pages,
            thumb_static_run_span_head_pages: thumb_static_run_span_heads.span_head_pages,
            arm_static_run_span_head_index_pages: arm_static_run_span_heads.span_head_index_pages,
            thumb_static_run_span_head_index_pages: thumb_static_run_span_heads.span_head_index_pages,
            static_prepared: self.static_prepared.clone(),
            has_static_prepared_entries: self.has_local_static_prepared_entries,
        })
    }

    pub(super) fn into_exact_reserved_imported_static_prepared_image(
        mut self,
        identity: Option<GbaMachineArm7tdmiStaticPreparedImageIdentity>,
    ) -> Arc<GbaMachineArm7tdmiImportedStaticPreparedImage> {
        let arm_static_run_span_heads = self.materialized_static_run_span_head_pages(ArmExecutionMode::Arm);
        let thumb_static_run_span_heads = self.materialized_static_run_span_head_pages(ArmExecutionMode::Thumb);
        self.keys.shrink_to_fit();
        self.execution_block_handles.shrink_to_fit();
        self.execution_block_arena.shrink_to_fit();
        self.static_prepared.shrink_to_fit();

        Arc::new(GbaMachineArm7tdmiImportedStaticPreparedImage {
            identity,
            keys: self.keys.into_boxed_slice(),
            execution_block_handles: self.execution_block_handles.into_boxed_slice(),
            execution_block_arena: self.execution_block_arena,
            arm_static_run_pages: self.arm_static_run_pages.into_boxed_slice(),
            thumb_static_run_pages: self.thumb_static_run_pages.into_boxed_slice(),
            arm_static_run_span_head_pages: arm_static_run_span_heads.span_head_pages,
            thumb_static_run_span_head_pages: thumb_static_run_span_heads.span_head_pages,
            arm_static_run_span_head_index_pages: arm_static_run_span_heads.span_head_index_pages,
            thumb_static_run_span_head_index_pages: thumb_static_run_span_heads.span_head_index_pages,
            static_prepared: self.static_prepared,
            has_static_prepared_entries: self.has_local_static_prepared_entries,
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
        true
    }

    pub(super) const fn has_shared_static_prepared_image(&self) -> bool {
        self.shared_static_prepared_image.is_some()
    }

    pub(super) fn has_static_prepared_entries(&self) -> bool {
        self.shared_static_prepared_image
            .as_ref()
            .map_or(self.has_local_static_prepared_entries, |image| image.has_static_prepared_entries)
    }

    pub(super) fn has_static_execution_blocks(&self) -> bool {
        !self.static_run_handles().is_empty()
            || self
                .static_run_pages(ArmExecutionMode::Arm)
                .iter()
                .any(Option::is_some)
            || self
                .static_run_pages(ArmExecutionMode::Thumb)
                .iter()
                .any(Option::is_some)
    }

    fn record_static_prepared_entry_available(&mut self) {
        self.has_local_static_prepared_entries = true;
    }

    pub(super) fn reserve_static_run_capacity(
        &mut self,
        additional_run_count: usize,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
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

    fn reserve_exact_static_run_capacity(
        &mut self,
        additional_unpaged_run_count: usize,
        additional_execution_block_count: usize,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        self.keys.reserve_exact(additional_unpaged_run_count);
        self.execution_block_handles
            .reserve_exact(additional_unpaged_run_count);
        self.execution_block_arena.ensure_min_capacity_exact(
            self.execution_block_handles
                .len()
                .saturating_add(1)
                .max(self.execution_block_arena.len())
                .saturating_add(additional_execution_block_count),
        );
    }

    #[cfg(test)]
    pub(super) fn reserve_static_prepared_payload_capacity(
        &mut self,
        additional_register_payload_count: usize,
        additional_direct_memory_payload_count: usize,
        additional_memory_payload_count: usize,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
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

    fn reserve_exact_static_prepared_payload_capacity(
        &mut self,
        additional_register_payload_count: usize,
        additional_unpaged_register_payload_count: usize,
        additional_direct_memory_payload_count: usize,
        additional_unpaged_direct_memory_payload_count: usize,
        additional_memory_payload_count: usize,
        additional_unpaged_memory_payload_count: usize,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        let static_prepared = self.static_prepared_mut();
        static_prepared
            .prepared_register_payload_keys
            .reserve_exact(additional_unpaged_register_payload_count);
        static_prepared
            .prepared_register_payload_handles
            .reserve_exact(additional_unpaged_register_payload_count);
        static_prepared
            .prepared_register_payload_arena
            .ensure_min_capacity_exact(
                static_prepared
                    .prepared_register_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_register_payload_arena.len())
                    .saturating_add(additional_register_payload_count),
            );
        static_prepared
            .prepared_direct_memory_payload_keys
            .reserve_exact(additional_unpaged_direct_memory_payload_count);
        static_prepared
            .prepared_direct_memory_payload_handles
            .reserve_exact(additional_unpaged_direct_memory_payload_count);
        static_prepared
            .prepared_direct_memory_payload_arena
            .ensure_min_capacity_exact(
                static_prepared
                    .prepared_direct_memory_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_direct_memory_payload_arena.len())
                    .saturating_add(additional_direct_memory_payload_count),
            );
        static_prepared
            .prepared_memory_payload_keys
            .reserve_exact(additional_unpaged_memory_payload_count);
        static_prepared
            .prepared_memory_payload_handles
            .reserve_exact(additional_unpaged_memory_payload_count);
        static_prepared
            .prepared_memory_payload_arena
            .ensure_min_capacity_exact(
                static_prepared
                    .prepared_memory_payload_handles
                    .len()
                    .saturating_add(1)
                    .max(static_prepared.prepared_memory_payload_arena.len())
                    .saturating_add(additional_memory_payload_count),
            );
    }

    #[cfg(test)]
    pub(super) fn reserve_static_prepared_payload_import_capacity(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.reserve_static_prepared_payload_import_summary_capacity(payload_imports.summary());
        self.ensure_static_prepared_payload_import_pages(payload_imports);
    }

    #[cfg(test)]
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
            summary
                .block_memory_page_reserve
                .merged(summary.control_page_reserve),
        );
    }

    pub(super) fn reserve_exact_static_prepared_payload_import_summary_capacity(
        &mut self,
        summary: GbaMachineArm7tdmiPreparedPayloadImportSummary,
    ) {
        self.reserve_exact_static_prepared_payload_import_storage_capacity(
            summary.run_count,
            summary.unpaged_run_count,
            summary.register_payload_count,
            summary.unpaged_register_payload_count,
            summary.block_memory_payload_count,
            summary.unpaged_block_memory_payload_count,
            summary.block_memory_payload_count,
            summary.unpaged_block_memory_payload_count,
            summary.register_page_reserve,
            summary
                .block_memory_page_reserve
                .merged(summary.control_page_reserve),
        );
    }

    #[cfg(test)]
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

    fn reserve_exact_static_prepared_payload_import_storage_capacity(
        &mut self,
        run_count: usize,
        unpaged_run_count: usize,
        register_payload_count: usize,
        unpaged_register_payload_count: usize,
        direct_memory_payload_count: usize,
        unpaged_direct_memory_payload_count: usize,
        memory_payload_count: usize,
        unpaged_memory_payload_count: usize,
        register_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
        block_memory_page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        self.reserve_exact_static_run_capacity(unpaged_run_count, run_count);
        self.reserve_exact_static_prepared_payload_capacity(
            register_payload_count,
            unpaged_register_payload_count,
            direct_memory_payload_count,
            unpaged_direct_memory_payload_count,
            memory_payload_count,
            unpaged_memory_payload_count,
        );
        self.reserve_exact_static_prepared_register_page_vector_capacity(register_page_reserve);
        self.reserve_exact_static_prepared_block_memory_page_vector_capacity(block_memory_page_reserve);
    }

    #[cfg(test)]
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
        let has_control_payloads = page_group.has_control_payloads();
        if has_register_payloads || has_block_memory_payloads || has_control_payloads {
            ensure_prepared_page(
                self.static_run_pages_mut(page_group.execution_mode),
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
            let execution_block_handle = self.stage_static_prepared_payload_import_execution_block_handle(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                payload_import.page_slot(),
            );
            register_payload_imports.push(GbaMachineArm7tdmiStagedPreparedRegisterPayloadImport {
                payload_import,
                import_key: static_prepared_register_import_key(payload_import),
                execution_block_handle,
                payload_handle: self.stage_static_prepared_register_payload_import_payload_handle(execution_block_handle, payload_import.payload()),
            });
        }

        let mut block_memory_payload_imports = Vec::with_capacity(payload_imports.block_memory_payload_imports.len());
        for payload_import in payload_imports.block_memory_payload_imports.iter().copied() {
            let entry_import = payload_import.entry_import();
            let bulk_memory_plan_handle = resolve_bulk_memory_plan_handle(entry_import.instruction_address(), entry_import.execution_mode());
            let execution_block_handle = self.stage_static_prepared_payload_import_execution_block_handle(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                payload_import.page_slot(),
            );
            let (memory_payload_handle, selected_memory_entry, selected_memory_effect_layout, selected_exit_contract) = self
                .stage_static_prepared_memory_payload_import_payload_handle(
                    execution_block_handle,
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
                execution_block_handle,
                selected_memory_entry,
                selected_memory_effect_layout,
                selected_exit_contract,
                direct_memory_payload_handle: self.stage_static_prepared_direct_memory_payload_import_payload_handle(
                    execution_block_handle,
                    selected_memory_entry,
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

    #[cfg(test)]
    pub(super) fn import_static_prepared_payloads_after_capacity_reserve(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.import_static_prepared_payload_imports(payload_imports);
    }

    pub(super) fn import_static_prepared_payload_batch_group_after_capacity_reserve(
        &mut self,
        payload_import_batch_group: GbaMachineArm7tdmiPreparedPayloadImportBatchGroup,
    ) {
        let payload_import_batch_group_summary = payload_import_batch_group.summary();
        if self.has_shared_static_prepared_image() || payload_import_batch_group_summary.is_empty() {
            return;
        }

        let payload_import_batches = payload_import_batch_group.into_payload_import_batches();
        if payload_import_batch_group_summary.has_page_payload_imports() {
            for payload_imports in payload_import_batches
                .iter()
                .filter(|payload_imports| payload_imports.has_page_groups())
            {
                self.import_static_prepared_payload_page_groups(payload_imports);
            }
        }

        if !payload_import_batch_group_summary.has_unpaged_payload_imports() {
            return;
        }

        for payload_imports in payload_import_batches {
            if payload_imports.has_unpaged_payload_imports() {
                self.import_unpaged_static_prepared_payload_imports(&payload_imports);
            }
        }
    }

    #[cfg(test)]
    fn import_static_prepared_payload_imports(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.import_static_prepared_payload_page_groups(payload_imports);
        self.import_unpaged_static_prepared_payload_imports(payload_imports);
    }

    fn import_static_prepared_payload_page_groups(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        for page_group in payload_imports.page_groups.iter().copied() {
            self.import_static_prepared_payload_page_group(payload_imports, page_group);
        }
    }

    fn import_static_prepared_payload_page_group(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
        page_group: GbaMachineArm7tdmiPreparedPayloadImportPageGroup,
    ) {
        self.ensure_static_prepared_payload_import_page_group(page_group);
        self.import_static_prepared_payload_import_slices(
            payload_imports.register_payload_imports_for_page_group(page_group),
            payload_imports.block_memory_payload_imports_for_page_group(page_group),
            payload_imports.control_payload_imports_for_page_group(page_group),
        );
    }

    fn import_unpaged_static_prepared_payload_imports(
        &mut self,
        payload_imports: &GbaMachineArm7tdmiPreparedPayloadImports,
    ) {
        self.import_static_prepared_payload_import_slices(
            payload_imports.unpaged_register_payload_imports(),
            payload_imports.unpaged_block_memory_payload_imports(),
            payload_imports.unpaged_control_payload_imports(),
        );
    }

    fn import_static_prepared_payload_import_slices(
        &mut self,
        register_payload_imports: &[GbaMachineArm7tdmiPreparedRegisterPayloadImport],
        block_memory_payload_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport],
        control_payload_imports: &[GbaMachineArm7tdmiPreparedControlPayloadImport],
    ) {
        if block_memory_payload_imports.is_empty() && control_payload_imports.is_empty() {
            for payload_import in register_payload_imports.iter().copied() {
                self.import_static_prepared_register_payload_import(payload_import);
            }
            return;
        }
        if register_payload_imports.is_empty() && control_payload_imports.is_empty() {
            for payload_import in block_memory_payload_imports.iter().copied() {
                self.import_static_prepared_block_memory_payload_import(payload_import);
            }
            return;
        }
        if register_payload_imports.is_empty() && block_memory_payload_imports.is_empty() {
            for payload_import in control_payload_imports.iter().copied() {
                self.import_static_prepared_control_payload_import(payload_import);
            }
            return;
        }

        let mut register_payload_index = 0usize;
        let mut block_memory_payload_index = 0usize;
        let mut control_payload_index = 0usize;
        while register_payload_index < register_payload_imports.len()
            || block_memory_payload_index < block_memory_payload_imports.len()
            || control_payload_index < control_payload_imports.len()
        {
            let register_key = register_payload_imports
                .get(register_payload_index)
                .copied()
                .map(static_prepared_register_import_key);
            let block_memory_key = block_memory_payload_imports
                .get(block_memory_payload_index)
                .copied()
                .map(static_prepared_block_memory_import_key);
            let control_key = control_payload_imports
                .get(control_payload_index)
                .copied()
                .map(static_prepared_control_import_key);
            let next_key = register_key
                .into_iter()
                .chain(block_memory_key)
                .chain(control_key)
                .min();
            if next_key == block_memory_key {
                self.import_static_prepared_block_memory_payload_import(block_memory_payload_imports[block_memory_payload_index]);
                block_memory_payload_index += 1;
            } else if next_key == register_key {
                self.import_static_prepared_register_payload_import(register_payload_imports[register_payload_index]);
                register_payload_index += 1;
            } else if control_key.is_some() {
                self.import_static_prepared_control_payload_import(control_payload_imports[control_payload_index]);
                control_payload_index += 1;
            } else {
                break;
            }
        }
    }

    fn import_static_prepared_register_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedRegisterPayloadImport,
    ) {
        let entry_import = payload_import.entry_import();
        let Some(run) = GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(entry_import.op_count()) else {
            return;
        };
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            self.record_unpaged_static_prepared_register_payload_entry(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                run,
                payload_import.payload(),
            );
            return;
        };

        let execution_block_handle =
            self.static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(entry_import.execution_mode(), page_index, slot_index);
        let payload_handle = self.stage_static_prepared_register_payload_import_payload_handle(execution_block_handle, payload_import.payload());
        self.attach_static_prepared_register_payload_entry(
            entry_import.execution_mode(),
            run,
            execution_block_handle,
            payload_handle,
            entry_import.exit_contract(),
        );
    }

    fn import_static_prepared_block_memory_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport,
    ) {
        let entry_import = payload_import.entry_import();
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            self.record_unpaged_static_prepared_block_memory_payload_entry(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                entry_import.memory_effect_layout(),
                entry_import.exit_contract(),
                payload_import.direct_memory_payload(),
            );
            return;
        };

        let execution_block_handle =
            self.static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(entry_import.execution_mode(), page_index, slot_index);
        let (memory_payload_handle, selected_memory_entry, selected_memory_effect_layout, selected_exit_contract) = self
            .stage_static_prepared_memory_payload_import_payload_handle_with_ensured_page_slot(
                execution_block_handle,
                entry_import.execution_mode(),
                entry_import.kind(),
                entry_import.op_count(),
                entry_import.memory_effect_layout(),
                entry_import.exit_contract(),
                page_index,
                slot_index,
            );
        let direct_memory_payload_handle = self.stage_static_prepared_direct_memory_payload_import_payload_handle_with_ensured_page_slot(
            execution_block_handle,
            selected_memory_entry,
            payload_import.direct_memory_payload(),
        );
        let selected_bulk_memory_plan_handle =
            selected_memory_entry_accepts_bulk_memory_plan_handle(selected_memory_entry, payload_import.bulk_memory_plan_handle())
                .then_some(payload_import.bulk_memory_plan_handle())
                .unwrap_or_else(ArenaHandle::dummy);
        self.attach_static_prepared_block_memory_payload_entry(
            entry_import.execution_mode(),
            execution_block_handle,
            selected_memory_entry,
            selected_memory_effect_layout,
            selected_exit_contract,
            direct_memory_payload_handle,
            memory_payload_handle,
            selected_bulk_memory_plan_handle,
        );
    }

    fn import_static_prepared_control_payload_import(
        &mut self,
        payload_import: GbaMachineArm7tdmiPreparedControlPayloadImport,
    ) {
        let entry_import = payload_import.entry_import();
        let Some((page_index, slot_index)) = payload_import.page_slot() else {
            self.record_unpaged_static_prepared_control_payload_entry(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.instruction_count(),
                entry_import.exit_contract(),
            );
            return;
        };

        let execution_block_handle =
            self.static_run_page_execution_block_handle_for_ensured_page_slot_for_recording(entry_import.execution_mode(), page_index, slot_index);
        self.attach_static_prepared_control_payload_entry(
            entry_import.execution_mode(),
            execution_block_handle,
            entry_import.instruction_count(),
            entry_import.exit_contract(),
        );
    }

    #[cfg(test)]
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
        execution_block_handle: ArenaHandle,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0 {
            return ArenaHandle::dummy();
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }
        self.record_static_prepared_register_effect_payload_for_execution_block_handle(execution_block_handle, payload)
    }

    #[cfg(test)]
    fn stage_static_prepared_direct_memory_payload_import_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if !selected_memory_entry_accepts_direct_memory_payload(selected_memory_entry, direct_memory_payload) {
            return ArenaHandle::dummy();
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }
        self.record_static_prepared_direct_memory_effect_payload_for_execution_block_handle(execution_block_handle, direct_memory_payload)
    }

    fn stage_static_prepared_direct_memory_payload_import_payload_handle_with_ensured_page_slot(
        &mut self,
        execution_block_handle: ArenaHandle,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if !selected_memory_entry_accepts_direct_memory_payload(selected_memory_entry, direct_memory_payload) {
            return ArenaHandle::dummy();
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }
        self.record_static_prepared_direct_memory_effect_payload_for_execution_block_handle(execution_block_handle, direct_memory_payload)
    }

    #[cfg(test)]
    fn stage_static_prepared_memory_payload_import_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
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
            execution_block_handle,
            instruction_address,
            execution_mode,
            page_index,
            slot_index,
            incoming_entry,
            memory_effect_layout,
        );
        if selected_entry != incoming_entry {
            let selected_payload =
                self.prepared_memory_effect_payload_for_execution_block_handle_or_key(execution_block_handle, instruction_address, execution_mode);
            return (
                ArenaHandle::dummy(),
                selected_entry,
                selected_payload.memory_effect_layout(),
                selected_payload.exit_contract(),
            );
        }
        let payload = GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract);
        let payload_handle = self.record_static_prepared_memory_effect_payload_for_execution_block_handle(execution_block_handle, payload);
        self.record_static_prepared_memory_execution_block_handle(
            execution_mode,
            execution_block_handle,
            selected_entry,
            memory_effect_layout,
            exit_contract,
            payload_handle,
        );
        (payload_handle, selected_entry, memory_effect_layout, exit_contract)
    }

    fn stage_static_prepared_memory_payload_import_payload_handle_with_ensured_page_slot(
        &mut self,
        execution_block_handle: ArenaHandle,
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
        let selected_entry = self.select_static_prepared_memory_entry_for_ensured_page_slot(
            execution_block_handle,
            execution_mode,
            page_index,
            slot_index,
            incoming_entry,
            memory_effect_layout,
        );
        if selected_entry != incoming_entry {
            let selected_payload = self.prepared_memory_effect_payload_for_execution_block_handle(execution_block_handle);
            return (
                ArenaHandle::dummy(),
                selected_entry,
                selected_payload.memory_effect_layout(),
                selected_payload.exit_contract(),
            );
        }
        let payload = GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract);
        let payload_handle = self.record_static_prepared_memory_effect_payload_for_execution_block_handle(execution_block_handle, payload);
        self.record_static_prepared_memory_execution_block_handle(
            execution_mode,
            execution_block_handle,
            selected_entry,
            memory_effect_layout,
            exit_contract,
            payload_handle,
        );
        (payload_handle, selected_entry, memory_effect_layout, exit_contract)
    }

    #[cfg(test)]
    fn reserve_static_prepared_register_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);
    }

    fn reserve_exact_static_prepared_register_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs_exact(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);
    }

    #[cfg(test)]
    fn reserve_static_prepared_block_memory_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);
    }

    fn reserve_exact_static_prepared_block_memory_page_vector_capacity(
        &mut self,
        page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        page_reserve.reserve_vecs_exact(&mut self.arm_static_run_pages, &mut self.thumb_static_run_pages);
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
        if self.has_shared_static_prepared_image() {
            return;
        }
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
        self.assert_no_shared_static_prepared_image_for_mutation();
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

    fn static_prepared_execution_payload_sources_where(
        &self,
        mut accepts_entry_source: impl FnMut(GbaMachineArm7tdmiPreparedStaticBlockEntrySource) -> bool,
    ) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        let mut sources = Vec::new();
        for execution_mode in [ArmExecutionMode::Arm, ArmExecutionMode::Thumb] {
            for (page_index, page) in self
                .static_run_pages(execution_mode)
                .iter()
                .enumerate()
                .filter_map(|(page_index, page)| page.as_ref().map(|page| (page_index, page)))
            {
                for (slot_index, execution_block_handle) in page.iter().copied().enumerate() {
                    if execution_block_handle.is_dummy() {
                        continue;
                    }
                    let Some(instruction_address) = static_prepared_instruction_address_for_page_slot(execution_mode, page_index, slot_index) else {
                        continue;
                    };
                    let Some(entry_source) =
                        self.static_prepared_execution_block_entry_source_from_handle(instruction_address, execution_mode, execution_block_handle)
                    else {
                        continue;
                    };
                    if accepts_entry_source(entry_source) {
                        sources.push((execution_block_handle, entry_source));
                    }
                }
            }
        }
        for (key, execution_block_handle) in self
            .static_run_keys()
            .iter()
            .copied()
            .zip(self.static_run_handles().iter().copied())
        {
            let Some(execution_mode) = key.execution_mode() else {
                continue;
            };
            let instruction_address = key.instruction_address();
            if prepared_register_entry_page_slot(instruction_address, execution_mode).is_some() {
                continue;
            }
            let Some(entry_source) = self.static_prepared_execution_block_entry_source_from_handle(instruction_address, execution_mode, execution_block_handle)
            else {
                continue;
            };
            if accepts_entry_source(entry_source) {
                sources.push((execution_block_handle, entry_source));
            }
        }
        sources
    }

    fn static_prepared_execution_payload_sources_for_backend_kind(
        &self,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    ) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_where(|entry_source| entry_source.entry_member().backend_kind() == backend_kind)
    }

    pub(super) fn static_prepared_register_execution_payload_sources(&self) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_for_backend_kind(GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly)
    }

    pub(super) fn static_prepared_direct_memory_execution_payload_sources(&self) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_where(|entry_source| {
            entry_source.entry_member().memory_entry_kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        })
    }

    pub(super) fn static_prepared_control_execution_payload_sources(&self) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_for_backend_kind(GbaMachineArm7tdmiPreparedExecutionBackendKind::Control)
    }

    pub(super) fn static_prepared_block_memory_execution_payload_sources(&self) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_for_backend_kind(GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory)
    }

    pub(super) fn static_prepared_span_execution_payload_sources(&self) -> Vec<(ArenaHandle, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        self.static_prepared_execution_payload_sources_where(|entry_source| {
            let entry_member = entry_source.entry_member();
            match entry_member.foreground_entry_route() {
                GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::Span => true,
                GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan => entry_source.can_extend_span(),
                _ => false,
            }
        })
    }

    pub(super) fn first_linear_static_prepared_entry_source_in_op_range(
        &self,
        base_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_op_count: u16,
        max_op_count: u16,
    ) -> Option<(u16, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        if first_op_count == 0 || first_op_count > max_op_count {
            return None;
        }
        let instruction_width = execution_mode.instruction_width_bytes();
        let static_run_pages = self.static_run_pages(execution_mode);
        if static_run_pages.is_empty() {
            return None;
        }
        let first_instruction_address = base_instruction_address.checked_add(u32::from(first_op_count).checked_mul(instruction_width)?)?;
        let Some((first_page_index, first_slot_index)) = prepared_register_entry_page_slot(first_instruction_address, execution_mode) else {
            return self.first_linear_static_prepared_entry_source_in_op_range_slow(
                base_instruction_address,
                execution_mode,
                first_op_count,
                max_op_count,
                static_run_pages,
            );
        };
        let instruction_width_usize = execution_mode.instruction_width_bytes() as usize;
        let page_slot_count = GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT / instruction_width_usize;
        let max_slot_offset = usize::from(max_op_count.saturating_sub(first_op_count));
        if first_slot_index.saturating_add(max_slot_offset) >= page_slot_count {
            return self.first_linear_static_prepared_entry_source_in_op_range_slow(
                base_instruction_address,
                execution_mode,
                first_op_count,
                max_op_count,
                static_run_pages,
            );
        }
        let Some(static_run_page) = static_run_pages.get(first_page_index).and_then(Option::as_ref) else {
            return self.first_linear_static_prepared_entry_source_in_op_range_slow(
                base_instruction_address,
                execution_mode,
                first_op_count,
                max_op_count,
                static_run_pages,
            );
        };
        let reject_pages = self
            .prepared_static_runtime_feedback
            .reject_pages(execution_mode);
        let reject_page = reject_pages.get(first_page_index).and_then(Option::as_ref);

        for op_count_before_entry in first_op_count..=max_op_count {
            let slot_index = first_slot_index + usize::from(op_count_before_entry - first_op_count);
            if reject_page.is_some_and(|page| page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD) {
                continue;
            }
            let execution_block_handle = static_run_page[slot_index];
            if execution_block_handle.is_dummy() {
                continue;
            }
            let instruction_address = base_instruction_address.checked_add(u32::from(op_count_before_entry).checked_mul(instruction_width)?)?;
            if let Some(prepared_static_source) =
                self.static_prepared_execution_block_entry_source_from_handle(instruction_address, execution_mode, execution_block_handle)
            {
                return Some((op_count_before_entry, prepared_static_source));
            }
        }

        None
    }

    fn first_linear_static_prepared_entry_source_in_op_range_slow(
        &self,
        base_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_op_count: u16,
        max_op_count: u16,
        static_run_pages: &[Option<GbaMachineArm7tdmiExecutionBlockHandlePage>],
    ) -> Option<(u16, GbaMachineArm7tdmiPreparedStaticBlockEntrySource)> {
        let instruction_width = execution_mode.instruction_width_bytes();
        let reject_pages = self
            .prepared_static_runtime_feedback
            .reject_pages(execution_mode);

        for op_count_before_entry in first_op_count..=max_op_count {
            let instruction_address = base_instruction_address.checked_add(u32::from(op_count_before_entry).checked_mul(instruction_width)?)?;
            let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
                continue;
            };
            if reject_pages
                .get(page_index)
                .and_then(Option::as_ref)
                .is_some_and(|page| page[slot_index] >= GBA_ARM7TDMI_PREPARED_STATIC_RUNTIME_REJECT_THRESHOLD)
            {
                continue;
            }
            let Some(execution_block_handle) = static_run_pages
                .get(page_index)
                .and_then(Option::as_ref)
                .map(|page| page[slot_index])
            else {
                continue;
            };
            if let Some(prepared_static_source) =
                self.static_prepared_execution_block_entry_source_from_handle(instruction_address, execution_mode, execution_block_handle)
            {
                return Some((op_count_before_entry, prepared_static_source));
            }
        }

        None
    }

    #[cfg(test)]
    fn static_prepared_execution_block_span(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        if max_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::DUMMY;
        }

        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::DUMMY;
        };
        let Some(page) = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
        else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::DUMMY;
        };
        let first_handle = page[slot_index];
        self.static_prepared_execution_block_span_from_handle(instruction_address, execution_mode, first_handle, max_count)
    }

    #[cfg(test)]
    pub(super) fn static_prepared_execution_block_span_from_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_handle: ArenaHandle,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        let span_head = self.static_prepared_execution_block_span_head_from_handle(instruction_address, execution_mode, first_handle);
        self.static_prepared_execution_block_span_from_head(span_head, max_count)
    }

    pub(super) fn static_prepared_execution_block_span_head_from_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        if let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode)
            && let Some(span_head) = self.static_prepared_execution_block_span_head_from_shared_page(execution_mode, page_index, slot_index, first_handle)
        {
            return span_head;
        }
        self.raw_static_prepared_execution_block_span_head_from_handle(instruction_address, execution_mode, first_handle)
    }

    pub(super) fn static_prepared_execution_block_entry_source_from_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        let span_head = self.static_prepared_execution_block_span_head_from_handle(instruction_address, execution_mode, execution_block_handle);
        if span_head.is_dummy() {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
            instruction_address,
            execution_mode,
            execution_block_handle,
            self.prepared_static_span_execution_payload_handle_for_execution_block_handle(execution_block_handle),
            span_head,
        ))
    }

    fn raw_static_prepared_execution_block_span_head_from_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        first_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        let first_candidate = self.prepared_static_entry_span_candidate_for_handle(first_handle, instruction_address, execution_mode, 0);
        let first_member = first_candidate.member;
        let first_op_count = first_member.op_count();
        if first_op_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::DUMMY;
        }
        self.static_prepared_execution_block_span_head_from_member(first_member)
    }

    fn static_prepared_execution_block_span_head_from_member(
        &self,
        first_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        if first_member.is_dummy() {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::DUMMY;
        }
        let instruction_address = first_member.instruction_address();
        let execution_mode = first_member.execution_mode();
        let first_op_count = first_member.op_count();
        let exit_contract = first_member.exit_contract();
        if !Self::prepared_static_entry_exit_contract_is_fallthrough(instruction_address, execution_mode, first_op_count, exit_contract) {
            if first_member.backend_kind() == GbaMachineArm7tdmiPreparedExecutionBackendKind::Control
                || Self::prepared_static_entry_exit_contract_is_dynamic_terminal(instruction_address, execution_mode, first_op_count, exit_contract)
            {
                return GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(first_member, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY);
            }
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::DUMMY;
        }
        GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(first_member, self.static_prepared_execution_block_successor_member(first_member))
    }

    pub(super) fn static_prepared_execution_block_span_from_head(
        &self,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
        max_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        if max_count == 0 || span_head.is_dummy() {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::DUMMY;
        }
        let first_member = span_head.member();
        if !span_head.can_extend_span() {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpan::from_first_member(first_member);
        }
        let instruction_address = first_member.instruction_address();
        let execution_mode = first_member.execution_mode();
        let first_op_count = first_member.op_count();

        let mut span = GbaMachineArm7tdmiPreparedExecutionBlockSpan::from_first_member(first_member);
        let mut next_successor_member = span_head.successor_member();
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
            let next_member = if !next_successor_member.is_dummy() {
                let member = next_successor_member;
                next_successor_member = GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY;
                member
            } else {
                let next_slot_index = slot_index.saturating_add(span_op_count as usize);
                if next_slot_index >= page.len() {
                    break;
                }

                let next_handle = page[next_slot_index];
                let next_instruction_address = instruction_address.wrapping_add(u32::from(span_op_count) * u32::from(execution_mode.instruction_width_bytes()));
                self.prepared_static_entry_span_candidate_for_handle(next_handle, next_instruction_address, execution_mode, span_op_count)
                    .member
            };
            let next_op_count = next_member.op_count();
            if next_op_count == 0 {
                break;
            }
            if !Self::prepared_static_entry_exit_contract_is_fallthrough(
                next_member.instruction_address(),
                execution_mode,
                next_op_count,
                next_member.exit_contract(),
            ) {
                if Self::prepared_static_entry_exit_contract_is_dynamic_terminal(
                    next_member.instruction_address(),
                    execution_mode,
                    next_op_count,
                    next_member.exit_contract(),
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

    fn static_prepared_execution_block_successor_member(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(span_member.instruction_address(), span_member.execution_mode()) else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY;
        };
        let Some(page) = self
            .static_run_pages(span_member.execution_mode())
            .get(page_index)
            .and_then(Option::as_ref)
        else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY;
        };
        let next_slot_index = slot_index.saturating_add(span_member.op_count() as usize);
        let Some(next_handle) = page.get(next_slot_index).copied() else {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY;
        };
        let next_instruction_address = span_member
            .instruction_address()
            .wrapping_add(u32::from(span_member.op_count()) * u32::from(span_member.execution_mode().instruction_width_bytes()));
        self.prepared_static_entry_span_candidate_for_handle(next_handle, next_instruction_address, span_member.execution_mode(), span_member.op_count())
            .member
    }

    pub(super) fn static_prepared_execution_block_successor_source_for_member(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        if span_member.is_dummy() {
            return None;
        }
        let successor_member = self.static_prepared_execution_block_successor_member(span_member);
        if successor_member.is_dummy() {
            return None;
        }
        let successor_member = successor_member.with_block_op_offset(0);
        let successor_span_head = self.static_prepared_execution_block_span_head_from_member(successor_member);
        if successor_span_head.is_dummy() {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
            successor_member.instruction_address(),
            successor_member.execution_mode(),
            successor_member.execution_block_handle(),
            self.prepared_static_span_execution_payload_handle_for_execution_block_handle(successor_member.execution_block_handle()),
            successor_span_head,
        ))
    }

    fn prepared_static_entry_span_candidate_for_handle(
        &self,
        execution_block_handle: ArenaHandle,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        block_op_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate {
        let execution_block = self.execution_block(execution_block_handle);
        let cached_member_facts = execution_block.cached_prepared_member_facts();
        let member_facts = if cached_member_facts.is_dummy() {
            let op_count = execution_block.prepared_static_entry_op_count();
            let backend_kind = if execution_block.has_prepared_memory_entry() {
                GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory
            } else if execution_block.has_prepared_register_entry() {
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
            } else if execution_block.has_prepared_control_entry() {
                GbaMachineArm7tdmiPreparedExecutionBackendKind::Control
            } else {
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly
            };
            let memory_entry_kind = execution_block.prepared_memory_entry().kind();
            let memory_effect_layout = execution_block.prepared_static_entry_memory_effect_layout();
            let direct_memory_payload = (memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory)
                .then(|| self.prepared_direct_memory_effect_payload_for_handle(execution_block.prepared_direct_memory_payload_handle()));
            GbaMachineArm7tdmiPreparedExecutionBlockCachedMemberFacts::new(
                execution_mode,
                backend_kind,
                memory_entry_kind,
                memory_effect_layout,
                execution_block.prepared_static_entry_exit_contract(),
                op_count,
                direct_memory_payload,
            )
        } else {
            cached_member_facts
        };
        let op_count = member_facts.op_count;
        if op_count == 0 {
            return GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate::DUMMY;
        }
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let static_exit_program_counter = Self::prepared_static_entry_static_exit_program_counter_for_exit_contract(
            member_facts.exit_contract,
            instruction_address,
            execution_mode,
            op_count,
        );
        let member = GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::new(
            execution_block_handle,
            execution_block.prepared_register_payload_handle(),
            self.local_prepared_register_execution_payload_handle_for_execution_block_handle(execution_block_handle),
            execution_block.prepared_direct_memory_payload_handle(),
            self.prepared_static_direct_memory_execution_payload_handle_for_execution_block_handle(execution_block_handle),
            self.prepared_block_memory_execution_payload_handle_for_execution_block(execution_block_handle),
            self.prepared_static_control_execution_payload_handle_for_execution_block_handle(execution_block_handle),
            self.prepared_bulk_memory_plan_handle_for_execution_block(execution_block_handle, execution_block),
            member_facts.backend_kind,
            member_facts.memory_entry_kind,
            member_facts.memory_effect_layout,
            member_facts.block_memory_backend_route,
            member_facts.direct_memory_payload_route,
            member_facts.foreground_entry_route,
            member_facts.register_or_control_noop_without_dynamic_control_exit,
            member_facts.entry_class,
            member_facts.exit_contract,
            block_op_offset,
            instruction_address,
            execution_mode,
            instruction_fetch_timing_plan,
            op_count,
            member_facts.descriptor_instruction_count,
            member_facts.prepared_execution_exit_kind,
            member_facts.allows_trusted_static_exit,
            member_facts.static_min_cycle_budget_floor,
            member_facts.direct_memory_first_op_cycle_floor,
            static_exit_program_counter,
        );
        GbaMachineArm7tdmiPreparedExecutionBlockSpanCandidate { member }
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
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        exit_contract: EffectGraphPreparedExitContract,
        op_count: u16,
    ) -> u16 {
        if op_count == 0 {
            return 0;
        }
        if matches!(backend_kind, GbaMachineArm7tdmiPreparedExecutionBackendKind::Control) {
            return op_count;
        }
        if exit_contract.has_dynamic_exit() {
            op_count.saturating_add(1)
        } else {
            op_count
        }
    }

    const fn prepared_static_entry_prepared_execution_exit_kind(
        op_count: u16,
        descriptor_instruction_count: u16,
    ) -> GbaMachineArm7tdmiPreparedExecutionExitKind {
        if descriptor_instruction_count > op_count {
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticBranch
        } else {
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough
        }
    }

    fn prepared_static_entry_allows_trusted_static_exit(
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> bool {
        if memory_effect_layout.is_read_effect() && memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
            return false;
        }
        exit_contract.is_noop() || exit_contract.is_static_fallthrough()
    }

    fn prepared_static_entry_static_min_cycle_budget_floor(
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        op_count: u16,
    ) -> u32 {
        let min_cycle_budget = if memory_entry_kind.is_noop() {
            u32::from(op_count)
        } else {
            u32::from(op_count).saturating_add(Self::prepared_static_memory_layout_cycle_floor(memory_effect_layout))
        };

        if exit_contract.has_dynamic_exit()
            && memory_entry_kind == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
            && memory_effect_layout.is_read_effect()
        {
            min_cycle_budget.max(GBA_ARM7TDMI_PREPARED_STATIC_DIRECT_MEMORY_DYNAMIC_EXIT_MIN_CYCLE_BUDGET)
        } else if exit_contract.has_dynamic_exit() {
            min_cycle_budget.max(GBA_ARM7TDMI_PREPARED_STATIC_DYNAMIC_EXIT_MIN_CYCLE_BUDGET)
        } else {
            min_cycle_budget
        }
    }

    fn prepared_static_memory_layout_cycle_floor(layout: EffectGraphMemoryEffectLayout) -> u32 {
        if !layout.is_block_effect() && layout.is_read_effect() && layout.is_write_effect() {
            layout.transfer_count().saturating_mul(8)
        } else if layout.is_block_effect() || layout.is_read_effect() || layout.is_write_effect() {
            layout.transfer_count()
        } else {
            0
        }
    }

    fn prepared_static_entry_direct_memory_first_op_cycle_floor(
        memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor {
        if memory_entry_kind != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory || direct_memory_payload.op_count() == 0 {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        }

        if !direct_memory_payload.is_memory_op_offset(0) {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::register_prefix();
        }

        if direct_memory_payload.requires_opcode_direct_execution()
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || direct_memory_payload.memory_op_count() != 1
        {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::opcode_direct_memory_access();
        }

        if memory_effect_layout.transfer_count() != 1 || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect() {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        }

        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        }
        let access_byte_width = memory_effect_layout.access_byte_width();
        if access_byte_width != 1 && access_byte_width != 2 && access_byte_width != 4 {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        }

        if memory_effect_layout.is_read_effect() {
            let Some(base_register_index) = memory_effect_layout.source_base_register_index() else {
                return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
            };
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::memory_access(
                GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Load,
                base_register_index,
                memory_effect_layout.source_start_offset(),
                access_byte_width,
            );
        }

        let Some(base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        };
        if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::default();
        }
        GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloor::memory_access(
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Store,
            base_register_index,
            memory_effect_layout.destination_start_offset(),
            access_byte_width,
        )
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

        let _ = (instruction_address, execution_mode, op_count);
        true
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
            let Some(execution_block_handle) =
                self.static_run_page_execution_block_handle_for_page_slot_for_recording(instruction_address, execution_mode, page_index, slot_index)
            else {
                return;
            };
            let payload_handle = self.record_static_prepared_register_effect_payload_for_execution_block_handle(execution_block_handle, payload);
            self.execution_block_arena_mut()
                .get_mut(execution_block_handle)
                .record_prepared_register_payload_handle(execution_mode, payload_handle, op_count, exit_contract);
            self.record_static_prepared_entry_available();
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
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }
        let recorded_prepared_entry = !payload_handle.is_dummy();
        {
            let execution_block = self.execution_block_arena_mut().get_mut(execution_block_handle);
            execution_block.record_run(run);
            if recorded_prepared_entry {
                execution_block.record_prepared_register_payload_handle(execution_mode, payload_handle, run.op_count(), exit_contract);
            }
        }
        if recorded_prepared_entry {
            self.record_static_prepared_entry_available();
        }
    }

    pub(super) fn attach_static_prepared_control_payload_entry(
        &mut self,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        instruction_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if self.has_shared_static_prepared_image() || instruction_count == 0 {
            return;
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.execution_block_arena_mut()
            .get_mut(execution_block_handle)
            .record_prepared_control_entry(execution_mode, instruction_count, exit_contract);
        self.record_static_prepared_entry_available();
    }

    pub(super) fn record_unpaged_static_prepared_control_payload_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        instruction_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) {
        if self.has_shared_static_prepared_image() || instruction_count == 0 {
            return;
        }
        self.assert_no_shared_static_prepared_image_for_mutation();
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode);
        match self.keys.binary_search(&key) {
            Ok(block_index) => {
                let execution_block_handle = self.execution_block_handles[block_index];
                self.execution_block_arena_mut()
                    .get_mut(execution_block_handle)
                    .record_prepared_control_entry(execution_mode, instruction_count, exit_contract);
                self.record_static_prepared_entry_available();
            }
            Err(block_index) => {
                let mut execution_block = GbaMachineArm7tdmiExecutionBlock::default();
                execution_block.record_prepared_control_entry(execution_mode, instruction_count, exit_contract);
                let execution_block_handle = self.execution_block_arena_mut().insert(execution_block);
                self.keys.insert(block_index, key);
                self.execution_block_handles
                    .insert(block_index, execution_block_handle);
                self.record_static_prepared_entry_available();
            }
        }
    }

    pub(super) fn record_unpaged_static_prepared_register_payload_entry(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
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
        self.record_static_prepared_entry_available();
        payload_handle
    }

    fn record_static_prepared_register_effect_payload_for_execution_block_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }

        let existing_payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_register_payload_handle();
        if self
            .static_prepared()
            .prepared_register_payload_arena
            .is_valid_handle(existing_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_register_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        self.static_prepared_mut()
            .prepared_register_payload_arena
            .insert(payload)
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
            .record_prepared_register_payload_handle(execution_mode, payload_handle, op_count, exit_contract);
        self.record_static_prepared_entry_available();
    }

    #[cfg(test)]
    fn prepared_register_payload_page_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        let execution_block_handle = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])?;
        let payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_register_payload_handle();
        (!payload_handle.is_dummy()).then_some(payload_handle)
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
            let Some(execution_block_handle) =
                self.static_run_page_execution_block_handle_for_page_slot_for_recording(instruction_address, execution_mode, page_index, slot_index)
            else {
                return;
            };
            let payload_handle = self.record_static_prepared_direct_memory_effect_payload_for_execution_block_handle(execution_block_handle, payload);
            self.execution_block_arena_mut()
                .get_mut(execution_block_handle)
                .record_prepared_direct_memory_payload_handle(payload_handle);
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

    fn record_static_prepared_direct_memory_effect_payload_for_execution_block_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }

        let existing_payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_direct_memory_payload_handle();
        if self
            .static_prepared()
            .prepared_direct_memory_payload_arena
            .is_valid_handle(existing_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_direct_memory_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        self.static_prepared_mut()
            .prepared_direct_memory_payload_arena
            .insert(payload)
    }

    #[cfg(test)]
    fn prepared_direct_memory_payload_page_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        let execution_block_handle = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])?;
        let payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_direct_memory_payload_handle();
        (!payload_handle.is_dummy()).then_some(payload_handle)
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
        let Some(execution_block_handle) = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
        else {
            return GbaMachineArm7tdmiPreparedMemoryEntry::default();
        };
        self.prepared_memory_entry_for_execution_block_handle(execution_block_handle)
    }

    fn prepared_memory_entry_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        self.execution_block_arena()
            .get(execution_block_handle)
            .prepared_memory_entry()
    }

    pub(super) fn prepared_static_runtime_suppression(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
        self.prepared_static_runtime_feedback
            .runtime_suppression(instruction_address, execution_mode)
    }

    pub(super) fn prepared_static_runtime_is_suppressed(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.prepared_static_runtime_feedback
            .runtime_is_suppressed(instruction_address, execution_mode)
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
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_reject(instruction_address, execution_mode, suppression_source);
    }

    pub(super) fn record_prepared_static_entry_runtime_reject_until_suppressed(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        suppression_source: GbaMachineArm7tdmiPreparedRuntimeSuppressionSource,
    ) {
        self.prepared_static_runtime_feedback
            .record_runtime_reject_until_suppressed(instruction_address, execution_mode, suppression_source);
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

    #[cfg(test)]
    fn select_static_prepared_memory_entry_for_page_slot(
        &self,
        execution_block_handle: ArenaHandle,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        _page_index: usize,
        _slot_index: usize,
        incoming_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        incoming_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let existing_entry = self.prepared_memory_entry_for_execution_block_handle(execution_block_handle);
        let existing_payload =
            self.prepared_memory_effect_payload_for_execution_block_handle_or_key(execution_block_handle, instruction_address, execution_mode);
        select_static_prepared_memory_entry(existing_entry, existing_payload, incoming_entry, incoming_layout)
    }

    fn select_static_prepared_memory_entry_for_ensured_page_slot(
        &self,
        execution_block_handle: ArenaHandle,
        execution_mode: ArmExecutionMode,
        _page_index: usize,
        _slot_index: usize,
        incoming_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        incoming_layout: EffectGraphMemoryEffectLayout,
    ) -> GbaMachineArm7tdmiPreparedMemoryEntry {
        let _ = execution_mode;
        let existing_entry = self.prepared_memory_entry_for_execution_block_handle(execution_block_handle);
        let existing_payload = self.prepared_memory_effect_payload_for_execution_block_handle(execution_block_handle);
        select_static_prepared_memory_entry(existing_entry, existing_payload, incoming_entry, incoming_layout)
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
        let Some(execution_block_handle) =
            self.static_run_page_execution_block_handle_for_page_slot_for_recording(instruction_address, execution_mode, page_index, slot_index)
        else {
            return;
        };
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let selected_entry = self.select_static_prepared_memory_entry_for_page_slot(
            execution_block_handle,
            instruction_address,
            execution_mode,
            page_index,
            slot_index,
            incoming_entry,
            memory_effect_layout,
        );

        if selected_entry == incoming_entry {
            let payload_handle = self.record_static_prepared_memory_effect_payload_for_execution_block_handle(
                execution_block_handle,
                GbaMachineArm7tdmiPreparedMemoryEffectPayload::new(kind, op_count, memory_effect_layout, exit_contract),
            );
            self.record_static_prepared_memory_execution_block_handle(
                execution_mode,
                execution_block_handle,
                selected_entry,
                memory_effect_layout,
                exit_contract,
                payload_handle,
            );
        }
    }

    pub(super) fn attach_static_prepared_block_memory_payload_entry(
        &mut self,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        selected_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        direct_memory_payload_handle: ArenaHandle,
        memory_payload_handle: ArenaHandle,
        bulk_memory_plan_handle: ArenaHandle,
    ) {
        if self.has_shared_static_prepared_image() {
            return;
        }
        if memory_payload_handle.is_dummy() && direct_memory_payload_handle.is_dummy() && bulk_memory_plan_handle.is_dummy() {
            return;
        }
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }

        let recorded_prepared_entry = selected_memory_entry.op_count() != 0;
        let direct_memory_payload =
            if selected_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory && !direct_memory_payload_handle.is_dummy() {
                Some(self.prepared_direct_memory_effect_payload_for_handle(direct_memory_payload_handle))
            } else {
                None
            };
        {
            let execution_block = self.execution_block_arena_mut().get_mut(execution_block_handle);
            if recorded_prepared_entry {
                execution_block.record_prepared_memory_entry(
                    execution_mode,
                    selected_memory_entry,
                    memory_effect_layout,
                    exit_contract,
                    direct_memory_payload,
                );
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
        if recorded_prepared_entry {
            self.record_static_prepared_entry_available();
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
        if self.has_shared_static_prepared_image() {
            return;
        }
        let incoming_entry = GbaMachineArm7tdmiPreparedMemoryEntry::new(kind, op_count);
        let selected_memory_entry = self.record_unpaged_static_prepared_memory_entry_with_layout_and_exit_contract(
            instruction_address,
            execution_mode,
            kind,
            op_count,
            memory_effect_layout,
            exit_contract,
        );
        if selected_memory_entry != incoming_entry {
            return;
        }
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

    #[cfg(test)]
    fn prepared_memory_effect_payload_for_page_slot(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        let execution_block_handle = self
            .static_run_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
            .unwrap_or_else(ArenaHandle::dummy);
        self.prepared_memory_effect_payload_for_execution_block_handle_or_key(execution_block_handle, instruction_address, execution_mode)
    }

    fn prepared_memory_effect_payload_for_execution_block_handle(
        &self,
        execution_block_handle: ArenaHandle,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        let payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_memory_payload_handle();
        *self
            .static_prepared()
            .prepared_memory_payload_arena
            .get(payload_handle)
    }

    #[cfg(test)]
    fn prepared_memory_effect_payload_for_execution_block_handle_or_key(
        &self,
        execution_block_handle: ArenaHandle,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
        let payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_memory_payload_handle();
        if self
            .static_prepared()
            .prepared_memory_payload_arena
            .is_valid_handle(payload_handle)
        {
            return *self
                .static_prepared()
                .prepared_memory_payload_arena
                .get(payload_handle);
        }

        self.prepared_memory_effect_payload_for_key(instruction_address, execution_mode)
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

    #[cfg(test)]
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
        _execution_mode: ArmExecutionMode,
    ) {
        let static_prepared = self.static_prepared_mut();
        static_prepared.prepared_memory_payload_keys.clear();
        static_prepared.prepared_memory_payload_handles.clear();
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
        let payload_handle = match static_prepared.prepared_memory_payload_keys.binary_search(&key) {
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
        };
        self.record_static_prepared_entry_available();
        payload_handle
    }

    fn record_static_prepared_memory_effect_payload_for_execution_block_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    ) -> ArenaHandle {
        if payload.op_count() == 0
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return ArenaHandle::dummy();
        }

        let existing_payload_handle = self
            .execution_block_arena()
            .get(execution_block_handle)
            .prepared_memory_payload_handle();
        if self
            .static_prepared()
            .prepared_memory_payload_arena
            .is_valid_handle(existing_payload_handle)
        {
            *self
                .static_prepared_mut()
                .prepared_memory_payload_arena
                .get_mut(existing_payload_handle) = payload;
            return existing_payload_handle;
        }

        self.static_prepared_mut()
            .prepared_memory_payload_arena
            .insert(payload)
    }

    fn record_static_prepared_memory_execution_block_handle(
        &mut self,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        prepared_memory_entry: GbaMachineArm7tdmiPreparedMemoryEntry,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        payload_handle: ArenaHandle,
    ) {
        if prepared_memory_entry.op_count() == 0
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        {
            let direct_memory_payload = if prepared_memory_entry.kind() == GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
                let direct_memory_payload_handle = self
                    .execution_block_arena()
                    .get(execution_block_handle)
                    .prepared_direct_memory_payload_handle();
                self.static_prepared()
                    .prepared_direct_memory_payload_arena
                    .is_valid_handle(direct_memory_payload_handle)
                    .then(|| self.prepared_direct_memory_effect_payload_for_handle(direct_memory_payload_handle))
            } else {
                None
            };
            let execution_block = self.execution_block_arena_mut().get_mut(execution_block_handle);
            execution_block.record_prepared_memory_entry(
                execution_mode,
                prepared_memory_entry,
                memory_effect_layout,
                exit_contract,
                direct_memory_payload,
            );
            if !payload_handle.is_dummy() {
                execution_block.record_prepared_memory_payload_handle(payload_handle);
            }
        }
        self.record_static_prepared_entry_available();
    }

    pub(super) fn record_static_prepared_block_memory_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy()
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_block_memory_execution_payload_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, payload_handle);
    }

    pub(super) fn record_static_prepared_register_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy()
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_register_execution_payload_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, payload_handle);
    }

    pub(super) fn record_static_prepared_direct_memory_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy()
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_direct_memory_execution_payload_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, payload_handle);
    }

    pub(super) fn record_static_prepared_control_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if payload_handle.is_dummy()
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_control_execution_payload_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, payload_handle);
    }

    pub(super) fn record_static_prepared_bulk_memory_plan_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        plan_handle: ArenaHandle,
    ) {
        if plan_handle.is_dummy()
            || !self
                .execution_block_arena()
                .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_bulk_memory_plan_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, plan_handle);
    }

    pub(super) fn record_static_prepared_span_execution_payload_handle(
        &mut self,
        execution_block_handle: ArenaHandle,
        payload_handle: ArenaHandle,
    ) {
        if !self
            .execution_block_arena()
            .is_valid_handle(execution_block_handle)
        {
            return;
        }
        self.clear_localized_static_run_span_head_pages();
        self.prepared_span_execution_payload_handles
            .record_payload_handle_for_owner_handle(execution_block_handle, payload_handle);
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
        if let Some(image) = self.shared_static_prepared_image.as_ref() {
            match execution_mode {
                ArmExecutionMode::Arm => &image.arm_static_run_pages,
                ArmExecutionMode::Thumb => &image.thumb_static_run_pages,
            }
        } else {
            match execution_mode {
                ArmExecutionMode::Arm => &self.arm_static_run_pages,
                ArmExecutionMode::Thumb => &self.thumb_static_run_pages,
            }
        }
    }

    fn shared_static_run_span_head_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> Option<&[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadPage>]> {
        self.shared_static_prepared_image
            .as_ref()
            .map(|image| match execution_mode {
                ArmExecutionMode::Arm => image.arm_static_run_span_head_pages.as_ref(),
                ArmExecutionMode::Thumb => image.thumb_static_run_span_head_pages.as_ref(),
            })
    }

    fn shared_static_run_span_head_index_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> Option<&[Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadIndexPage>]> {
        self.shared_static_prepared_image
            .as_ref()
            .map(|image| match execution_mode {
                ArmExecutionMode::Arm => image.arm_static_run_span_head_index_pages.as_ref(),
                ArmExecutionMode::Thumb => image.thumb_static_run_span_head_index_pages.as_ref(),
            })
    }

    fn static_prepared_execution_block_span_head_from_shared_page(
        &self,
        execution_mode: ArmExecutionMode,
        page_index: usize,
        slot_index: usize,
        first_handle: ArenaHandle,
    ) -> Option<GbaMachineArm7tdmiPreparedExecutionBlockSpanHead> {
        if first_handle.is_dummy() {
            return None;
        }
        let span_head_index = self
            .shared_static_run_span_head_index_pages(execution_mode)?
            .get(page_index)
            .and_then(Option::as_ref)
            .and_then(|index_page| index_page.get(slot_index))
            .copied()
            .filter(|span_head_index| *span_head_index != GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_HEAD_INDEX_EMPTY)?;
        if let Some(localized_span_head) = self
            .localized_static_run_span_head_pages(execution_mode)
            .and_then(|pages| pages.get(page_index))
            .and_then(Option::as_ref)
            .and_then(|span_head_page| span_head_page.get(usize::from(span_head_index)))
            .map(|slot| slot.span_head)
            .filter(|span_head| !span_head.is_dummy() && span_head.member().execution_block_handle() == first_handle)
        {
            return Some(localized_span_head);
        }
        let span_head_page = self
            .shared_static_run_span_head_pages(execution_mode)?
            .get(page_index)
            .and_then(Option::as_ref)?;
        let span_head = span_head_page
            .get(usize::from(span_head_index))
            .map(|slot| slot.span_head)
            .unwrap_or_default();
        if span_head.is_dummy() || span_head.member().execution_block_handle() != first_handle {
            return None;
        }
        Some(self.span_head_with_local_prepared_payload_handles(span_head))
    }

    fn materialized_static_run_span_head_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> GbaMachineArm7tdmiMaterializedStaticRunSpanHeadPages {
        let mut span_head_index_pages = Vec::new();
        let span_head_pages = self
            .static_run_pages(execution_mode)
            .iter()
            .enumerate()
            .map(|(page_index, handle_page)| {
                let Some(handle_page) = handle_page.as_ref() else {
                    span_head_index_pages.push(None);
                    return None;
                };
                let mut span_head_slots = Vec::new();
                let mut span_head_index_page = new_prepared_static_span_head_index_page();
                for (slot_index, execution_block_handle) in handle_page.iter().copied().enumerate() {
                    if execution_block_handle.is_dummy() {
                        continue;
                    }
                    let Some(encoded_slot_index) = u16::try_from(slot_index).ok() else {
                        continue;
                    };
                    let Some(instruction_address) = static_prepared_instruction_address_for_page_slot(execution_mode, page_index, slot_index) else {
                        continue;
                    };
                    let span_head = Self::span_head_without_local_prepared_payload_handles(self.raw_static_prepared_execution_block_span_head_from_handle(
                        instruction_address,
                        execution_mode,
                        execution_block_handle,
                    ));
                    if span_head.is_dummy() {
                        continue;
                    }
                    span_head_index_page[slot_index] = u16::try_from(span_head_slots.len()).unwrap_or(u16::MAX);
                    span_head_slots.push(GbaMachineArm7tdmiPreparedExecutionBlockSpanHeadSlot::new(encoded_slot_index, span_head));
                }
                if span_head_slots.is_empty() {
                    span_head_index_pages.push(None);
                    return None;
                }
                span_head_index_pages.push(Some(span_head_index_page));
                Some(span_head_slots.into_boxed_slice())
            })
            .collect();
        GbaMachineArm7tdmiMaterializedStaticRunSpanHeadPages {
            span_head_pages,
            span_head_index_pages: span_head_index_pages.into_boxed_slice(),
        }
    }

    fn static_run_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiExecutionBlockHandlePage>> {
        self.assert_no_shared_static_prepared_image_for_mutation();
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_static_run_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_static_run_pages,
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

fn static_prepared_instruction_address_for_page_slot(
    execution_mode: ArmExecutionMode,
    page_index: usize,
    slot_index: usize,
) -> Option<u32> {
    let page_byte_offset = page_index.checked_mul(GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_BYTE_COUNT)?;
    let slot_byte_offset = slot_index.checked_mul(execution_mode.instruction_width_bytes() as usize)?;
    let local_offset = page_byte_offset.checked_add(slot_byte_offset)?;
    GBA_ARM7TDMI_STATIC_ROM_BASE_ADDRESS.checked_add(u32::try_from(local_offset).ok()?)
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
    fn prepared_control_entry_import_preserves_terminal_branch_contract() {
        let exit_contract = EffectGraphPreparedExitContract::conditional_branch(0x0800_0100, 0xBAFF_FFFE, 0x0800_0108, 0x0800_0100);

        let entry_import = GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(0x0800_0100, ArmExecutionMode::Arm, 1, exit_contract);

        assert_eq!(entry_import.instruction_address(), 0x0800_0100);
        assert_eq!(entry_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(entry_import.kind(), EffectGraphPreparedControlEntryKind::TerminalBranch);
        assert_eq!(entry_import.instruction_count(), 1);
        assert_eq!(entry_import.exit_contract(), exit_contract);
        assert!(!entry_import.is_noop());
    }

    #[test]
    fn prepared_control_entry_import_keeps_zero_instruction_count_as_noop() {
        let exit_contract = EffectGraphPreparedExitContract::unconditional_branch(0x0800_0100, 0xEAFF_FFFE, 0x0800_0100);

        let entry_import = GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(0x0800_0100, ArmExecutionMode::Arm, 0, exit_contract);

        assert_eq!(entry_import.instruction_address(), 0x0800_0100);
        assert_eq!(entry_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(entry_import.kind(), EffectGraphPreparedControlEntryKind::None);
        assert_eq!(entry_import.instruction_count(), 0);
        assert!(entry_import.is_noop());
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
            ArenaHandle::new(
                first_handle.generation(),
                first_handle
                    .index()
                    .saturating_add(GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT - 1)
            )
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
        assert_eq!(stored_runs.register_tape(), GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(5));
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
    fn static_prepared_entry_availability_tracks_published_entries() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        assert!(!table.has_static_prepared_entries());

        table.record_static_prepared_register_effect_payload(0x0800_0000, ArmExecutionMode::Thumb, test_prepared_register_payload(2));
        assert!(table.has_static_prepared_entries());

        let image = table.imported_static_prepared_image(None);
        let mut installed_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        assert!(installed_table.install_imported_static_prepared_image(image, None));
        assert!(installed_table.has_static_prepared_entries());

        installed_table.clear();
        assert!(!installed_table.has_static_prepared_entries());
    }

    #[test]
    fn static_rom_runs_are_available_from_page_slots_without_sorted_lookup() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0004,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2).unwrap(),
        );
        table.keys.clear();
        table.execution_block_handles.clear();

        let stored_runs = table.static_runs(0x0800_0004, ArmExecutionMode::Thumb);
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
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(3).unwrap(),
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
        let span_payload_handle = ArenaHandle::new(7, 105);
        table.record_static_prepared_span_execution_payload_handle(first_handle, span_payload_handle);
        let source = table
            .static_prepared_execution_block_entry_source_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle)
            .expect("span source should be available");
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
        assert_eq!(source.prepared_span_execution_payload_handle(), span_payload_handle);
        assert!(!second_handle.is_dummy());
        assert_eq!(skipped_slot_handle, ArenaHandle::dummy());
        assert_eq!(capped_span.count(), 1);
        assert!(dummy_span.is_empty());
    }

    #[test]
    fn static_rom_prepared_execution_block_span_head_reuses_entry_for_span_build() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            first_handle,
            ArenaHandle::dummy(),
            table.static_prepared_execution_block_span_head_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle),
        );
        let span_head = source.span_head();
        let span = table.static_prepared_execution_block_span_from_head(span_head, 8);

        assert!(!span_head.is_dummy());
        assert!(span_head.can_extend_span());
        assert_eq!(span_head.member().execution_block_handle(), first_handle);
        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 2);
    }

    #[test]
    fn imported_static_prepared_image_materializes_span_heads_for_runtime_lookup() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let second_handle = table.static_run_handle(0x0800_000A, ArmExecutionMode::Thumb);
        let (page_index, slot_index) = prepared_register_entry_page_slot(0x0800_0008, ArmExecutionMode::Thumb).unwrap();

        let image = table.imported_static_prepared_image(None);
        let cached_span_head_page = image.thumb_static_run_span_head_pages[page_index]
            .as_ref()
            .unwrap();
        let cached_span_head_index_page = image.thumb_static_run_span_head_index_pages[page_index]
            .as_ref()
            .unwrap();
        let cached_span_head_index = cached_span_head_index_page[slot_index];
        let cached_span_head = cached_span_head_page
            .get(usize::from(cached_span_head_index))
            .unwrap()
            .span_head;

        assert_ne!(cached_span_head_index, GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_HEAD_INDEX_EMPTY);
        assert!(!cached_span_head.is_dummy());
        assert!(cached_span_head.can_extend_span());
        assert_eq!(cached_span_head.member().execution_block_handle(), first_handle);
        assert_eq!(cached_span_head.successor_member().execution_block_handle(), second_handle);

        let mut installed_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        assert!(installed_table.install_imported_static_prepared_image(image, None));
        assert_eq!(
            installed_table.static_prepared_execution_block_span_head_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle),
            cached_span_head
        );
    }

    #[test]
    fn installed_shared_static_prepared_image_localizes_span_head_payload_handles() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        table.record_static_prepared_register_effect_payload(0x0800_000A, ArmExecutionMode::Thumb, test_prepared_register_payload(1));
        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let first_local_payload_handle = ArenaHandle::new(7, 99);
        let image = table.imported_static_prepared_image(None);
        let (page_index, slot_index) = prepared_register_entry_page_slot(0x0800_0008, ArmExecutionMode::Thumb).unwrap();

        let mut installed_table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        assert!(installed_table.install_imported_static_prepared_image(image, None));
        installed_table.record_static_prepared_register_execution_payload_handle(first_handle, first_local_payload_handle);
        installed_table.materialize_shared_static_run_span_head_pages_with_local_payload_handles();

        let localized_span_head_index_page = installed_table
            .shared_static_run_span_head_index_pages(ArmExecutionMode::Thumb)
            .unwrap()[page_index]
            .as_ref()
            .unwrap();
        let localized_span_head_index = localized_span_head_index_page[slot_index];
        let localized_span_head_pages = installed_table
            .localized_static_run_span_head_pages
            .as_ref()
            .expect("expected localized static run span-head pages");
        let localized_span_head = localized_span_head_pages.thumb[page_index].as_ref().unwrap()[usize::from(localized_span_head_index)].span_head;

        assert_ne!(localized_span_head_index, GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_HEAD_INDEX_EMPTY);
        assert_eq!(
            localized_span_head
                .member()
                .prepared_register_execution_payload_handle(),
            first_local_payload_handle
        );
        assert_eq!(
            installed_table
                .static_prepared_execution_block_span_head_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle)
                .member()
                .prepared_register_execution_payload_handle(),
            first_local_payload_handle
        );
    }

    #[test]
    fn static_rom_prepared_execution_block_span_head_keeps_isolated_entry_single_member() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_prepared_register_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            first_handle,
            ArenaHandle::dummy(),
            table.static_prepared_execution_block_span_head_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle),
        );
        let span_head = source.span_head();
        let span = table.static_prepared_execution_block_span_from_head(span_head, 8);

        assert!(!span_head.is_dummy());
        assert!(!span_head.can_extend_span());
        assert_eq!(span.first_handle(), first_handle);
        assert_eq!(span.count(), 1);
    }

    #[test]
    fn static_rom_prepared_execution_block_spans_treat_stale_handles_as_dummy() {
        let table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let stale_handle = ArenaHandle::new(99, 99);
        let span = table.static_prepared_execution_block_span_from_handle(0x0800_0008, ArmExecutionMode::Thumb, stale_handle, 8);

        assert!(span.is_empty());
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
        let register_execution_block_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let register_execution_payload_handle = ArenaHandle::new(7, 99);
        table.record_static_prepared_register_execution_payload_handle(register_execution_block_handle, register_execution_payload_handle);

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
        assert_eq!(register_member.prepared_register_execution_payload_handle(), register_execution_payload_handle);
        assert_ne!(register_member.prepared_register_payload_handle(), register_execution_payload_handle);
        assert_eq!(
            register_member.prepared_execution_exit_kind(),
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough
        );
        assert!(register_member.allows_trusted_static_exit());
        assert_eq!(register_member.static_min_cycle_budget_floor(), 1);
        assert_eq!(register_member.static_exit_program_counter(), 0x0800_000E);
        assert_eq!(block_memory_member.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory);
        assert_eq!(block_memory_member.block_op_offset(), 1);
        assert_eq!(block_memory_member.instruction_address(), 0x0800_000A);
        assert_eq!(block_memory_member.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(block_memory_member.op_count(), 2);
        assert_eq!(block_memory_member.descriptor_instruction_count(), 2);
        assert_eq!(
            block_memory_member.block_memory_backend_route(),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::ProbeOrder
        );
        assert_eq!(
            block_memory_member.direct_memory_payload_route(),
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::None
        );
        assert_eq!(
            block_memory_member.prepared_execution_exit_kind(),
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough
        );
        assert!(block_memory_member.allows_trusted_static_exit());
        assert_eq!(block_memory_member.static_min_cycle_budget_floor(), 4);
        assert_eq!(
            block_memory_member.direct_memory_first_op_cycle_floor().kind(),
            GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::None
        );
        assert_eq!(block_memory_member.static_exit_program_counter(), 0x0800_0012);
    }

    #[test]
    fn static_rom_prepared_execution_block_span_members_pack_direct_memory_first_op_facts() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            1,
            1,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );

        table.record_static_prepared_direct_memory_effect_payload(0x0800_0008, ArmExecutionMode::Thumb, direct_memory_payload);
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            1,
            EffectGraphMemoryEffectLayout::direct_write(2, 1, 4, 0),
        );
        let execution_block_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let direct_memory_execution_payload_handle = ArenaHandle::new(7, 101);
        table.record_static_prepared_direct_memory_execution_payload_handle(execution_block_handle, direct_memory_execution_payload_handle);

        let span = table.static_prepared_execution_block_span(0x0800_0008, ArmExecutionMode::Thumb, 8);
        let span_member = span.member_at_offset(0);
        let first_op_cycle_floor = span_member.direct_memory_first_op_cycle_floor();

        assert_eq!(span.count(), 1);
        assert_eq!(
            span_member.block_memory_backend_route(),
            GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute::None
        );
        assert_eq!(
            span_member.direct_memory_payload_route(),
            GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::LayoutSingleMemoryOp
        );
        assert_eq!(
            span_member.prepared_direct_memory_execution_payload_handle(),
            direct_memory_execution_payload_handle
        );
        assert_ne!(span_member.prepared_direct_memory_payload_handle(), direct_memory_execution_payload_handle);
        assert_eq!(first_op_cycle_floor.kind(), GbaMachineArm7tdmiPreparedDirectMemoryFirstOpCycleFloorKind::Store);
        assert_eq!(first_op_cycle_floor.base_register_index(), 2);
        assert_eq!(first_op_cycle_floor.start_offset(), 0);
        assert_eq!(first_op_cycle_floor.access_byte_width(), 4);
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
    }

    #[test]
    fn executable_effect_block_table_recycles_execution_block_storage_on_clear() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2).unwrap(),
        );
        let execution_block_capacity = table.execution_block_arena.capacity();

        table.clear();
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(3).unwrap(),
        );

        assert_eq!(table.execution_block_arena.capacity(), execution_block_capacity);
        assert_eq!(
            table
                .static_runs(0x0800_0000, ArmExecutionMode::Thumb)
                .register_tape(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(3)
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
    fn imported_static_prepared_image_freeze_trims_staging_spare_capacity() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.reserve_static_run_capacity(8);
        table.reserve_static_prepared_payload_capacity(8, 7, 6);
        table.record_static_prepared_register_effect_payload(0x0200_0000, ArmExecutionMode::Thumb, test_prepared_register_payload(1));

        assert!(table.execution_block_arena.capacity() > table.execution_block_arena.len());
        assert!(table.static_prepared.prepared_register_payload_arena.capacity() > table.static_prepared.prepared_register_payload_arena.len());
        assert!(
            table
                .static_prepared
                .prepared_direct_memory_payload_arena
                .capacity()
                > table.static_prepared.prepared_direct_memory_payload_arena.len()
        );
        assert!(table.static_prepared.prepared_memory_payload_arena.capacity() > table.static_prepared.prepared_memory_payload_arena.len());

        let imported_image = table.into_exact_reserved_imported_static_prepared_image(None);

        assert_eq!(imported_image.execution_block_arena.capacity(), imported_image.execution_block_arena.len());
        assert_eq!(
            imported_image
                .static_prepared
                .prepared_register_payload_arena
                .capacity(),
            imported_image
                .static_prepared
                .prepared_register_payload_arena
                .len()
        );
        assert_eq!(
            imported_image
                .static_prepared
                .prepared_direct_memory_payload_arena
                .capacity(),
            imported_image
                .static_prepared
                .prepared_direct_memory_payload_arena
                .len()
        );
        assert_eq!(
            imported_image
                .static_prepared
                .prepared_memory_payload_arena
                .capacity(),
            imported_image
                .static_prepared
                .prepared_memory_payload_arena
                .len()
        );
        assert_eq!(
            imported_image
                .static_prepared
                .prepared_register_payload_keys
                .capacity(),
            imported_image
                .static_prepared
                .prepared_register_payload_keys
                .len()
        );
        assert_eq!(
            imported_image
                .static_prepared
                .prepared_register_payload_handles
                .capacity(),
            imported_image
                .static_prepared
                .prepared_register_payload_handles
                .len()
        );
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
            register_payload_import.entry_import().execution_mode(),
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
            register_execution_block_handle,
            register_payload_handle,
            register_payload_import.entry_import().exit_contract(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            block_memory_staged_payload_import
                .payload_import
                .entry_import()
                .execution_mode(),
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
        source_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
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
    fn installed_shared_static_prepared_image_refuses_legacy_mutation_paths() {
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
        source_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
        let imported_image = source_table.imported_static_prepared_image(None);
        assert!(target_table.install_imported_static_prepared_image(Arc::clone(&imported_image), None));
        let shared_image_strong_count = Arc::strong_count(&imported_image);

        target_table.reserve_static_run_capacity(4);
        target_table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        target_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
        target_table.record_local_static_run(
            0x0800_0002,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
        target_table.record_unpaged_static_prepared_register_payload_entry(
            0x0800_0004,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
            test_prepared_register_payload(1),
        );

        assert!(target_table.shared_static_prepared_image.is_some());
        assert_eq!(Arc::strong_count(&imported_image), shared_image_strong_count);
        assert!(target_table.keys.is_empty());
        assert!(target_table.execution_block_handles.is_empty());
        assert_eq!(
            target_table.static_run_handle(0x0800_0000, ArmExecutionMode::Thumb),
            source_table.static_run_handle(0x0800_0000, ArmExecutionMode::Thumb)
        );
        assert!(
            target_table
                .static_run_handle(0x0800_0002, ArmExecutionMode::Thumb)
                .is_dummy()
        );
        assert!(
            target_table
                .static_run_handle(0x0800_0004, ArmExecutionMode::Thumb)
                .is_dummy()
        );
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
        source_table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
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
        assert!(table.thumb_static_run_pages[block_memory_page_index].is_none());

        table.import_static_prepared_payload_batch_group_after_capacity_reserve(payload_import_batch_group);

        assert!(table.thumb_static_run_pages[register_page_index].is_some());
        assert!(table.thumb_static_run_pages[block_memory_page_index].is_some());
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
        let mut payload_imports_builder = GbaMachineArm7tdmiPreparedPayloadImportBuilder::with_capacity(2, 1, 0);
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
        let summary = payload_imports.summary();
        assert_eq!(summary.run_count(), 3);
        assert_eq!(summary.register_payload_count(), 2);
        assert_eq!(summary.block_memory_payload_count(), 1);
        assert_eq!(summary.arm_payload_count(), 0);
        assert_eq!(summary.thumb_payload_count(), 3);
        assert_eq!(summary.first_instruction_address(), Some(0x0800_9000));
        assert_eq!(summary.last_instruction_address(), Some(0x0800_9004));
        assert_eq!(summary.first_page_index(), Some(page_index));
        assert_eq!(summary.last_page_index(), Some(page_index));
    }

    #[test]
    fn static_prepared_payload_import_records_control_entries_as_image_entries() {
        let instruction_address = 0x0800_9010u32;
        let exit_contract = EffectGraphPreparedExitContract::unconditional_branch(u64::from(instruction_address), 0xE001, 0x0800_9020);
        let control_payload = GbaMachineArm7tdmiPreparedControlPayloadImport::new(GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
            instruction_address,
            ArmExecutionMode::Thumb,
            1,
            exit_contract,
        ));
        let mut payload_imports_builder = GbaMachineArm7tdmiPreparedPayloadImportBuilder::with_capacity(0, 0, 1);
        payload_imports_builder.push_control_payload_import(control_payload);
        let (page_index, _) = prepared_register_entry_page_slot(instruction_address, ArmExecutionMode::Thumb).expect("test address should be page-backed");
        let payload_imports = payload_imports_builder
            .finish_ordered_shard_if_non_empty(GbaMachineArm7tdmiPreparedPayloadImportShardLayout::Page {
                execution_mode: ArmExecutionMode::Thumb,
                page_index,
            })
            .expect("control-only shard should finish");

        let summary = payload_imports.summary();
        assert_eq!(summary.run_count(), 1);
        assert_eq!(summary.control_payload_count(), 1);
        assert_eq!(summary.thumb_payload_count(), 1);

        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        assert!(!table.has_static_prepared_entries());
        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
        assert!(table.has_static_prepared_entries());
        let execution_block_handle = table.static_run_handle(instruction_address, ArmExecutionMode::Thumb);
        let control_execution_payload_handle = ArenaHandle::new(7, 103);
        table.record_static_prepared_control_execution_payload_handle(execution_block_handle, control_execution_payload_handle);

        let span = table.static_prepared_execution_block_span(instruction_address, ArmExecutionMode::Thumb, 1);
        assert!(!span.is_empty());
        let member = span.member_at_offset(0);
        assert_eq!(member.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::Control);
        assert_eq!(member.op_count(), 1);
        assert_eq!(member.descriptor_instruction_count(), 1);
        assert_eq!(member.exit_contract(), exit_contract);
        assert_eq!(member.prepared_control_execution_payload_handle(), control_execution_payload_handle);
        assert_eq!(span.descriptor().backend_mix(), GbaMachineArm7tdmiPreparedExecutionBlockSpanBackendMix::Control);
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
    fn static_prepared_payload_import_can_update_existing_page_backed_payloads_without_scratch_staging() {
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
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
        let register_payload_arena_len = table.static_prepared.prepared_register_payload_arena.len();
        let memory_payload_arena_len = table.static_prepared.prepared_memory_payload_arena.len();

        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);

        assert_eq!(table.static_prepared.prepared_register_payload_arena.len(), register_payload_arena_len);
        assert_eq!(table.static_prepared.prepared_memory_payload_arena.len(), memory_payload_arena_len);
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
        table.import_static_prepared_payload_batch_group_after_capacity_reserve(payload_import_batch_group);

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
    fn static_prepared_payload_import_keeps_selected_direct_payload_when_later_import_loses_selection() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0800_0000;
        let selected_direct_memory_payload =
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(2, 1, test_prepared_register_payload(1), false);
        let losing_direct_memory_payload = GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::new_with_opcode_direct_requirement(
            1,
            1,
            GbaMachineArm7tdmiPreparedRegisterEffectPayload::default(),
            false,
        );
        let selected_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                instruction_address,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                2,
            ),
            selected_direct_memory_payload,
        );
        let losing_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                instruction_address,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                1,
            ),
            losing_direct_memory_payload,
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![selected_payload_import, losing_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);

        let execution_block = table.static_runs(instruction_address, ArmExecutionMode::Thumb);
        assert_eq!(
            execution_block.prepared_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        );
        assert_eq!(execution_block.prepared_memory_entry().op_count(), 2);
        assert_eq!(
            table
                .prepared_direct_memory_effect_payload(instruction_address, ArmExecutionMode::Thumb)
                .op_count(),
            2
        );
    }

    #[test]
    fn static_prepared_control_import_does_not_poison_memory_entry_exit_contract() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0800_0000;
        let memory_layout = EffectGraphMemoryEffectLayout::direct_read(2, 0, 4, 0);
        let memory_entry_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            instruction_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            memory_layout,
        );
        let memory_exit_contract = memory_entry_import.exit_contract();
        let control_exit_contract =
            EffectGraphPreparedExitContract::unconditional_branch(u64::from(instruction_address), 0xE7FE, u64::from(instruction_address));
        let control_entry_import =
            GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(instruction_address, ArmExecutionMode::Thumb, 1, control_exit_contract);
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::from_payload_import_vectors(
            Vec::new(),
            vec![GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new(
                memory_entry_import,
                GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
            )],
            vec![GbaMachineArm7tdmiPreparedControlPayloadImport::new(
                control_entry_import,
            )],
        );

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);
        let execution_block = table.static_runs(instruction_address, ArmExecutionMode::Thumb);

        assert_eq!(
            execution_block.prepared_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        );
        assert!(execution_block.has_prepared_control_entry());
        assert_eq!(execution_block.prepared_static_entry_op_count(), 2);
        assert_eq!(execution_block.prepared_static_entry_exit_contract(), memory_exit_contract);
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
            staged_direct_import
                .payload_import
                .entry_import()
                .execution_mode(),
            staged_direct_import.execution_block_handle(),
            staged_direct_import.selected_memory_entry(),
            staged_direct_import.selected_memory_effect_layout(),
            staged_direct_import.selected_exit_contract(),
            staged_direct_import.direct_memory_payload_handle(),
            staged_direct_import.memory_payload_handle(),
            staged_direct_import.bulk_memory_plan_handle(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            staged_copy_import
                .payload_import
                .entry_import()
                .execution_mode(),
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
    fn static_prepared_payload_import_uses_carried_bulk_plan_handle() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        let instruction_address = 0x0800_0000;
        let bulk_memory_plan_handle = ArenaHandle::new(5, 7);
        let dense_payload_import = GbaMachineArm7tdmiPreparedBlockMemoryPayloadImport::new_with_bulk_memory_plan_handle(
            GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_dense_memory(instruction_address, ArmExecutionMode::Thumb, 4),
            GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
            bulk_memory_plan_handle,
        );
        let payload_imports = GbaMachineArm7tdmiPreparedPayloadImports::new(Vec::new(), vec![dense_payload_import]);

        table.reserve_static_prepared_payload_import_capacity(&payload_imports);
        table.import_static_prepared_payloads_after_capacity_reserve(&payload_imports);

        let execution_block_handle = table.static_run_handle(instruction_address, ArmExecutionMode::Thumb);
        let execution_block = table.execution_block(execution_block_handle);
        assert_eq!(
            execution_block.prepared_memory_entry().kind(),
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory
        );
        assert_eq!(execution_block.prepared_bulk_memory_plan_handle(), bulk_memory_plan_handle);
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
            staged_dense_import
                .payload_import
                .entry_import()
                .execution_mode(),
            staged_dense_import.execution_block_handle(),
            staged_dense_import.selected_memory_entry(),
            staged_dense_import.selected_memory_effect_layout(),
            staged_dense_import.selected_exit_contract(),
            staged_dense_import.direct_memory_payload_handle(),
            staged_dense_import.memory_payload_handle(),
            staged_dense_import.bulk_memory_plan_handle(),
        );
        table.attach_static_prepared_block_memory_payload_entry(
            staged_block_import
                .payload_import
                .entry_import()
                .execution_mode(),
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
    fn static_prepared_register_import_page_vector_reserve_materializes_run_pages_without_payload_pages() {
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
        assert!(table.arm_static_run_pages[0].is_none());
        assert!(table.arm_static_run_pages[1].is_some());
        assert!(table.thumb_static_run_pages[..3].iter().all(Option::is_none));
        assert!(table.thumb_static_run_pages[3].is_some());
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
    fn static_prepared_block_memory_import_page_vector_reserve_materializes_run_pages_without_payload_pages() {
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
        assert!(table.arm_static_run_pages[..2].iter().all(Option::is_none));
        assert!(table.arm_static_run_pages[2].is_some());
        assert!(table.thumb_static_run_pages[..4].iter().all(Option::is_none));
        assert!(table.thumb_static_run_pages[4].is_some());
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
