use common_types::{Arena, ArenaHandle};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::EffectGraphBulkMemoryPlan;

use super::arm7tdmi_effect_block::{
    GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT, GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION, GbaMachineArm7tdmiPreparedPageVectorReserve,
    prepared_register_entry_page_slot,
};

type GbaMachineArm7tdmiBulkMemoryPlanHandlePage = Box<[ArenaHandle]>;

fn new_bulk_memory_plan_handle_page() -> GbaMachineArm7tdmiBulkMemoryPlanHandlePage {
    vec![ArenaHandle::dummy(); GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT].into_boxed_slice()
}

fn ensure_bulk_memory_plan_page(
    pages: &mut Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
    page_index: usize,
) {
    if pages.len() <= page_index {
        pages.resize_with(page_index.saturating_add(1), || None);
    }
    if pages[page_index].is_none() {
        pages[page_index] = Some(new_bulk_memory_plan_handle_page());
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct GbaMachineArm7tdmiBulkMemoryPlanKey {
    execution_mode_key: u8,
    instruction_address: u32,
    executable_region_generation: u32,
}

impl GbaMachineArm7tdmiBulkMemoryPlanKey {
    const fn for_static_region(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            execution_mode_key: execution_mode_key(execution_mode),
            instruction_address,
            executable_region_generation: GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiBulkMemoryPlanImport {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    plan: EffectGraphBulkMemoryPlan,
}

impl GbaMachineArm7tdmiBulkMemoryPlanImport {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        plan: EffectGraphBulkMemoryPlan,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            plan,
        }
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn plan(self) -> EffectGraphBulkMemoryPlan {
        self.plan
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiBulkMemoryPlanImportSummary {
    plan_import_count: usize,
    page_reserve: GbaMachineArm7tdmiPreparedPageVectorReserve,
    page_slots: Box<[(ArmExecutionMode, usize)]>,
}

impl GbaMachineArm7tdmiBulkMemoryPlanImportSummary {
    pub fn from_plan_import_batches<'a>(plan_import_batches: impl IntoIterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>) -> Self {
        Self::from_non_empty_plan_import_batches_with_summary(plan_import_batches).1
    }

    pub(crate) fn from_non_empty_plan_import_batches_with_summary<'a>(
        plan_import_batches: impl IntoIterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>
    ) -> (Vec<&'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>, Self) {
        let mut non_empty_plan_import_batches = Vec::new();
        let mut plan_import_count = 0usize;
        let mut page_reserve = GbaMachineArm7tdmiPreparedPageVectorReserve::default();
        let mut page_slots = Vec::new();
        for plan_imports in plan_import_batches {
            if plan_imports.is_empty() {
                continue;
            }
            non_empty_plan_import_batches.push(plan_imports);
            plan_import_count = plan_import_count.saturating_add(plan_imports.len());
            for plan_import in plan_imports.iter().copied() {
                if plan_import.plan().is_noop() {
                    continue;
                }
                let Some((page_index, _)) = prepared_register_entry_page_slot(plan_import.instruction_address(), plan_import.execution_mode()) else {
                    continue;
                };
                page_reserve.observe_page_slot(plan_import.execution_mode(), Some((page_index, 0)));
                page_slots.push((plan_import.execution_mode(), page_index));
            }
        }
        page_slots.sort_unstable_by_key(|(execution_mode, page_index)| (execution_mode_key(*execution_mode), *page_index));
        page_slots.dedup();
        (
            non_empty_plan_import_batches,
            Self {
                plan_import_count,
                page_reserve,
                page_slots: page_slots.into_boxed_slice(),
            },
        )
    }

    pub const fn is_empty(&self) -> bool {
        self.plan_import_count == 0
    }

    pub const fn plan_import_count(&self) -> usize {
        self.plan_import_count
    }
}

#[derive(Debug, Default)]
pub(super) struct GbaMachineArm7tdmiBulkMemoryPlanTable {
    keys: Vec<GbaMachineArm7tdmiBulkMemoryPlanKey>,
    plan_handles: Vec<ArenaHandle>,
    plan_arena: Arena<EffectGraphBulkMemoryPlan>,
    arm_static_plan_pages: Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
    thumb_static_plan_pages: Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
}

impl GbaMachineArm7tdmiBulkMemoryPlanTable {
    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.plan_handles.clear();
        self.plan_arena.reset();
        self.arm_static_plan_pages.clear();
        self.thumb_static_plan_pages.clear();
    }

    pub(super) fn shrink_to_fit(&mut self) {
        self.keys.shrink_to_fit();
        self.plan_handles.shrink_to_fit();
        self.plan_arena.shrink_to_fit();
        self.arm_static_plan_pages.shrink_to_fit();
        self.thumb_static_plan_pages.shrink_to_fit();
    }

    pub(super) fn reserve_static_plan_capacity(
        &mut self,
        additional_plan_count: usize,
    ) {
        self.keys.reserve(additional_plan_count);
        self.plan_handles.reserve(additional_plan_count);
        self.plan_arena.ensure_min_capacity(
            self.plan_handles
                .len()
                .saturating_add(1)
                .max(self.plan_arena.len())
                .saturating_add(additional_plan_count),
        );
    }

    pub(super) fn reserve_static_plan_import_summary_capacity(
        &mut self,
        summary: &GbaMachineArm7tdmiBulkMemoryPlanImportSummary,
    ) {
        summary
            .page_reserve
            .reserve_vecs(&mut self.arm_static_plan_pages, &mut self.thumb_static_plan_pages);
        for (execution_mode, page_index) in summary.page_slots.iter().copied() {
            ensure_bulk_memory_plan_page(self.static_plan_pages_mut(execution_mode), page_index);
        }
    }

    #[cfg(test)]
    pub(super) fn reserve_static_plan_import_page_vector_capacity(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) {
        let summary = GbaMachineArm7tdmiBulkMemoryPlanImportSummary::from_plan_import_batches(std::iter::once(plan_imports));
        self.reserve_static_plan_import_summary_capacity(&summary);
    }

    pub(super) fn record_static_plan(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        plan: EffectGraphBulkMemoryPlan,
    ) {
        if plan.is_noop() {
            return;
        }

        if prepared_register_entry_page_slot(instruction_address, execution_mode).is_some() {
            let plan_handle = match self
                .static_plan_page_handle(instruction_address, execution_mode)
                .filter(|plan_handle| !plan_handle.is_dummy())
            {
                Some(plan_handle) => {
                    *self.plan_arena.get_mut(plan_handle) = plan;
                    plan_handle
                }
                None => self.plan_arena.insert(plan),
            };
            self.record_static_plan_page_handle(instruction_address, execution_mode, plan_handle);
            return;
        }

        let key = GbaMachineArm7tdmiBulkMemoryPlanKey::for_static_region(instruction_address, execution_mode);
        let plan_handle = match self.keys.binary_search(&key) {
            Ok(plan_index) => {
                let plan_handle = self.plan_handles[plan_index];
                *self.plan_arena.get_mut(plan_handle) = plan;
                plan_handle
            }
            Err(plan_index) => {
                let plan_handle = self.plan_arena.insert(plan);
                self.keys.insert(plan_index, key);
                self.plan_handles.insert(plan_index, plan_handle);
                plan_handle
            }
        };
        self.record_static_plan_page_handle(instruction_address, execution_mode, plan_handle);
    }

    pub(super) fn static_plan(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> EffectGraphBulkMemoryPlan {
        *self
            .plan_arena
            .get(self.static_plan_handle(instruction_address, execution_mode))
    }

    pub(super) fn static_plan_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> ArenaHandle {
        if let Some(plan_handle) = self.static_plan_page_handle(instruction_address, execution_mode) {
            return plan_handle;
        }
        let key = GbaMachineArm7tdmiBulkMemoryPlanKey::for_static_region(instruction_address, execution_mode);
        self.keys
            .binary_search(&key)
            .ok()
            .and_then(|plan_index| self.plan_handles.get(plan_index))
            .copied()
            .unwrap_or_default()
    }

    pub(super) fn static_plan_for_handle(
        &self,
        plan_handle: ArenaHandle,
    ) -> EffectGraphBulkMemoryPlan {
        *self.plan_arena.get(plan_handle)
    }

    #[cfg(test)]
    pub(super) fn clear_static_plan_lookup_for_test(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) {
        self.keys.clear();
        self.plan_handles.clear();
        match execution_mode {
            ArmExecutionMode::Arm => self.arm_static_plan_pages.clear(),
            ArmExecutionMode::Thumb => self.thumb_static_plan_pages.clear(),
        }
    }

    pub(super) fn static_plan_page_handle(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<ArenaHandle> {
        let (page_index, slot_index) = prepared_register_entry_page_slot(instruction_address, execution_mode)?;
        self.static_plan_pages(execution_mode)
            .get(page_index)
            .and_then(Option::as_ref)
            .map(|page| page[slot_index])
    }

    fn record_static_plan_page_handle(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        plan_handle: ArenaHandle,
    ) {
        let Some((page_index, slot_index)) = prepared_register_entry_page_slot(instruction_address, execution_mode) else {
            return;
        };
        let pages = self.static_plan_pages_mut(execution_mode);
        ensure_bulk_memory_plan_page(pages, page_index);
        let page = pages[page_index]
            .as_mut()
            .expect("static bulk memory plan page exists after ensure");
        page[slot_index] = plan_handle;
    }

    fn static_plan_pages(
        &self,
        execution_mode: ArmExecutionMode,
    ) -> &[Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>] {
        match execution_mode {
            ArmExecutionMode::Arm => &self.arm_static_plan_pages,
            ArmExecutionMode::Thumb => &self.thumb_static_plan_pages,
        }
    }

    fn static_plan_pages_mut(
        &mut self,
        execution_mode: ArmExecutionMode,
    ) -> &mut Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>> {
        match execution_mode {
            ArmExecutionMode::Arm => &mut self.arm_static_plan_pages,
            ArmExecutionMode::Thumb => &mut self.thumb_static_plan_pages,
        }
    }
}

const fn execution_mode_key(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_common_effect_graph_pipeline::{
        EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };

    #[test]
    fn missing_static_bulk_memory_plan_returns_noop() {
        let table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();

        assert!(
            table
                .static_plan(0x0800_0000, ArmExecutionMode::Thumb)
                .is_noop()
        );
    }

    #[test]
    fn static_bulk_memory_plan_table_records_by_address_and_mode() {
        let mut table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();
        let plan = bulk_fill_plan();

        table.record_static_plan(0x0800_0000, ArmExecutionMode::Thumb, plan);

        assert!(table.keys.is_empty());
        assert!(table.plan_handles.is_empty());
        assert_eq!(table.static_plan(0x0800_0000, ArmExecutionMode::Thumb), plan);
        assert!(table.static_plan(0x0800_0000, ArmExecutionMode::Arm).is_noop());
    }

    #[test]
    fn static_rom_bulk_memory_plans_are_available_from_page_slots_without_sorted_lookup() {
        let mut table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();
        let plan = bulk_fill_plan();

        table.record_static_plan(0x0800_0004, ArmExecutionMode::Thumb, plan);
        table.keys.clear();
        table.plan_handles.clear();

        assert_eq!(table.static_plan(0x0800_0004, ArmExecutionMode::Thumb), plan);
        assert!(
            table
                .static_plan(0x0800_0006, ArmExecutionMode::Thumb)
                .is_noop()
        );
        assert!(table.static_plan(0x0800_0004, ArmExecutionMode::Arm).is_noop());
    }

    #[test]
    fn static_bulk_memory_plan_import_page_vector_reserve_materializes_import_pages() {
        let mut table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();
        let plan = bulk_fill_plan();
        let imports = [
            GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_1000, ArmExecutionMode::Arm, plan),
            GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_3000, ArmExecutionMode::Thumb, plan),
            GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_5000, ArmExecutionMode::Thumb, EffectGraphBulkMemoryPlan::default()),
        ];

        table.reserve_static_plan_import_page_vector_capacity(&imports);

        assert_eq!(table.arm_static_plan_pages.len(), 2);
        assert_eq!(table.thumb_static_plan_pages.len(), 4);
        assert!(table.arm_static_plan_pages[0].is_none());
        assert!(table.arm_static_plan_pages[1].is_some());
        assert!(table.thumb_static_plan_pages[..3].iter().all(Option::is_none));
        assert!(table.thumb_static_plan_pages[3].is_some());
    }

    #[test]
    fn static_bulk_memory_plan_table_reserves_after_page_backed_arena_entries() {
        let mut table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();
        let plan = bulk_fill_plan();
        for payload_offset_index in 0..15u32 {
            table.record_static_plan(0x0800_0000 + payload_offset_index * 2, ArmExecutionMode::Thumb, plan);
        }

        let plan_arena_len = table.plan_arena.len();

        table.reserve_static_plan_capacity(8);

        assert!(table.plan_arena.capacity() >= plan_arena_len + 8);
    }

    #[test]
    fn static_bulk_memory_plan_table_shrink_preserves_dummy_and_live_plans() {
        let mut table = GbaMachineArm7tdmiBulkMemoryPlanTable::default();
        let plan = bulk_fill_plan();

        table.reserve_static_plan_capacity(16);
        table.record_static_plan(0x0800_1000, ArmExecutionMode::Thumb, plan);
        table.record_static_plan(0x0200_0000, ArmExecutionMode::Arm, plan);

        assert!(table.plan_arena.capacity() > table.plan_arena.len());
        let reserved_plan_arena_capacity = table.plan_arena.capacity();

        table.shrink_to_fit();

        assert_eq!(table.static_plan(0x0800_1000, ArmExecutionMode::Thumb), plan);
        assert_eq!(table.static_plan(0x0200_0000, ArmExecutionMode::Arm), plan);
        assert!(
            table
                .static_plan(0x0800_2000, ArmExecutionMode::Thumb)
                .is_noop()
        );
        assert!(table.plan_arena.capacity() < reserved_plan_arena_capacity);
    }

    fn bulk_fill_plan() -> EffectGraphBulkMemoryPlan {
        let rom_bytes = [0u8; 16];
        let execution_snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let report = build_effect_graph_audit(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, None, 1, 2, 4, 4),
        ]);
        let bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill effect block");

        *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
    }

    fn memory_write(
        address: u64,
        next_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::MemoryWrite,
            EffectGraphMemoryEffectKind::Write,
            EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
            next_address,
            EffectGraphInstructionEdges::empty(),
        )
    }
}
