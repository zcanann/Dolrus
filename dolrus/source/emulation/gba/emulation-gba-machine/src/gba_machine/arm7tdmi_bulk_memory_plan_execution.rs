use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_common_effect_graph::{
    EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanFootprints, EffectGraphBulkMemoryPlanKind, EffectGraphPreparedVectorLaneKind,
    EffectGraphPreparedVectorLanePlan,
};
use emulation_gba_memory::{GbaMemoryMapDirectSafeBulkCopySurface, GbaMemoryMapDirectSafeBulkFillSurface};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot;
use super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillExecution {
    surface: GbaMemoryMapDirectSafeBulkFillSurface,
    access_width: Arm7tdmiMemoryAccessWidth,
    destination_start_address: u32,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_value: u32,
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    footprints: EffectGraphBulkMemoryPlanFootprints,
}

impl GbaMachineArm7tdmiPreparedBulkFillExecution {
    pub(super) const fn surface(self) -> GbaMemoryMapDirectSafeBulkFillSurface {
        self.surface
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn destination_start_address(self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_value(self) -> u32 {
        self.data_value
    }

    pub(super) const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        self,
        instruction_address: u32,
    ) -> GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
        GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                instruction_address,
                self.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                self.destination_start_address(),
                self.data_value(),
                self.access_width().byte_count() as u8,
                self.transfer_count(),
            )
            .with_vector_lane_plan(self.vector_lane_plan()),
        )
    }

    pub(super) fn try_build_run_contract(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkFillRunContract> {
        let consumed_op_count = u16::try_from(self.transfer_count).ok()?;
        if consumed_op_count == 0 || consumed_op_count > active_block_tail_cursor.remaining_runtime_safe_op_count() {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedBulkFillRunContract {
            first_tail_cursor: active_block_tail_cursor,
            prepared_fill: self,
            consumed_op_count,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillRunContract {
    first_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    consumed_op_count: u16,
}

impl GbaMachineArm7tdmiPreparedBulkFillRunContract {
    pub(super) const fn first_tail_cursor(self) -> GbaMachineArm7tdmiActiveBlockTailCursor {
        self.first_tail_cursor
    }

    pub(super) const fn prepared_fill(self) -> GbaMachineArm7tdmiPreparedBulkFillExecution {
        self.prepared_fill
    }

    pub(super) const fn executed_instruction_count(self) -> u32 {
        self.consumed_op_count as u32
    }

    pub(super) const fn consumed_op_count(self) -> u16 {
        self.consumed_op_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkCopyExecution {
    surface: GbaMemoryMapDirectSafeBulkCopySurface,
    access_width: Arm7tdmiMemoryAccessWidth,
    source_start_address: u32,
    destination_start_address: u32,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_register_index: u8,
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    footprints: EffectGraphBulkMemoryPlanFootprints,
}

impl GbaMachineArm7tdmiPreparedBulkCopyExecution {
    pub(super) const fn surface(self) -> GbaMemoryMapDirectSafeBulkCopySurface {
        self.surface
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn source_start_address(self) -> u32 {
        self.source_start_address
    }

    pub(super) const fn destination_start_address(self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_register_index(self) -> u8 {
        self.data_register_index
    }

    pub(super) const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        self,
        instruction_address: u32,
    ) -> GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
        GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(
                instruction_address,
                self.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                self.source_start_address(),
                self.destination_start_address(),
                self.access_width().byte_count() as u8,
                self.transfer_count(),
                self.data_register_index(),
            )
            .with_vector_lane_plan(self.vector_lane_plan()),
        )
    }

    pub(super) fn try_build_run_contract(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkCopyRunContract> {
        let transfer_count = u16::try_from(self.transfer_count).ok()?;
        let consumed_op_count = transfer_count.checked_mul(2)?;
        if consumed_op_count == 0 || consumed_op_count > active_block_tail_cursor.remaining_runtime_safe_op_count() {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedBulkCopyRunContract {
            first_tail_cursor: active_block_tail_cursor,
            prepared_copy: self,
            consumed_op_count,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkCopyRunContract {
    first_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
    consumed_op_count: u16,
}

impl GbaMachineArm7tdmiPreparedBulkCopyRunContract {
    pub(super) const fn first_tail_cursor(self) -> GbaMachineArm7tdmiActiveBlockTailCursor {
        self.first_tail_cursor
    }

    pub(super) const fn prepared_copy(self) -> GbaMachineArm7tdmiPreparedBulkCopyExecution {
        self.prepared_copy
    }

    pub(super) const fn executed_instruction_count(self) -> u32 {
        self.consumed_op_count as u32
    }

    pub(super) const fn consumed_op_count(self) -> u16 {
        self.consumed_op_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiBulkMemoryPlanExecutionResult {
    Fallback,
    PreparedFill(GbaMachineArm7tdmiPreparedBulkFillExecution),
    PreparedCopy(GbaMachineArm7tdmiPreparedBulkCopyExecution),
}

impl GbaMachine {
    pub(super) fn try_execute_guarded_active_tail_bulk_memory_plan(
        &mut self,
        plan: EffectGraphBulkMemoryPlan,
        guard_snapshot: GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot,
    ) -> GbaMachineArm7tdmiBulkMemoryPlanExecutionResult {
        let _source_start_address = guard_snapshot.source_start_address();
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate(plan, guard_snapshot.transfer_byte_count());
        let result = if let Some(prepared_fill) = self.prepare_guarded_active_tail_bulk_fill_plan(plan, guard_snapshot) {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill();
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill)
        } else if let Some(prepared_copy) = self.prepare_guarded_active_tail_bulk_copy_plan(plan, guard_snapshot) {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy();
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy)
        } else {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback();
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback
        };

        result
    }

    fn prepare_guarded_active_tail_bulk_fill_plan(
        &self,
        plan: EffectGraphBulkMemoryPlan,
        guard_snapshot: GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkFillExecution> {
        if plan.kind() != EffectGraphBulkMemoryPlanKind::Fill {
            return None;
        }
        let destination_start_address = guard_snapshot.destination_start_address()?;
        let data_value = guard_snapshot.data_value()?;
        let access_width = bulk_memory_plan_access_width(plan.access_byte_width())?;
        if u64::from(plan.transfer_count()).saturating_mul(u64::from(plan.access_byte_width())) != plan.transfer_byte_count() {
            return None;
        }

        let surface = self
            .memory_map
            .direct_safe_bulk_fill_surface(destination_start_address, access_width, plan.transfer_count())?;
        Some(GbaMachineArm7tdmiPreparedBulkFillExecution {
            surface,
            access_width,
            destination_start_address,
            transfer_count: plan.transfer_count(),
            transfer_byte_count: plan.transfer_byte_count(),
            data_value,
            vector_lane_plan: plan.vector_lane_plan(),
            footprints: plan.runtime_footprints(None, Some(u64::from(destination_start_address))),
        })
    }

    fn prepare_guarded_active_tail_bulk_copy_plan(
        &self,
        plan: EffectGraphBulkMemoryPlan,
        guard_snapshot: GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkCopyExecution> {
        if plan.kind() != EffectGraphBulkMemoryPlanKind::Copy {
            return None;
        }
        let source_start_address = guard_snapshot.source_start_address()?;
        let destination_start_address = guard_snapshot.destination_start_address()?;
        let data_register_index = plan.data_register_index()?;
        let access_width = bulk_memory_plan_access_width(plan.access_byte_width())?;
        if u64::from(plan.transfer_count()).saturating_mul(u64::from(plan.access_byte_width())) != plan.transfer_byte_count() {
            return None;
        }

        let surface = self
            .memory_map
            .direct_safe_bulk_copy_surface(source_start_address, destination_start_address, access_width, plan.transfer_count())?;
        Some(GbaMachineArm7tdmiPreparedBulkCopyExecution {
            surface,
            access_width,
            source_start_address,
            destination_start_address,
            transfer_count: plan.transfer_count(),
            transfer_byte_count: plan.transfer_byte_count(),
            data_register_index,
            vector_lane_plan: plan.vector_lane_plan(),
            footprints: plan.runtime_footprints(Some(u64::from(source_start_address)), Some(u64::from(destination_start_address))),
        })
    }

    pub(super) fn execute_prepared_bulk_fill_memory_commit(
        &mut self,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    ) -> Result<(), DolrusError> {
        let vector_lane_candidate = !prepared_fill.vector_lane_plan().is_noop();
        if vector_lane_candidate {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_payload_vector_lane_candidate();
        }
        if prepared_fill.footprints().has_barrier()
            || !prepared_bulk_fill_vector_lane_plan_is_usable(prepared_fill)
            || !self.prepared_bulk_fill_lane_chunks_are_direct_safe(prepared_fill)
        {
            if vector_lane_candidate {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_payload_vector_lane_fallback();
            }
            return self.memory_map.fill_direct_safe_bulk_value(
                prepared_fill.surface(),
                prepared_fill.access_width(),
                prepared_fill.transfer_count(),
                prepared_fill.data_value(),
            );
        }

        self.execute_prepared_bulk_fill_lane_chunks(prepared_fill)?;
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_vector_lane_commit(prepared_fill.transfer_byte_count());
        Ok(())
    }

    pub(super) fn execute_prepared_bulk_copy_memory_commit(
        &mut self,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
    ) -> Result<(), DolrusError> {
        let vector_lane_candidate = !prepared_copy.vector_lane_plan().is_noop();
        if vector_lane_candidate {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_payload_vector_lane_candidate();
        }
        if prepared_copy.footprints().has_barrier()
            || !prepared_bulk_copy_vector_lane_plan_is_usable(prepared_copy)
            || !self.prepared_bulk_copy_lane_chunks_are_direct_safe(prepared_copy)
        {
            if vector_lane_candidate {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_payload_vector_lane_fallback();
            }
            return self
                .memory_map
                .copy_direct_safe_bulk_value(prepared_copy.surface(), prepared_copy.access_width(), prepared_copy.transfer_count());
        }

        self.execute_prepared_bulk_copy_lane_chunks(prepared_copy)?;
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_vector_lane_commit(prepared_copy.transfer_byte_count());
        Ok(())
    }

    fn prepared_bulk_fill_lane_chunks_are_direct_safe(
        &self,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    ) -> bool {
        for chunk in PreparedBulkVectorLaneChunks::new(prepared_fill.vector_lane_plan()) {
            let Some(chunk_transfer_count) = vector_lane_chunk_transfer_count(chunk.byte_count, prepared_fill.access_width()) else {
                return false;
            };
            let Some(destination_address) = prepared_fill
                .destination_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            if self
                .memory_map
                .direct_safe_bulk_fill_surface(destination_address, prepared_fill.access_width(), chunk_transfer_count)
                .is_none()
            {
                return false;
            }
        }

        true
    }

    fn prepared_bulk_copy_lane_chunks_are_direct_safe(
        &self,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
    ) -> bool {
        for chunk in PreparedBulkVectorLaneChunks::new(prepared_copy.vector_lane_plan()) {
            let Some(chunk_transfer_count) = vector_lane_chunk_transfer_count(chunk.byte_count, prepared_copy.access_width()) else {
                return false;
            };
            let Some(source_address) = prepared_copy
                .source_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            let Some(destination_address) = prepared_copy
                .destination_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            if self
                .memory_map
                .direct_safe_bulk_copy_surface(source_address, destination_address, prepared_copy.access_width(), chunk_transfer_count)
                .is_none()
            {
                return false;
            }
        }

        true
    }

    fn execute_prepared_bulk_fill_lane_chunks(
        &mut self,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    ) -> Result<(), DolrusError> {
        for chunk in PreparedBulkVectorLaneChunks::new(prepared_fill.vector_lane_plan()) {
            let chunk_transfer_count = vector_lane_chunk_transfer_count(chunk.byte_count, prepared_fill.access_width())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill vector lane chunk is not access-width aligned"))?;
            let destination_address = prepared_fill
                .destination_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill vector lane destination address overflowed"))?;
            let surface = self
                .memory_map
                .direct_safe_bulk_fill_surface(destination_address, prepared_fill.access_width(), chunk_transfer_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill vector lane surface became unavailable"))?;
            self.memory_map
                .fill_direct_safe_bulk_value(surface, prepared_fill.access_width(), chunk_transfer_count, prepared_fill.data_value())?;
        }

        Ok(())
    }

    fn execute_prepared_bulk_copy_lane_chunks(
        &mut self,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
    ) -> Result<(), DolrusError> {
        for chunk in PreparedBulkVectorLaneChunks::new(prepared_copy.vector_lane_plan()) {
            let chunk_transfer_count = vector_lane_chunk_transfer_count(chunk.byte_count, prepared_copy.access_width())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy vector lane chunk is not access-width aligned"))?;
            let source_address = prepared_copy
                .source_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy vector lane source address overflowed"))?;
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy vector lane destination address overflowed"))?;
            let surface = self
                .memory_map
                .direct_safe_bulk_copy_surface(source_address, destination_address, prepared_copy.access_width(), chunk_transfer_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy vector lane surface became unavailable"))?;
            self.memory_map
                .copy_direct_safe_bulk_value(surface, prepared_copy.access_width(), chunk_transfer_count)?;
        }

        Ok(())
    }
}

const fn bulk_memory_plan_access_width(access_byte_width: u8) -> Option<Arm7tdmiMemoryAccessWidth> {
    match access_byte_width {
        1 => Some(Arm7tdmiMemoryAccessWidth::Byte),
        2 => Some(Arm7tdmiMemoryAccessWidth::Halfword),
        4 => Some(Arm7tdmiMemoryAccessWidth::Word),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PreparedBulkVectorLaneChunk {
    byte_offset: u32,
    byte_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PreparedBulkVectorLaneChunks {
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    lane_index: u32,
    emitted_tail: bool,
}

impl PreparedBulkVectorLaneChunks {
    const fn new(vector_lane_plan: EffectGraphPreparedVectorLanePlan) -> Self {
        Self {
            vector_lane_plan,
            lane_index: 0,
            emitted_tail: false,
        }
    }
}

impl Iterator for PreparedBulkVectorLaneChunks {
    type Item = PreparedBulkVectorLaneChunk;

    fn next(&mut self) -> Option<Self::Item> {
        if self.lane_index < self.vector_lane_plan.full_lane_count() {
            let byte_offset = self
                .lane_index
                .checked_mul(u32::from(self.vector_lane_plan.lane_byte_width()))?;
            self.lane_index = self.lane_index.saturating_add(1);
            return Some(PreparedBulkVectorLaneChunk {
                byte_offset,
                byte_count: u32::from(self.vector_lane_plan.lane_byte_width()),
            });
        }
        if self.emitted_tail || self.vector_lane_plan.tail_byte_count() == 0 {
            return None;
        }
        self.emitted_tail = true;
        let byte_offset = self
            .vector_lane_plan
            .full_lane_count()
            .checked_mul(u32::from(self.vector_lane_plan.lane_byte_width()))?;
        Some(PreparedBulkVectorLaneChunk {
            byte_offset,
            byte_count: u32::from(self.vector_lane_plan.tail_byte_count()),
        })
    }
}

fn prepared_bulk_fill_vector_lane_plan_is_usable(prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution) -> bool {
    prepared_bulk_vector_lane_plan_is_usable(
        prepared_fill.vector_lane_plan(),
        EffectGraphPreparedVectorLaneKind::Fill,
        prepared_fill.access_width(),
        prepared_fill.transfer_byte_count(),
    )
}

fn prepared_bulk_copy_vector_lane_plan_is_usable(prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution) -> bool {
    prepared_bulk_vector_lane_plan_is_usable(
        prepared_copy.vector_lane_plan(),
        EffectGraphPreparedVectorLaneKind::Copy,
        prepared_copy.access_width(),
        prepared_copy.transfer_byte_count(),
    )
}

fn prepared_bulk_vector_lane_plan_is_usable(
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    expected_kind: EffectGraphPreparedVectorLaneKind,
    access_width: Arm7tdmiMemoryAccessWidth,
    transfer_byte_count: u64,
) -> bool {
    if vector_lane_plan.is_noop() || vector_lane_plan.kind() != expected_kind || vector_lane_plan.transfer_byte_count() != transfer_byte_count {
        return false;
    }
    let expected_transfer_byte_count = u64::from(vector_lane_plan.full_lane_count())
        .saturating_mul(u64::from(vector_lane_plan.lane_byte_width()))
        .saturating_add(u64::from(vector_lane_plan.tail_byte_count()));
    if expected_transfer_byte_count != transfer_byte_count {
        return false;
    }
    let access_byte_width = access_width.byte_count();
    u32::from(vector_lane_plan.lane_byte_width()) % access_byte_width == 0 && u32::from(vector_lane_plan.tail_byte_count()) % access_byte_width == 0
}

const fn vector_lane_chunk_transfer_count(
    chunk_byte_count: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> Option<u32> {
    let access_byte_width = access_width.byte_count();
    if chunk_byte_count == 0 || chunk_byte_count % access_byte_width != 0 {
        return None;
    }
    Some(chunk_byte_count / access_byte_width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_arm_arm7tdmi::Arm7tdmiMemory;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
    use emulation_common_effect_graph::{
        EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphEffectFootprintDomain, EffectGraphExecutableRegion,
        EffectGraphExecutableRegionMutability, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts,
        EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion, EffectGraphPreparedVectorLaneKind, EffectInstructionSet,
        build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };

    use super::super::{GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiRomBlockWarmupCandidate};

    #[test]
    fn guarded_bulk_plan_execution_records_candidate_then_prepared_fill() {
        let plan = bulk_fill_plan();
        let mut machine = GbaMachine::new().unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, 0x0200_0040)?;
                register_file.write_register(2, 0x1122_3344)
            })
            .unwrap();

        let super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) =
            machine.guard_active_tail_bulk_memory_plan(plan)
        else {
            panic!("expected fill guard pass");
        };

        let GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) =
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot)
        else {
            panic!("expected prepared fill");
        };
        assert_eq!(prepared_fill.surface, GbaMemoryMapDirectSafeBulkFillSurface::Ewram { local_address: 0x40 });
        assert_eq!(prepared_fill.access_width, Arm7tdmiMemoryAccessWidth::Word);
        assert_eq!(prepared_fill.transfer_count, 2);
        assert_eq!(prepared_fill.transfer_byte_count, 8);
        assert_eq!(prepared_fill.data_value, 0x1122_3344);
        assert!(prepared_fill.vector_lane_plan().is_noop());
        assert_eq!(prepared_fill.footprints().register_guard_footprint().identity(), (1u64 << 1) | (1u64 << 2));
        assert_eq!(
            prepared_fill.footprints().destination_footprint().domain(),
            EffectGraphEffectFootprintDomain::Memory
        );
        assert_eq!(prepared_fill.footprints().destination_footprint().start(), 0x0200_0040);
        assert_eq!(prepared_fill.footprints().destination_footprint().byte_count(), 8);
        assert!(prepared_fill.footprints().source_footprint().is_noop());
        assert!(!prepared_fill.footprints().has_barrier());
        assert_eq!(
            prepared_fill.lowered_effect_group_payload(0x0800_0100),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                0x0800_0100,
                8,
                0x0200_0040,
                0x1122_3344,
                4,
                2
            ))
        );
        let counters = machine.arm7tdmi_performance_counters();
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_count(), 1);
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_transfer_byte_count(),
            8
        );
        assert_eq!(
            counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate_max_transfer_byte_count(),
            8
        );
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(), 1);
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(), 0);
    }

    #[test]
    fn guarded_bulk_plan_preparation_rejects_non_work_ram_destinations() {
        let plan = bulk_fill_plan();
        let mut machine = GbaMachine::new().unwrap();
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, 0x0400_0000)?;
                register_file.write_register(2, 0x1122_3344)
            })
            .unwrap();

        let super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) =
            machine.guard_active_tail_bulk_memory_plan(plan)
        else {
            panic!("expected fill guard pass");
        };

        assert_eq!(
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot),
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(),
            0
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(),
            1
        );
    }

    #[test]
    fn prepared_bulk_fill_run_writes_once_and_advances_over_original_store_ops() {
        assert_prepared_bulk_fill_run_writes_once_and_advances_over_original_store_ops(2);
    }

    #[test]
    fn prepared_bulk_fill_run_uses_block_store_cursor_for_longer_fill_spans() {
        assert_prepared_bulk_fill_run_writes_once_and_advances_over_original_store_ops(4);
    }

    #[test]
    fn prepared_bulk_copy_run_copies_once_and_advances_over_original_load_store_pairs() {
        const ENTRY_ADDRESS: u32 = 0x0800_0000;
        const SOURCE_ADDRESS: u32 = 0x0200_0080;
        const DESTINATION_ADDRESS: u32 = 0x0300_0040;
        const FIRST_VALUE: u32 = 0x1122_3344;
        const SECOND_VALUE: u32 = 0x5566_7788;

        let plan = bulk_copy_plan_with_transfer_count(2);
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_cartridge_rom_bytes(&thumb_bulk_copy_test_rom(2))
            .unwrap();
        machine
            .memory_map
            .store(SOURCE_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, FIRST_VALUE)
            .unwrap();
        machine
            .memory_map
            .store(SOURCE_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word, SECOND_VALUE)
            .unwrap();
        machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
                GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 4).with_memory_effect_start(),
            )
            .unwrap();
        machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            plan,
        )]);
        machine.clear_active_arm7tdmi_block_cursor();
        machine.set_execution_diagnostics_enabled(false);
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                let mut program_status_register = register_file.program_status_register();
                program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, ENTRY_ADDRESS + 4)?;
                register_file.write_register(1, SOURCE_ADDRESS)?;
                register_file.write_register(2, DESTINATION_ADDRESS)?;
                register_file.write_register(3, 0)
            })
            .unwrap();

        let active_tail_cursor = machine
            .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
            .unwrap()
            .expect("expected active-tail cursor for warmed ROM bulk copy block");
        assert_eq!(
            machine
                .executable_effect_block_runs_for_active_tail_cursor(active_tail_cursor)
                .bulk_memory_plan(),
            plan
        );

        let super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) =
            machine.guard_active_tail_bulk_memory_plan(plan)
        else {
            panic!("expected copy guard pass");
        };
        let GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) =
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot)
        else {
            panic!("expected prepared copy");
        };
        let run_contract = prepared_copy
            .try_build_run_contract(active_tail_cursor)
            .expect("expected two-transfer copy contract to consume four original ops");
        assert_eq!(run_contract.consumed_op_count(), 4);

        let run_step = machine
            .try_execute_prepared_bulk_copy_active_block_tail_run(run_contract, 96)
            .unwrap()
            .expect("expected prepared copy to execute inside the runtime budget");

        assert_eq!(run_step.executed_instruction_count(), 4);
        assert_eq!(run_step.next_tail_cursor(), None);
        assert_eq!(machine.memory_map.read_word(DESTINATION_ADDRESS).unwrap(), FIRST_VALUE);
        assert_eq!(machine.memory_map.read_word(DESTINATION_ADDRESS + 4).unwrap(), SECOND_VALUE);
        assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), SECOND_VALUE);
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            ENTRY_ADDRESS + 12
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_copy_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .prepared_effect_block_payload_copy_transfer_byte_count(),
            8
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(),
            0
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(),
            0
        );
    }

    #[test]
    fn guarded_bulk_plan_execution_carries_vector_lane_plan_into_prepared_copy() {
        let plan = bulk_copy_plan_with_transfer_count(4);
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, 0x0200_0080)?;
                register_file.write_register(2, 0x0300_0040)?;
                register_file.write_register(3, 0)
            })
            .unwrap();

        let super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) =
            machine.guard_active_tail_bulk_memory_plan(plan)
        else {
            panic!("expected copy guard pass");
        };

        let GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) =
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot)
        else {
            panic!("expected prepared copy");
        };
        let vector_lane_plan = prepared_copy.vector_lane_plan();
        assert_eq!(vector_lane_plan.kind(), EffectGraphPreparedVectorLaneKind::Copy);
        assert_eq!(vector_lane_plan.lane_byte_width(), 16);
        assert_eq!(vector_lane_plan.transfer_byte_count(), 16);
        assert_eq!(vector_lane_plan.full_lane_count(), 1);
        assert_eq!(vector_lane_plan.tail_byte_count(), 0);
        assert_eq!(
            prepared_copy.footprints().register_guard_footprint().identity(),
            (1u64 << 1) | (1u64 << 2) | (1u64 << 3)
        );
        assert_eq!(prepared_copy.footprints().source_footprint().start(), 0x0200_0080);
        assert_eq!(prepared_copy.footprints().source_footprint().byte_count(), 16);
        assert_eq!(prepared_copy.footprints().destination_footprint().start(), 0x0300_0040);
        assert_eq!(prepared_copy.footprints().destination_footprint().byte_count(), 16);
        assert_eq!(
            prepared_copy.lowered_effect_group_payload(0x0800_0100),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(0x0800_0100, 16, 0x0200_0080, 0x0300_0040, 4, 4, 3)
                    .with_vector_lane_plan(vector_lane_plan)
            )
        );
        assert!(
            !prepared_copy
                .footprints()
                .source_footprint()
                .conflicts_with(prepared_copy.footprints().destination_footprint())
        );
    }

    fn assert_prepared_bulk_fill_run_writes_once_and_advances_over_original_store_ops(transfer_count: u16) {
        const ENTRY_ADDRESS: u32 = 0x0800_0000;
        const DESTINATION_ADDRESS: u32 = 0x0200_0040;
        const DATA_VALUE: u32 = 0x1122_3344;

        let plan = bulk_fill_plan_with_transfer_count(transfer_count);
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_cartridge_rom_bytes(&thumb_bulk_fill_test_rom(transfer_count))
            .unwrap();
        machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
                GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, transfer_count).with_memory_effect_start(),
            )
            .unwrap();
        machine.import_static_arm7tdmi_bulk_memory_plans(&[GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            ENTRY_ADDRESS,
            ArmExecutionMode::Thumb,
            plan,
        )]);
        machine.clear_active_arm7tdmi_block_cursor();
        machine.set_execution_diagnostics_enabled(false);
        machine.set_arm7tdmi_performance_counters_enabled(true);
        machine.reset_arm7tdmi_performance_counters();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                let mut program_status_register = register_file.program_status_register();
                program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
                register_file.apply_cpsr(program_status_register)?;
                register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, ENTRY_ADDRESS + 4)?;
                register_file.write_register(1, DESTINATION_ADDRESS)?;
                register_file.write_register(2, DATA_VALUE)
            })
            .unwrap();

        let active_tail_cursor = machine
            .activate_arm7tdmi_block_tail_cursor_for_execution(ArmExecutionMode::Thumb, ENTRY_ADDRESS)
            .unwrap()
            .expect("expected active-tail cursor for warmed ROM bulk fill block");
        assert_eq!(
            machine
                .executable_effect_block_runs_for_active_tail_cursor(active_tail_cursor)
                .bulk_memory_plan(),
            plan
        );

        let super::super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) =
            machine.guard_active_tail_bulk_memory_plan(plan)
        else {
            panic!("expected fill guard pass");
        };
        let GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) =
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot)
        else {
            panic!("expected prepared fill");
        };
        if transfer_count == 4 {
            let vector_lane_plan = prepared_fill.vector_lane_plan();
            assert_eq!(vector_lane_plan.kind(), EffectGraphPreparedVectorLaneKind::Fill);
            assert_eq!(vector_lane_plan.lane_byte_width(), 16);
            assert_eq!(vector_lane_plan.transfer_byte_count(), 16);
            assert_eq!(vector_lane_plan.full_lane_count(), 1);
            assert_eq!(vector_lane_plan.tail_byte_count(), 0);
        }
        let run_contract = prepared_fill
            .try_build_run_contract(active_tail_cursor)
            .expect("expected fill contract to carry the trusted operation count");
        assert_eq!(run_contract.consumed_op_count(), transfer_count);

        let run_step = machine
            .try_execute_prepared_bulk_fill_active_block_tail_run(run_contract, 64)
            .unwrap()
            .expect("expected prepared fill to execute inside the runtime budget");

        assert_eq!(run_step.executed_instruction_count(), u32::from(transfer_count));
        assert_eq!(run_step.next_tail_cursor(), None);
        for transfer_index in 0..u32::from(transfer_count) {
            assert_eq!(
                machine
                    .memory_map
                    .read_word(DESTINATION_ADDRESS + transfer_index.saturating_mul(4))
                    .unwrap(),
                DATA_VALUE
            );
        }
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            ENTRY_ADDRESS + 4 + u32::from(transfer_count).saturating_mul(2)
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_prepared_fill_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .prepared_effect_block_payload_fill_transfer_byte_count(),
            u64::from(transfer_count).saturating_mul(4)
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(),
            0
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_completed_count(),
            1
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .runtime_safe_active_block_tail_serial_bulk_memory_commit_reject_count(),
            0
        );
        let expected_vector_lane_commit_count = if prepared_fill.vector_lane_plan().is_noop() { 0 } else { 1 };
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .prepared_effect_block_payload_vector_lane_candidate_count(),
            expected_vector_lane_commit_count
        );
        assert_eq!(
            machine
                .arm7tdmi_performance_counters()
                .prepared_effect_block_payload_vector_lane_commit_count(),
            expected_vector_lane_commit_count
        );
    }

    fn bulk_fill_plan() -> EffectGraphBulkMemoryPlan {
        bulk_fill_plan_with_transfer_count(2)
    }

    fn bulk_fill_plan_with_transfer_count(transfer_count: u16) -> EffectGraphBulkMemoryPlan {
        let rom_bytes = vec![0u8; usize::from(transfer_count).saturating_mul(2)];
        let execution_snapshot = emulation_common_effect_graph::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let mut instruction_facts = Vec::with_capacity(usize::from(transfer_count));
        for transfer_index in 0..u64::from(transfer_count) {
            let instruction_address = 0x0800_0000 + transfer_index.saturating_mul(2);
            let next_address = if transfer_index + 1 < u64::from(transfer_count) {
                Some(instruction_address + 2)
            } else {
                None
            };
            instruction_facts.push(memory_write(
                instruction_address,
                next_address,
                1,
                2,
                4,
                u32::try_from(transfer_index.saturating_mul(4)).unwrap(),
            ));
        }
        let report = build_effect_graph_audit(instruction_facts);
        let bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill effect block");

        *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
    }

    fn bulk_copy_plan_with_transfer_count(transfer_count: u16) -> EffectGraphBulkMemoryPlan {
        let rom_bytes = vec![0u8; usize::from(transfer_count).saturating_mul(4)];
        let execution_snapshot = emulation_common_effect_graph::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let mut instruction_facts = Vec::with_capacity(usize::from(transfer_count).saturating_mul(2));
        for transfer_index in 0..u64::from(transfer_count) {
            let load_address = 0x0800_0000 + transfer_index.saturating_mul(4);
            let store_address = load_address + 2;
            let next_load_address = if transfer_index + 1 < u64::from(transfer_count) {
                Some(load_address + 4)
            } else {
                None
            };
            instruction_facts.push(memory_read(
                load_address,
                Some(store_address),
                1,
                3,
                4,
                u32::try_from(transfer_index.saturating_mul(4)).unwrap(),
            ));
            instruction_facts.push(memory_write(
                store_address,
                next_load_address,
                2,
                3,
                4,
                u32::try_from(transfer_index.saturating_mul(4)).unwrap(),
            ));
        }
        let report = build_effect_graph_audit(instruction_facts);
        let bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("copy effect block");

        *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
    }

    fn memory_read(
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
            EffectGraphInstructionClass::MemoryRead,
            EffectGraphMemoryEffectKind::Read,
            EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
            next_address,
            EffectGraphInstructionEdges::empty(),
        )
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

    fn thumb_bulk_fill_test_rom(transfer_count: u16) -> Vec<u8> {
        const THUMB_STR_R2_R1_WORD_OFFSET_OPCODES: [u16; 4] = [0x600A, 0x604A, 0x608A, 0x60CA];

        let mut rom_bytes = vec![0xFF; 0x200];
        for transfer_index in 0..usize::from(transfer_count) {
            let opcode = THUMB_STR_R2_R1_WORD_OFFSET_OPCODES[transfer_index];
            let rom_offset = transfer_index.saturating_mul(2);
            rom_bytes[rom_offset..rom_offset + 2].copy_from_slice(&opcode.to_le_bytes());
        }
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));
        rom_bytes[0x00BD] = 0u8.wrapping_sub(header_sum).wrapping_sub(0x19);
        rom_bytes
    }

    fn thumb_bulk_copy_test_rom(transfer_count: u16) -> Vec<u8> {
        const THUMB_LDR_R3_R1_WORD_OFFSET_OPCODES: [u16; 2] = [0x680B, 0x684B];
        const THUMB_STR_R3_R2_WORD_OFFSET_OPCODES: [u16; 2] = [0x6013, 0x6053];

        let mut rom_bytes = vec![0xFF; 0x200];
        for transfer_index in 0..usize::from(transfer_count) {
            let rom_offset = transfer_index.saturating_mul(4);
            rom_bytes[rom_offset..rom_offset + 2].copy_from_slice(&THUMB_LDR_R3_R1_WORD_OFFSET_OPCODES[transfer_index].to_le_bytes());
            rom_bytes[rom_offset + 2..rom_offset + 4].copy_from_slice(&THUMB_STR_R3_R2_WORD_OFFSET_OPCODES[transfer_index].to_le_bytes());
        }
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));
        rom_bytes[0x00BD] = 0u8.wrapping_sub(header_sum).wrapping_sub(0x19);
        rom_bytes
    }
}
