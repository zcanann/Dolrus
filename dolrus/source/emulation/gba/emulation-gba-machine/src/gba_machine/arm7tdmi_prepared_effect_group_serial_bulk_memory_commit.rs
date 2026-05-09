use common_errors::DolrusError;
use emulation_gba_memory::{GbaMemoryMapDirectSafeBulkCopySurface, GbaMemoryMapDirectSafeBulkFillSurface};

use super::GbaMachine;
use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind;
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
                    self.memory_map
                        .fill_direct_safe_bulk_value(surface, access_width, member_payload.transfer_count(), member_payload.fill_value())?;
                    self.invalidate_serial_bulk_destination_range(member_payload.destination_start_address(), access_width, member_payload.transfer_count())?;
                }
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkMemoryCommitSurface::Copy(surface) => {
                    self.memory_map
                        .copy_direct_safe_bulk_value(surface, access_width, member_payload.transfer_count())?;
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
