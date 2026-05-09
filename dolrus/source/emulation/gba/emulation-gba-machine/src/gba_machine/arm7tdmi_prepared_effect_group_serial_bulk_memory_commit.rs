use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_common_effect_graph::{EffectGraphPreparedVectorLaneKind, EffectGraphPreparedVectorLanePlan};
use emulation_gba_memory::{GbaMemoryMapDirectSafeBulkCopySurface, GbaMemoryMapDirectSafeBulkFillSurface};

use super::GbaMachine;
use super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind,
};
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_outcome::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_sink::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface {
    Fill(GbaMemoryMapDirectSafeBulkFillSurface),
    Copy(GbaMemoryMapDirectSafeBulkCopySurface),
}

impl GbaMachine {
    pub(super) fn execute_prepared_effect_group_serial_bulk_memory_plan(
        &mut self,
        plan: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan,
        commit_writes: bool,
    ) -> Result<GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome, DolrusError> {
        let validation_outcome = GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink::execute_plan(plan);
        if !validation_outcome.is_completed() {
            return Ok(validation_outcome);
        }

        for member_ordinal in 0..usize::from(plan.member_count()) {
            if self
                .commit_surface_for_serial_bulk_member(plan.member_payload(member_ordinal))
                .is_none()
            {
                return Ok(GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                    serial_bulk_member_unavailable_surface_reject_reason(plan.member_payload(member_ordinal).kind()),
                ));
            }
        }

        if !commit_writes {
            return Ok(validation_outcome);
        }

        for member_ordinal in 0..usize::from(plan.member_count()) {
            let member_payload = plan.member_payload(member_ordinal);
            let commit_surface = self
                .commit_surface_for_serial_bulk_member(member_payload)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk memory commit surface became unavailable"))?;
            let access_width = member_payload
                .access_width()
                .ok_or_else(|| DolrusError::new("gba machine serial bulk memory commit had invalid access width after validation"))?;
            match commit_surface {
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface::Fill(surface) => {
                    self.execute_serial_bulk_fill_member(member_payload, surface, access_width)?;
                    self.invalidate_serial_bulk_destination_range(member_payload.destination_start_address(), access_width, member_payload.transfer_count())?;
                }
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface::Copy(surface) => {
                    self.execute_serial_bulk_copy_member(member_payload, surface, access_width)?;
                    self.invalidate_serial_bulk_destination_range(member_payload.destination_start_address(), access_width, member_payload.transfer_count())?;
                }
            }
        }

        Ok(validation_outcome)
    }

    fn commit_surface_for_serial_bulk_member(
        &self,
        member_payload: super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
    ) -> Option<GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface> {
        let access_width = member_payload.access_width()?;
        match member_payload.kind() {
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => self
                .memory_map
                .direct_safe_bulk_fill_surface(member_payload.destination_start_address(), access_width, member_payload.transfer_count())
                .map(GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface::Fill),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => self
                .memory_map
                .direct_safe_bulk_copy_surface(
                    member_payload.source_start_address(),
                    member_payload.destination_start_address(),
                    access_width,
                    member_payload.transfer_count(),
                )
                .map(GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface::Copy),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => None,
        }
    }

    fn execute_serial_bulk_fill_member(
        &mut self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        scalar_surface: GbaMemoryMapDirectSafeBulkFillSurface,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let vector_lane_plan = member_payload.vector_lane_plan();
        let vector_lane_candidate = !vector_lane_plan.is_noop();
        if vector_lane_candidate {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_payload_vector_lane_candidate();
        }
        if !serial_bulk_fill_vector_lane_plan_is_usable(member_payload, access_width)
            || !self.serial_bulk_fill_lane_chunks_are_direct_safe(member_payload, access_width)
        {
            if vector_lane_candidate {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_payload_vector_lane_fallback();
            }
            return self
                .memory_map
                .fill_direct_safe_bulk_value(scalar_surface, access_width, member_payload.transfer_count(), member_payload.fill_value());
        }

        self.execute_serial_bulk_fill_lane_chunks(member_payload, access_width)?;
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_vector_lane_commit(u64::from(member_payload.transfer_byte_count()));
        Ok(())
    }

    fn execute_serial_bulk_copy_member(
        &mut self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        scalar_surface: GbaMemoryMapDirectSafeBulkCopySurface,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let vector_lane_plan = member_payload.vector_lane_plan();
        let vector_lane_candidate = !vector_lane_plan.is_noop();
        if vector_lane_candidate {
            self.arm7tdmi_performance_counters
                .record_prepared_effect_block_payload_vector_lane_candidate();
        }
        if !serial_bulk_copy_vector_lane_plan_is_usable(member_payload, access_width)
            || !self.serial_bulk_copy_lane_chunks_are_direct_safe(member_payload, access_width)
        {
            if vector_lane_candidate {
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_payload_vector_lane_fallback();
            }
            return self
                .memory_map
                .copy_direct_safe_bulk_value(scalar_surface, access_width, member_payload.transfer_count());
        }

        self.execute_serial_bulk_copy_lane_chunks(member_payload, access_width)?;
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_vector_lane_commit(u64::from(member_payload.transfer_byte_count()));
        Ok(())
    }

    fn serial_bulk_fill_lane_chunks_are_direct_safe(
        &self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        for chunk in SerialBulkVectorLaneChunks::new(member_payload.vector_lane_plan()) {
            let Some(chunk_transfer_count) = serial_bulk_vector_lane_chunk_transfer_count(chunk.byte_count, access_width) else {
                return false;
            };
            let Some(destination_address) = member_payload
                .destination_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            if self
                .memory_map
                .direct_safe_bulk_fill_surface(destination_address, access_width, chunk_transfer_count)
                .is_none()
            {
                return false;
            }
        }

        true
    }

    fn serial_bulk_copy_lane_chunks_are_direct_safe(
        &self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        for chunk in SerialBulkVectorLaneChunks::new(member_payload.vector_lane_plan()) {
            let Some(chunk_transfer_count) = serial_bulk_vector_lane_chunk_transfer_count(chunk.byte_count, access_width) else {
                return false;
            };
            let Some(source_address) = member_payload
                .source_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            let Some(destination_address) = member_payload
                .destination_start_address()
                .checked_add(chunk.byte_offset)
            else {
                return false;
            };
            if self
                .memory_map
                .direct_safe_bulk_copy_surface(source_address, destination_address, access_width, chunk_transfer_count)
                .is_none()
            {
                return false;
            }
        }

        true
    }

    fn execute_serial_bulk_fill_lane_chunks(
        &mut self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        for chunk in SerialBulkVectorLaneChunks::new(member_payload.vector_lane_plan()) {
            let chunk_transfer_count = serial_bulk_vector_lane_chunk_transfer_count(chunk.byte_count, access_width)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk fill vector lane chunk is not access-width aligned"))?;
            let destination_address = member_payload
                .destination_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk fill vector lane destination address overflowed"))?;
            let surface = self
                .memory_map
                .direct_safe_bulk_fill_surface(destination_address, access_width, chunk_transfer_count)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk fill vector lane surface became unavailable"))?;
            self.memory_map
                .fill_direct_safe_bulk_value(surface, access_width, chunk_transfer_count, member_payload.fill_value())?;
        }

        Ok(())
    }

    fn execute_serial_bulk_copy_lane_chunks(
        &mut self,
        member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        for chunk in SerialBulkVectorLaneChunks::new(member_payload.vector_lane_plan()) {
            let chunk_transfer_count = serial_bulk_vector_lane_chunk_transfer_count(chunk.byte_count, access_width)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk copy vector lane chunk is not access-width aligned"))?;
            let source_address = member_payload
                .source_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk copy vector lane source address overflowed"))?;
            let destination_address = member_payload
                .destination_start_address()
                .checked_add(chunk.byte_offset)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk copy vector lane destination address overflowed"))?;
            let surface = self
                .memory_map
                .direct_safe_bulk_copy_surface(source_address, destination_address, access_width, chunk_transfer_count)
                .ok_or_else(|| DolrusError::new("gba machine serial bulk copy vector lane surface became unavailable"))?;
            self.memory_map
                .copy_direct_safe_bulk_value(surface, access_width, chunk_transfer_count)?;
        }

        Ok(())
    }

    fn invalidate_serial_bulk_destination_range(
        &mut self,
        destination_start_address: u32,
        access_width: emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
    ) -> Result<(), DolrusError> {
        let access_byte_width = u32::from(access_width.byte_count());
        for transfer_ordinal in 0..transfer_count {
            let destination_address = destination_start_address
                .checked_add(transfer_ordinal.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine serial bulk memory destination invalidation address overflowed"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, access_width);
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SerialBulkVectorLaneChunk {
    byte_offset: u32,
    byte_count: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SerialBulkVectorLaneChunks {
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    lane_index: u32,
    emitted_tail: bool,
}

impl SerialBulkVectorLaneChunks {
    const fn new(vector_lane_plan: EffectGraphPreparedVectorLanePlan) -> Self {
        Self {
            vector_lane_plan,
            lane_index: 0,
            emitted_tail: false,
        }
    }
}

impl Iterator for SerialBulkVectorLaneChunks {
    type Item = SerialBulkVectorLaneChunk;

    fn next(&mut self) -> Option<Self::Item> {
        if self.lane_index < self.vector_lane_plan.full_lane_count() {
            let byte_offset = self
                .lane_index
                .checked_mul(u32::from(self.vector_lane_plan.lane_byte_width()))?;
            self.lane_index = self.lane_index.saturating_add(1);
            return Some(SerialBulkVectorLaneChunk {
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
        Some(SerialBulkVectorLaneChunk {
            byte_offset,
            byte_count: u32::from(self.vector_lane_plan.tail_byte_count()),
        })
    }
}

fn serial_bulk_fill_vector_lane_plan_is_usable(
    member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    serial_bulk_vector_lane_plan_is_usable(
        member_payload.vector_lane_plan(),
        EffectGraphPreparedVectorLaneKind::Fill,
        access_width,
        u64::from(member_payload.transfer_byte_count()),
    )
}

fn serial_bulk_copy_vector_lane_plan_is_usable(
    member_payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> bool {
    serial_bulk_vector_lane_plan_is_usable(
        member_payload.vector_lane_plan(),
        EffectGraphPreparedVectorLaneKind::Copy,
        access_width,
        u64::from(member_payload.transfer_byte_count()),
    )
}

fn serial_bulk_vector_lane_plan_is_usable(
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

const fn serial_bulk_vector_lane_chunk_transfer_count(
    chunk_byte_count: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> Option<u32> {
    let access_byte_width = access_width.byte_count();
    if chunk_byte_count == 0 || chunk_byte_count % access_byte_width != 0 {
        return None;
    }
    Some(chunk_byte_count / access_byte_width)
}

const fn serial_bulk_member_unavailable_surface_reject_reason(
    payload_kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind
) -> GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason {
    match payload_kind {
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => {
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableFillSurface
        }
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => {
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableCopySurface
        }
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => {
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnsupportedNoopMember
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_common_effect_graph::{EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupMemberPayloadRef};

    use super::GbaMachine;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_payload::{
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
    };
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_executor::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;
    use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason;

    #[test]
    fn serial_bulk_memory_commit_executes_fill_and_copy_members_in_order() {
        let mut machine = GbaMachine::new().expect("machine should initialize");
        machine
            .memory_map
            .store_common_mapped_value(0x0200_0040, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
            .expect("source word write should succeed");
        machine
            .memory_map
            .store_common_mapped_value(0x0200_0044, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)
            .expect("source word write should succeed");
        let plan = test_serial_bulk_plan([
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(0x0800_0100, 8, 0x0200_0000, 0xAABB_CCDD, 4, 2),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(0x0800_0104, 8, 0x0200_0040, 0x0300_0000, 4, 2, 2),
        ]);

        let outcome = machine
            .execute_prepared_effect_group_serial_bulk_memory_plan(plan, true)
            .expect("serial bulk commit should not error");

        assert!(outcome.is_completed());
        assert_eq!(outcome.member_count(), 2);
        assert_eq!(machine.memory_map.read_word(0x0200_0000).unwrap(), 0xAABB_CCDD);
        assert_eq!(machine.memory_map.read_word(0x0200_0004).unwrap(), 0xAABB_CCDD);
        assert_eq!(machine.memory_map.read_word(0x0300_0000).unwrap(), 0x1122_3344);
        assert_eq!(machine.memory_map.read_word(0x0300_0004).unwrap(), 0x5566_7788);
    }

    #[test]
    fn serial_bulk_memory_commit_rejects_unavailable_fill_surface_without_writing() {
        let mut machine = GbaMachine::new().expect("machine should initialize");
        let plan =
            test_serial_bulk_plan([GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(0x0800_0100, 8, 0x0500_0000, 0xAABB_CCDD, 4, 2)]);

        let outcome = machine
            .execute_prepared_effect_group_serial_bulk_memory_plan(plan, true)
            .expect("serial bulk commit should not error");

        assert!(outcome.is_rejected());
        assert_eq!(
            outcome.reject_reason(),
            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnavailableFillSurface
        );
        assert_eq!(machine.memory_map.read_word(0x0200_0000).unwrap(), 0);
    }

    fn test_serial_bulk_plan<const MEMBER_COUNT: usize>(
        payloads: [GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload; MEMBER_COUNT]
    ) -> crate::gba_machine::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan {
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        for payload in payloads {
            group.append_serial_member(
                EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(payload.instruction_address()), 1),
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(payload),
                &[EffectGraphEffectFootprint::memory_write(
                    u64::from(payload.destination_start_address()),
                    u64::from(payload.transfer_byte_count()),
                )],
            );
        }

        GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(group.serial_handoff()).expect("serial bulk plan should build")
    }
}
