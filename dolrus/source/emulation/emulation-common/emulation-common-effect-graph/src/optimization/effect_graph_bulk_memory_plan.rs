use crate::{
    EffectGraphDenseMemoryExecutorContract, EffectGraphDenseMemoryExecutorContracts, EffectGraphDenseMemoryExecutorKind,
    EffectGraphExecutableEffectBlockHandle, EffectGraphSummaryBundle,
};
use common_types::{Arena, ArenaHandle};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphBulkMemoryPlanKind {
    #[default]
    Noop,
    Fill,
    Copy,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryGuardPlan {
    required_register_invariant_mask: u16,
    address_register_mask: u16,
    data_register_mask: u16,
}

impl EffectGraphBulkMemoryGuardPlan {
    const fn from_contract(contract: EffectGraphDenseMemoryExecutorContract) -> Self {
        Self {
            required_register_invariant_mask: contract.required_register_invariant_mask(),
            address_register_mask: optional_register_mask(contract.source_base_register_index())
                | optional_register_mask(contract.destination_base_register_index()),
            data_register_mask: contract.data_register_mask(),
        }
    }

    pub const fn required_register_invariant_mask(self) -> u16 {
        self.required_register_invariant_mask
    }

    pub const fn address_register_mask(self) -> u16 {
        self.address_register_mask
    }

    pub const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub const fn dynamic_register_mask(self) -> u16 {
        self.address_register_mask | self.data_register_mask
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryPlan {
    kind: EffectGraphBulkMemoryPlanKind,
    contract_handle: ArenaHandle,
    effect_block_handle_plus_one: u32,
    guard_plan: EffectGraphBulkMemoryGuardPlan,
    source_base_register_plus_one: u8,
    destination_base_register_plus_one: u8,
    data_register_plus_one: u8,
    access_byte_width: u8,
    transfer_count: u32,
    transfer_byte_count: u64,
    source_start_offset: u32,
    destination_start_offset: u32,
}

impl EffectGraphBulkMemoryPlan {
    pub fn from_contract(
        contract_handle: ArenaHandle,
        contract: EffectGraphDenseMemoryExecutorContract,
    ) -> Option<Self> {
        let kind = match contract.kind() {
            EffectGraphDenseMemoryExecutorKind::Fill => EffectGraphBulkMemoryPlanKind::Fill,
            EffectGraphDenseMemoryExecutorKind::Copy => EffectGraphBulkMemoryPlanKind::Copy,
            EffectGraphDenseMemoryExecutorKind::Noop | EffectGraphDenseMemoryExecutorKind::TableInit | EffectGraphDenseMemoryExecutorKind::BlockMemory => {
                return None;
            }
        };
        let effect_block_handle_plus_one = u32::try_from(contract.effect_block_handle()?.as_usize())
            .ok()?
            .checked_add(1)?;
        let transfer_byte_count = contract.transfer_byte_count();
        if transfer_byte_count == 0 {
            return None;
        }

        Some(Self {
            kind,
            contract_handle,
            effect_block_handle_plus_one,
            guard_plan: EffectGraphBulkMemoryGuardPlan::from_contract(contract),
            source_base_register_plus_one: pack_optional_register_index(contract.source_base_register_index()),
            destination_base_register_plus_one: pack_optional_register_index(contract.destination_base_register_index()),
            data_register_plus_one: pack_optional_register_index(contract.data_register_index()),
            access_byte_width: contract.access_byte_width(),
            transfer_count: contract.transfer_count(),
            transfer_byte_count,
            source_start_offset: contract.source_start_offset(),
            destination_start_offset: contract.destination_start_offset(),
        })
    }

    pub const fn kind(self) -> EffectGraphBulkMemoryPlanKind {
        self.kind
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphBulkMemoryPlanKind::Noop)
    }

    pub const fn contract_handle(self) -> ArenaHandle {
        self.contract_handle
    }

    pub const fn effect_block_handle(self) -> Option<EffectGraphExecutableEffectBlockHandle> {
        if self.effect_block_handle_plus_one == 0 {
            None
        } else {
            Some(EffectGraphExecutableEffectBlockHandle::new(self.effect_block_handle_plus_one - 1))
        }
    }

    pub const fn guard_plan(self) -> EffectGraphBulkMemoryGuardPlan {
        self.guard_plan
    }

    pub const fn source_base_register_index(self) -> Option<u8> {
        unpack_optional_register_index(self.source_base_register_plus_one)
    }

    pub const fn destination_base_register_index(self) -> Option<u8> {
        unpack_optional_register_index(self.destination_base_register_plus_one)
    }

    pub const fn data_register_index(self) -> Option<u8> {
        unpack_optional_register_index(self.data_register_plus_one)
    }

    pub const fn access_byte_width(self) -> u8 {
        self.access_byte_width
    }

    pub const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub const fn source_start_offset(self) -> u32 {
        self.source_start_offset
    }

    pub const fn destination_start_offset(self) -> u32 {
        self.destination_start_offset
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryPlans {
    plans: Arena<EffectGraphBulkMemoryPlan>,
    plan_handles_by_effect_block_index: Vec<ArenaHandle>,
}

impl EffectGraphBulkMemoryPlans {
    pub fn from_bundle_and_contracts(
        bundle: &EffectGraphSummaryBundle,
        contracts: &EffectGraphDenseMemoryExecutorContracts,
    ) -> Self {
        let mut plans = Arena::new();
        plans.ensure_min_capacity(bundle.executable_effect_blocks().len().saturating_add(1));
        let mut plan_handles_by_effect_block_index = Vec::with_capacity(bundle.executable_effect_blocks().len());

        for (effect_block_index, _effect_block) in bundle.executable_effect_blocks().iter().enumerate() {
            let plan_handle = u32::try_from(effect_block_index)
                .ok()
                .map(EffectGraphExecutableEffectBlockHandle::new)
                .map(|effect_block_handle| contracts.contract_handle_for_effect_block(effect_block_handle))
                .and_then(|contract_handle| {
                    EffectGraphBulkMemoryPlan::from_contract(contract_handle, *contracts.contract(contract_handle)).map(|plan| plans.insert(plan))
                })
                .unwrap_or_default();
            plan_handles_by_effect_block_index.push(plan_handle);
        }

        Self {
            plans,
            plan_handles_by_effect_block_index,
        }
    }

    pub fn plan(
        &self,
        handle: ArenaHandle,
    ) -> &EffectGraphBulkMemoryPlan {
        self.plans.get(handle)
    }

    pub fn plan_handle_for_effect_block(
        &self,
        effect_block_handle: EffectGraphExecutableEffectBlockHandle,
    ) -> ArenaHandle {
        self.plan_handles_by_effect_block_index
            .get(effect_block_handle.as_usize())
            .copied()
            .unwrap_or_default()
    }

    pub fn plan_count(&self) -> usize {
        self.plan_handles_by_effect_block_index
            .iter()
            .filter(|handle| !handle.is_dummy())
            .count()
    }
}

const fn optional_register_mask(register_index: Option<u8>) -> u16 {
    match register_index {
        Some(register_index) if register_index < 16 => 1u16 << register_index,
        _ => 0,
    }
}

const fn pack_optional_register_index(register_index: Option<u8>) -> u8 {
    match register_index {
        Some(register_index) => register_index.saturating_add(1),
        None => 0,
    }
}

const fn unpack_optional_register_index(register_index_plus_one: u8) -> Option<u8> {
    if register_index_plus_one == 0 {
        None
    } else {
        Some(register_index_plus_one - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans};
    use crate::{
        EffectGraphDenseMemoryExecutorContracts, EffectGraphEdge, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };
    use common_types::ArenaHandle;

    #[test]
    fn zero_handle_returns_noop_bulk_memory_plan() {
        let plans = EffectGraphBulkMemoryPlans::default();

        assert!(plans.plan(ArenaHandle::default()).is_noop());
        assert_eq!(plans.plan(ArenaHandle::default()).kind(), EffectGraphBulkMemoryPlanKind::Noop);
    }

    #[test]
    fn dense_fill_contract_builds_bulk_fill_plan() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, None, 1, 2, 4, 4),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let plan = *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle));

        assert_eq!(plans.plan_count(), 1);
        assert_eq!(plan.kind(), EffectGraphBulkMemoryPlanKind::Fill);
        assert_eq!(plan.effect_block_handle(), Some(effect_block_handle));
        assert_eq!(plan.destination_base_register_index(), Some(1));
        assert_eq!(plan.data_register_index(), Some(2));
        assert_eq!(plan.access_byte_width(), 4);
        assert_eq!(plan.transfer_count(), 2);
        assert_eq!(plan.transfer_byte_count(), 8);
        assert_eq!(plan.destination_start_offset(), 0);
        assert_eq!(plan.guard_plan().address_register_mask(), 1u16 << 1);
        assert_eq!(plan.guard_plan().data_register_mask(), 1u16 << 2);
        assert_eq!(plan.guard_plan().dynamic_register_mask(), (1u16 << 1) | (1u16 << 2));
    }

    #[test]
    fn dense_copy_contract_builds_bulk_copy_plan() {
        let bundle = bundle_from_instructions(vec![
            memory_read(0x0800_0000, Some(0x0800_0002), 1, 3, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 2, 3, 4, 0),
            memory_read(0x0800_0004, Some(0x0800_0006), 1, 3, 4, 4),
            memory_write(0x0800_0006, None, 2, 3, 4, 4),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("copy effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let plan = *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle));

        assert_eq!(plan.kind(), EffectGraphBulkMemoryPlanKind::Copy);
        assert_eq!(plan.source_base_register_index(), Some(1));
        assert_eq!(plan.destination_base_register_index(), Some(2));
        assert_eq!(plan.data_register_index(), Some(3));
        assert_eq!(plan.source_start_offset(), 0);
        assert_eq!(plan.destination_start_offset(), 0);
        assert_eq!(plan.guard_plan().address_register_mask(), (1u16 << 1) | (1u16 << 2));
        assert_eq!(plan.guard_plan().data_register_mask(), 1u16 << 3);
    }

    #[test]
    fn table_init_contract_does_not_build_bulk_plan_yet() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, None, 1, 3, 4, 4),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("table-init effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);

        assert_eq!(contracts.contract_count(), 1);
        assert_eq!(plans.plan_count(), 0);
        assert!(
            plans
                .plan(plans.plan_handle_for_effect_block(effect_block_handle))
                .is_noop()
        );
    }

    fn bundle_from_instructions(instructions: Vec<EffectGraphInstructionFacts>) -> crate::EffectGraphSummaryBundle {
        let bytes = [0u8; 16];
        let snapshot = crate::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(instructions);

        build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1)
    }

    fn memory_read(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        memory_access(
            address,
            fallthrough_address,
            EffectGraphInstructionClass::MemoryRead,
            EffectGraphMemoryEffectKind::Read,
            base_register_index,
            data_register_index,
            access_byte_width,
            immediate_offset,
        )
    }

    fn memory_write(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        memory_access(
            address,
            fallthrough_address,
            EffectGraphInstructionClass::MemoryWrite,
            EffectGraphMemoryEffectKind::Write,
            base_register_index,
            data_register_index,
            access_byte_width,
            immediate_offset,
        )
    }

    fn memory_access(
        address: u64,
        fallthrough_address: Option<u64>,
        class: EffectGraphInstructionClass,
        memory_effect_kind: EffectGraphMemoryEffectKind,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            class,
            memory_effect_kind,
            EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
            fallthrough_address,
            EffectGraphInstructionEdges::empty(),
        )
    }

    #[allow(dead_code)]
    fn register_only_return(address: u64) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::Return,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
        )
    }
}
