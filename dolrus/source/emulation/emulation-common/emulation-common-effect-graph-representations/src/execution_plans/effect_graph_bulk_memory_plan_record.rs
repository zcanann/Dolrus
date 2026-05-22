use crate::{
    EffectGraphBulkMemoryGuardPlan, EffectGraphBulkMemoryPlanFootprints, EffectGraphDenseMemoryExecutorContract, EffectGraphDenseMemoryExecutorKind,
    EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphExecutableEffectBlockHandle, EffectGraphMemoryEffectLayout,
    EffectGraphPreparedVectorLanePlan,
};
use common_types::ArenaHandle;

use super::effect_graph_optional_register::{pack_optional_register_index, unpack_optional_register_index};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphBulkMemoryPlanKind {
    #[default]
    Noop,
    Fill,
    Copy,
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

    pub fn from_dense_memory_layout(memory_effect_layout: EffectGraphMemoryEffectLayout) -> Option<Self> {
        if !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_byte_count() == 0
            || !matches!(memory_effect_layout.access_byte_width(), 1 | 2 | 4)
        {
            return None;
        }

        let kind = if memory_effect_layout.is_read_effect() && memory_effect_layout.is_write_effect() {
            memory_effect_layout.source_base_register_index()?;
            memory_effect_layout.destination_base_register_index()?;
            memory_effect_layout.data_register_index()?;
            EffectGraphBulkMemoryPlanKind::Copy
        } else if memory_effect_layout.is_write_effect() && !memory_effect_layout.is_read_effect() {
            memory_effect_layout.destination_base_register_index()?;
            memory_effect_layout.data_register_index()?;
            EffectGraphBulkMemoryPlanKind::Fill
        } else {
            return None;
        };
        let transfer_byte_count = memory_effect_layout.transfer_byte_count();
        let vector_lane_plan = prepared_vector_lane_plan_from_memory_effect_layout(kind, memory_effect_layout);

        Some(Self {
            kind,
            contract_handle: ArenaHandle::dummy(),
            effect_block_handle_plus_one: 0,
            guard_plan: EffectGraphBulkMemoryGuardPlan::from_memory_effect_layout(memory_effect_layout, 0),
            source_base_register_plus_one: pack_optional_register_index(memory_effect_layout.source_base_register_index()),
            destination_base_register_plus_one: pack_optional_register_index(memory_effect_layout.destination_base_register_index()),
            data_register_plus_one: pack_optional_register_index(memory_effect_layout.data_register_index()),
            access_byte_width: memory_effect_layout.access_byte_width(),
            transfer_count: memory_effect_layout.transfer_count(),
            transfer_byte_count,
            source_start_offset: memory_effect_layout.source_start_offset(),
            destination_start_offset: memory_effect_layout.destination_start_offset(),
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

fn prepared_vector_lane_plan_from_contract(
    kind: EffectGraphBulkMemoryPlanKind,
    contract: EffectGraphDenseMemoryExecutorContract,
) -> EffectGraphPreparedVectorLanePlan {
    let Some(lane_byte_width) = preferred_vector_lane_byte_width(contract.transfer_byte_count()) else {
        return EffectGraphPreparedVectorLanePlan::default();
    };
    match kind {
        EffectGraphBulkMemoryPlanKind::Fill => EffectGraphPreparedVectorLanePlan::preferred_fill(contract.transfer_byte_count()),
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

fn prepared_vector_lane_plan_from_memory_effect_layout(
    kind: EffectGraphBulkMemoryPlanKind,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
) -> EffectGraphPreparedVectorLanePlan {
    let transfer_byte_count = memory_effect_layout.transfer_byte_count();
    let Some(lane_byte_width) = preferred_vector_lane_byte_width(transfer_byte_count) else {
        return EffectGraphPreparedVectorLanePlan::default();
    };
    match kind {
        EffectGraphBulkMemoryPlanKind::Fill => EffectGraphPreparedVectorLanePlan::preferred_fill(transfer_byte_count),
        EffectGraphBulkMemoryPlanKind::Copy => EffectGraphPreparedVectorLanePlan::copy(
            transfer_byte_count,
            lane_byte_width,
            lane_byte_width,
            lane_byte_width,
            memory_effect_layout_has_static_copy_overlap_safety(memory_effect_layout),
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

fn memory_effect_layout_has_static_copy_overlap_safety(memory_effect_layout: EffectGraphMemoryEffectLayout) -> bool {
    if memory_effect_layout.source_base_register_index() != memory_effect_layout.destination_base_register_index() {
        return false;
    }
    let source_start_offset = u64::from(memory_effect_layout.source_start_offset());
    let destination_start_offset = u64::from(memory_effect_layout.destination_start_offset());
    if source_start_offset == destination_start_offset {
        return true;
    }
    let transfer_byte_count = memory_effect_layout.transfer_byte_count();
    let source_end_exclusive = source_start_offset.saturating_add(transfer_byte_count);
    let destination_end_exclusive = destination_start_offset.saturating_add(transfer_byte_count);
    source_end_exclusive <= destination_start_offset || destination_end_exclusive <= source_start_offset
}
