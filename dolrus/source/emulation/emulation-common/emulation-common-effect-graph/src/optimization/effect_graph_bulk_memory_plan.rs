use crate::{
    EffectGraphDenseMemoryExecutorContract, EffectGraphDenseMemoryExecutorContracts, EffectGraphDenseMemoryExecutorKind, EffectGraphEffectBarrierKind,
    EffectGraphEffectFootprint, EffectGraphExecutableEffectBlockHandle, EffectGraphPreparedVectorLanePlan, EffectGraphSummaryBundle,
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
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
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
        let vector_lane_plan = prepared_vector_lane_plan_from_contract(kind, contract);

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
            vector_lane_plan,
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

    pub const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub fn runtime_footprints(
        self,
        source_start_address: Option<u64>,
        destination_start_address: Option<u64>,
    ) -> EffectGraphBulkMemoryPlanFootprints {
        if self.is_noop() {
            return EffectGraphBulkMemoryPlanFootprints::default();
        }
        let register_guard_footprint = EffectGraphEffectFootprint::register_read(u64::from(self.guard_plan.dynamic_register_mask()));
        match self.kind {
            EffectGraphBulkMemoryPlanKind::Fill => {
                let Some(destination_start_address) = destination_start_address else {
                    return EffectGraphBulkMemoryPlanFootprints::with_barrier(register_guard_footprint, EffectGraphEffectBarrierKind::UnknownAlias);
                };
                EffectGraphBulkMemoryPlanFootprints::new(
                    register_guard_footprint,
                    EffectGraphEffectFootprint::default(),
                    EffectGraphEffectFootprint::memory_write(destination_start_address, self.transfer_byte_count),
                    EffectGraphEffectFootprint::default(),
                )
            }
            EffectGraphBulkMemoryPlanKind::Copy => {
                let Some(source_start_address) = source_start_address else {
                    return EffectGraphBulkMemoryPlanFootprints::with_barrier(register_guard_footprint, EffectGraphEffectBarrierKind::UnknownAlias);
                };
                let Some(destination_start_address) = destination_start_address else {
                    return EffectGraphBulkMemoryPlanFootprints::with_barrier(register_guard_footprint, EffectGraphEffectBarrierKind::UnknownAlias);
                };
                EffectGraphBulkMemoryPlanFootprints::new(
                    register_guard_footprint,
                    EffectGraphEffectFootprint::memory_read(source_start_address, self.transfer_byte_count),
                    EffectGraphEffectFootprint::memory_write(destination_start_address, self.transfer_byte_count),
                    EffectGraphEffectFootprint::default(),
                )
            }
            EffectGraphBulkMemoryPlanKind::Noop => EffectGraphBulkMemoryPlanFootprints::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryPlanFootprints {
    register_guard_footprint: EffectGraphEffectFootprint,
    source_footprint: EffectGraphEffectFootprint,
    destination_footprint: EffectGraphEffectFootprint,
    barrier_footprint: EffectGraphEffectFootprint,
}

impl EffectGraphBulkMemoryPlanFootprints {
    const fn new(
        register_guard_footprint: EffectGraphEffectFootprint,
        source_footprint: EffectGraphEffectFootprint,
        destination_footprint: EffectGraphEffectFootprint,
        barrier_footprint: EffectGraphEffectFootprint,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint,
            destination_footprint,
            barrier_footprint,
        }
    }

    const fn with_barrier(
        register_guard_footprint: EffectGraphEffectFootprint,
        barrier_kind: EffectGraphEffectBarrierKind,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint: EffectGraphEffectFootprint::noop(),
            destination_footprint: EffectGraphEffectFootprint::noop(),
            barrier_footprint: EffectGraphEffectFootprint::barrier(barrier_kind),
        }
    }

    pub const fn register_guard_footprint(self) -> EffectGraphEffectFootprint {
        self.register_guard_footprint
    }

    pub const fn source_footprint(self) -> EffectGraphEffectFootprint {
        self.source_footprint
    }

    pub const fn destination_footprint(self) -> EffectGraphEffectFootprint {
        self.destination_footprint
    }

    pub const fn barrier_footprint(self) -> EffectGraphEffectFootprint {
        self.barrier_footprint
    }

    pub const fn has_barrier(self) -> bool {
        self.barrier_footprint.is_barrier()
    }

    pub const fn is_noop(self) -> bool {
        self.register_guard_footprint.is_noop() && self.source_footprint.is_noop() && self.destination_footprint.is_noop() && self.barrier_footprint.is_noop()
    }

    pub const fn footprints(self) -> [EffectGraphEffectFootprint; 4] {
        [
            self.register_guard_footprint,
            self.source_footprint,
            self.destination_footprint,
            self.barrier_footprint,
        ]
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

fn prepared_vector_lane_plan_from_contract(
    kind: EffectGraphBulkMemoryPlanKind,
    contract: EffectGraphDenseMemoryExecutorContract,
) -> EffectGraphPreparedVectorLanePlan {
    let Some(lane_byte_width) = preferred_vector_lane_byte_width(contract.transfer_byte_count()) else {
        return EffectGraphPreparedVectorLanePlan::default();
    };
    match kind {
        EffectGraphBulkMemoryPlanKind::Fill => EffectGraphPreparedVectorLanePlan::fill(contract.transfer_byte_count(), lane_byte_width, lane_byte_width),
        EffectGraphBulkMemoryPlanKind::Copy => EffectGraphPreparedVectorLanePlan::copy(
            contract.transfer_byte_count(),
            lane_byte_width,
            lane_byte_width,
            lane_byte_width,
            copy_contract_has_static_overlap_safety(contract),
        ),
        EffectGraphBulkMemoryPlanKind::Noop => EffectGraphPreparedVectorLanePlan::default(),
    }
}

const fn preferred_vector_lane_byte_width(transfer_byte_count: u64) -> Option<u8> {
    if transfer_byte_count >= 64 {
        Some(64)
    } else if transfer_byte_count >= 32 {
        Some(32)
    } else if transfer_byte_count >= 16 {
        Some(16)
    } else {
        None
    }
}

fn copy_contract_has_static_overlap_safety(contract: EffectGraphDenseMemoryExecutorContract) -> bool {
    if contract.source_base_register_index() != contract.destination_base_register_index() {
        return false;
    }
    let source_start_offset = u64::from(contract.source_start_offset());
    let destination_start_offset = u64::from(contract.destination_start_offset());
    if source_start_offset == destination_start_offset {
        return true;
    }
    let transfer_byte_count = contract.transfer_byte_count();
    let source_end_exclusive = source_start_offset.saturating_add(transfer_byte_count);
    let destination_end_exclusive = destination_start_offset.saturating_add(transfer_byte_count);
    source_end_exclusive <= destination_start_offset || destination_end_exclusive <= source_start_offset
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphBulkMemoryPlanKind, EffectGraphBulkMemoryPlans};
    use crate::{
        EffectGraphDenseMemoryExecutorContracts, EffectGraphEdge, EffectGraphEffectFootprintCompositionDecision,
        EffectGraphEffectFootprintCompositionDecisionKind, EffectGraphEffectFootprintDomain, EffectGraphExecutableRegion,
        EffectGraphExecutableRegionMutability, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts,
        EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion, EffectGraphPreparedVectorLaneKind, EffectInstructionSet,
        build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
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
        assert!(plan.vector_lane_plan().is_noop());
        assert_eq!(plan.guard_plan().address_register_mask(), 1u16 << 1);
        assert_eq!(plan.guard_plan().data_register_mask(), 1u16 << 2);
        assert_eq!(plan.guard_plan().dynamic_register_mask(), (1u16 << 1) | (1u16 << 2));
    }

    #[test]
    fn dense_fill_runtime_footprints_record_register_reads_and_destination_write() {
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
        let footprints = plan.runtime_footprints(None, Some(0x0200_0040));

        assert_eq!(footprints.register_guard_footprint().domain(), EffectGraphEffectFootprintDomain::CpuRegister);
        assert_eq!(footprints.register_guard_footprint().identity(), (1u64 << 1) | (1u64 << 2));
        assert!(footprints.source_footprint().is_noop());
        assert_eq!(footprints.destination_footprint().domain(), EffectGraphEffectFootprintDomain::Memory);
        assert_eq!(footprints.destination_footprint().start(), 0x0200_0040);
        assert_eq!(footprints.destination_footprint().byte_count(), 8);
        assert!(!footprints.has_barrier());
        assert!(!footprints.is_noop());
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
        assert!(plan.vector_lane_plan().is_noop());
        assert_eq!(plan.guard_plan().address_register_mask(), (1u16 << 1) | (1u16 << 2));
        assert_eq!(plan.guard_plan().data_register_mask(), 1u16 << 3);
    }

    #[test]
    fn dense_copy_runtime_footprints_expose_memory_read_write_conflicts() {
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
        let disjoint_footprints = plan.runtime_footprints(Some(0x0200_0040), Some(0x0300_0040));
        let overlapping_footprints = plan.runtime_footprints(Some(0x0200_0040), Some(0x0200_0044));

        assert!(
            !disjoint_footprints
                .source_footprint()
                .conflicts_with(disjoint_footprints.destination_footprint())
        );
        assert!(
            overlapping_footprints
                .source_footprint()
                .conflicts_with(overlapping_footprints.destination_footprint())
        );
    }

    #[test]
    fn dense_copy_runtime_footprints_feed_common_composition_decisions() {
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
        let disjoint_left_footprints = plan.runtime_footprints(Some(0x0200_0000), Some(0x0300_0000));
        let disjoint_right_footprints = plan.runtime_footprints(Some(0x0200_0100), Some(0x0300_0100));
        let overlapping_right_footprints = plan.runtime_footprints(Some(0x0200_0100), Some(0x0300_0004));

        let disjoint_decision =
            EffectGraphEffectFootprintCompositionDecision::between(&disjoint_left_footprints.footprints(), &disjoint_right_footprints.footprints());
        let overlapping_decision =
            EffectGraphEffectFootprintCompositionDecision::between(&disjoint_left_footprints.footprints(), &overlapping_right_footprints.footprints());

        assert_eq!(disjoint_decision.kind(), EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate);
        assert_eq!(
            overlapping_decision.kind(),
            EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency
        );
    }

    #[test]
    fn dense_fill_contract_builds_vector_lane_plan_for_wide_transfer() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 1, 2, 4, 4),
            memory_write(0x0800_0004, Some(0x0800_0006), 1, 2, 4, 8),
            memory_write(0x0800_0006, None, 1, 2, 4, 12),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let plan = *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle));
        let vector_lane_plan = plan.vector_lane_plan();

        assert_eq!(plan.transfer_byte_count(), 16);
        assert_eq!(vector_lane_plan.kind(), EffectGraphPreparedVectorLaneKind::Fill);
        assert_eq!(vector_lane_plan.lane_byte_width(), 16);
        assert_eq!(vector_lane_plan.full_lane_count(), 1);
        assert_eq!(vector_lane_plan.tail_byte_count(), 0);
        assert_eq!(vector_lane_plan.required_source_alignment(), 0);
        assert_eq!(vector_lane_plan.required_destination_alignment(), 16);
        assert!(vector_lane_plan.overlap_safe());
    }

    #[test]
    fn dense_copy_contract_builds_vector_lane_plan_with_static_overlap_safety() {
        let bundle = bundle_from_instructions(vec![
            memory_read(0x0800_0000, Some(0x0800_0002), 1, 3, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 1, 3, 4, 16),
            memory_read(0x0800_0004, Some(0x0800_0006), 1, 3, 4, 4),
            memory_write(0x0800_0006, Some(0x0800_0008), 1, 3, 4, 20),
            memory_read(0x0800_0008, Some(0x0800_000A), 1, 3, 4, 8),
            memory_write(0x0800_000A, Some(0x0800_000C), 1, 3, 4, 24),
            memory_read(0x0800_000C, Some(0x0800_000E), 1, 3, 4, 12),
            memory_write(0x0800_000E, None, 1, 3, 4, 28),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("copy effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let plan = *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle));
        let vector_lane_plan = plan.vector_lane_plan();

        assert_eq!(plan.kind(), EffectGraphBulkMemoryPlanKind::Copy);
        assert_eq!(plan.transfer_byte_count(), 16);
        assert_eq!(vector_lane_plan.kind(), EffectGraphPreparedVectorLaneKind::Copy);
        assert_eq!(vector_lane_plan.lane_byte_width(), 16);
        assert_eq!(vector_lane_plan.required_source_alignment(), 16);
        assert_eq!(vector_lane_plan.required_destination_alignment(), 16);
        assert!(vector_lane_plan.overlap_safe());
    }

    #[test]
    fn dense_copy_vector_lane_plan_keeps_unproven_overlap_visible() {
        let bundle = bundle_from_instructions(vec![
            memory_read(0x0800_0000, Some(0x0800_0002), 1, 3, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 2, 3, 4, 0),
            memory_read(0x0800_0004, Some(0x0800_0006), 1, 3, 4, 4),
            memory_write(0x0800_0006, Some(0x0800_0008), 2, 3, 4, 4),
            memory_read(0x0800_0008, Some(0x0800_000A), 1, 3, 4, 8),
            memory_write(0x0800_000A, Some(0x0800_000C), 2, 3, 4, 8),
            memory_read(0x0800_000C, Some(0x0800_000E), 1, 3, 4, 12),
            memory_write(0x0800_000E, None, 2, 3, 4, 12),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("copy effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let vector_lane_plan = plans
            .plan(plans.plan_handle_for_effect_block(effect_block_handle))
            .vector_lane_plan();

        assert_eq!(vector_lane_plan.kind(), EffectGraphPreparedVectorLaneKind::Copy);
        assert!(!vector_lane_plan.overlap_safe());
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
