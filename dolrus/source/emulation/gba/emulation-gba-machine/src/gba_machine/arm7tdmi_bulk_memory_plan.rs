use common_types::{Arena, ArenaHandle};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::EffectGraphBulkMemoryPlan;

use super::arm7tdmi_effect_block::{
    GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT, GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION, prepared_register_entry_page_slot,
};

type GbaMachineArm7tdmiBulkMemoryPlanHandlePage = Box<[ArenaHandle; GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiBulkMemoryPlanPageVectorReserve {
    arm_page_count: usize,
    thumb_page_count: usize,
}

impl GbaMachineArm7tdmiBulkMemoryPlanPageVectorReserve {
    fn observe_import(
        &mut self,
        plan_import: GbaMachineArm7tdmiBulkMemoryPlanImport,
    ) {
        if plan_import.plan().is_noop() {
            return;
        }
        let Some((page_index, _)) = prepared_register_entry_page_slot(plan_import.instruction_address(), plan_import.execution_mode()) else {
            return;
        };
        let page_count = page_index.saturating_add(1);
        match plan_import.execution_mode() {
            ArmExecutionMode::Arm => self.arm_page_count = self.arm_page_count.max(page_count),
            ArmExecutionMode::Thumb => self.thumb_page_count = self.thumb_page_count.max(page_count),
        }
    }

    fn reserve_vecs(
        self,
        arm_pages: &mut Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
        thumb_pages: &mut Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
    ) {
        reserve_static_bulk_memory_plan_page_vec_len(arm_pages, self.arm_page_count);
        reserve_static_bulk_memory_plan_page_vec_len(thumb_pages, self.thumb_page_count);
    }
}

fn reserve_static_bulk_memory_plan_page_vec_len(
    pages: &mut Vec<Option<GbaMachineArm7tdmiBulkMemoryPlanHandlePage>>,
    page_count: usize,
) {
    if pages.len() < page_count {
        pages.resize_with(page_count, || None);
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

    pub(super) fn reserve_static_plan_capacity(
        &mut self,
        additional_plan_count: usize,
    ) {
        self.keys.reserve(additional_plan_count);
        self.plan_handles.reserve(additional_plan_count);
        self.plan_arena.ensure_min_capacity(
            self.plan_handles
                .len()
                .saturating_add(additional_plan_count)
                .saturating_add(1),
        );
    }

    pub(super) fn reserve_static_plan_import_page_vector_capacity(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) {
        let mut page_reserve = GbaMachineArm7tdmiBulkMemoryPlanPageVectorReserve::default();
        for plan_import in plan_imports.iter().copied() {
            page_reserve.observe_import(plan_import);
        }
        page_reserve.reserve_vecs(&mut self.arm_static_plan_pages, &mut self.thumb_static_plan_pages);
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
        if let Some(plan_handle) = self.static_plan_page_handle(instruction_address, execution_mode) {
            return *self.plan_arena.get(plan_handle);
        }

        let key = GbaMachineArm7tdmiBulkMemoryPlanKey::for_static_region(instruction_address, execution_mode);
        self.keys
            .binary_search(&key)
            .ok()
            .and_then(|plan_index| self.plan_handles.get(plan_index))
            .map(|plan_handle| *self.plan_arena.get(*plan_handle))
            .unwrap_or_default()
    }

    fn static_plan_page_handle(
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
        if pages.len() <= page_index {
            pages.resize_with(page_index.saturating_add(1), || None);
        }
        let page = pages[page_index].get_or_insert_with(|| Box::new([ArenaHandle::dummy(); GBA_ARM7TDMI_PREPARED_REGISTER_ENTRY_PAGE_SLOT_COUNT]));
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
    fn static_bulk_memory_plan_import_page_vector_reserve_sizes_lookup_vectors_without_materializing_pages() {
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
        assert!(table.arm_static_plan_pages.iter().all(Option::is_none));
        assert!(table.thumb_static_plan_pages.iter().all(Option::is_none));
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
