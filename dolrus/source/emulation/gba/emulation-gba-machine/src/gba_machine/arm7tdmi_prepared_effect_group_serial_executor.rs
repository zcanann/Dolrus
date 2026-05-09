use emulation_common_effect_graph::EffectGraphPreparedEffectGroupMemberPayloadKind;

use super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
};
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan;
use super::arm7tdmi_prepared_effect_group_serial_decision::GbaMachineArm7tdmiPreparedEffectGroupSerialDecision;
use super::arm7tdmi_prepared_effect_group_serial_handoff::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;
use super::arm7tdmi_prepared_effect_group_serial_summary::GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary;

pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;

impl GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor {
    pub(crate) fn decide_handoff(handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
        GbaMachineArm7tdmiPreparedEffectGroupSerialDecision::from_summary(Self::summarize_handoff(handoff))
    }

    pub(crate) fn try_build_bulk_execution_plan(
        handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff
    ) -> Option<GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan> {
        let decision = Self::decide_handoff(handoff);
        if !decision.can_execute_bulk_memory() {
            return None;
        }

        GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan::from_summary_and_handoff(decision.summary(), handoff)
    }

    pub(crate) fn summarize_handoff(handoff: GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
        if !handoff.can_execute_serially() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary::default();
        }

        let snapshot = handoff.snapshot();
        let mut summary = GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
            member_count: handoff.member_count(),
            ..GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary::default()
        };
        for member_ordinal in 0..usize::from(summary.member_count()) {
            let payload_ref = snapshot.member_payload_ref(member_ordinal);
            let executable_payload = handoff.executable_payload(member_ordinal);
            summary.source_instruction_count = summary
                .source_instruction_count
                .saturating_add(u32::from(payload_ref.source_instruction_count()));
            match executable_payload {
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::BulkMemory(payload) => {
                    summary.bulk_memory_member_count = summary.bulk_memory_member_count.saturating_add(1);
                    summary.bulk_memory_transfer_byte_count = summary
                        .bulk_memory_transfer_byte_count
                        .saturating_add(u64::from(payload.transfer_byte_count()));
                    summary.bulk_memory_instruction_address_sum = summary
                        .bulk_memory_instruction_address_sum
                        .saturating_add(u64::from(payload.instruction_address()));
                    match payload.kind() {
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => {
                            summary.bulk_memory_fill_member_count = summary.bulk_memory_fill_member_count.saturating_add(1);
                        }
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => {
                            summary.bulk_memory_copy_member_count = summary.bulk_memory_copy_member_count.saturating_add(1);
                        }
                        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => {
                            summary.unsupported_payload_member_count = summary.unsupported_payload_member_count.saturating_add(1);
                        }
                    }
                }
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop if payload_ref.kind() == EffectGraphPreparedEffectGroupMemberPayloadKind::Noop => {
                    summary.noop_payload_member_count = summary.noop_payload_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop => {
                    summary.unsupported_payload_member_count = summary.unsupported_payload_member_count.saturating_add(1);
                }
            }
        }

        summary
    }
}

#[cfg(test)]
mod tests {
    use super::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_payload::{
        GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind,
        GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
    };
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_bulk_execution_sink::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_decision::GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind;
    use crate::gba_machine::arm7tdmi_prepared_effect_group_serial_handoff::GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff;
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_common_effect_graph::{
        EffectGraphEffectFootprint, EffectGraphPreparedEffectGroupBackendChoice, EffectGraphPreparedEffectGroupBackendChoiceKind,
        EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
    };

    #[test]
    fn serial_handoff_defaults_to_noop() {
        let handoff = GbaMachineArm7tdmiPreparedEffectGroupSerialHandoff::default();

        assert!(handoff.is_noop());
        assert!(!handoff.can_execute_serially());
        assert_eq!(
            EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(handoff.snapshot()).kind(),
            EffectGraphPreparedEffectGroupBackendChoiceKind::Noop
        );
        assert_eq!(handoff.member_count(), 0);
    }

    #[test]
    fn serial_handoff_preserves_snapshot_payloads_and_backend_choice() {
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 2),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop,
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 2),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::Noop,
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = group.serial_handoff();
        let second_member_payload_ref = handoff.snapshot().member_payload_ref(1);

        assert!(handoff.can_execute_serially());
        assert_eq!(
            EffectGraphPreparedEffectGroupBackendChoice::from_snapshot(handoff.snapshot()).kind(),
            EffectGraphPreparedEffectGroupBackendChoiceKind::ParallelCandidateRegion
        );
        assert_eq!(handoff.member_count(), 2);
        assert_eq!(second_member_payload_ref.kind(), EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory);
        assert_eq!(second_member_payload_ref.payload_identity(), 0x0800_0104);
        assert_eq!(second_member_payload_ref.source_instruction_count(), 2);
    }

    #[test]
    fn serial_executor_summary_walks_handoff_members_in_order() {
        let mut group = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0100, 3),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                0x0800_0100,
                12,
                0x0200_0000,
                0x0000_00ab,
                4,
                3,
            )),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)],
        );
        group.append_serial_member(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(0x0800_0104, 4),
            GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(
                0x0800_0104,
                16,
                0x0200_0040,
                0x0200_0080,
                4,
                4,
                2,
            )),
            &[EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)],
        );

        let handoff = group.serial_handoff();
        let summary = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::summarize_handoff(handoff);
        let decision = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::decide_handoff(handoff);
        let bulk_execution_plan =
            GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(handoff).expect("expected executable bulk memory handoff");
        let bulk_execution_outcome = GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink::execute_plan(bulk_execution_plan);

        assert_eq!(summary.member_count(), 2);
        assert_eq!(summary.source_instruction_count(), 7);
        assert_eq!(summary.bulk_memory_member_count(), 2);
        assert_eq!(summary.bulk_memory_fill_member_count(), 1);
        assert_eq!(summary.bulk_memory_copy_member_count(), 1);
        assert_eq!(summary.bulk_memory_transfer_byte_count(), 28);
        assert_eq!(summary.bulk_memory_instruction_address_sum(), 0x1000_0204);
        assert_eq!(summary.noop_payload_member_count(), 0);
        assert_eq!(summary.unsupported_payload_member_count(), 0);
        assert!(summary.all_members_are_executable_bulk_memory());
        assert_eq!(decision.kind(), GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory);
        assert!(decision.can_execute_bulk_memory());
        assert_eq!(decision.summary(), summary);
        assert_eq!(bulk_execution_plan.member_count(), 2);
        assert_eq!(bulk_execution_plan.fill_member_count(), 1);
        assert_eq!(bulk_execution_plan.copy_member_count(), 1);
        assert_eq!(bulk_execution_plan.source_instruction_count(), 7);
        assert_eq!(bulk_execution_plan.payload_transfer_byte_count(), 28);
        assert_eq!(
            bulk_execution_plan.member_payload(0).kind(),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill
        );
        assert_eq!(bulk_execution_plan.member_payload(0).instruction_address(), 0x0800_0100);
        assert_eq!(bulk_execution_plan.member_payload(0).transfer_byte_count(), 12);
        assert!(bulk_execution_plan.member_payload(0).has_lowered_operands());
        assert_eq!(
            bulk_execution_plan
                .member_payload(0)
                .destination_start_address(),
            0x0200_0000
        );
        assert_eq!(bulk_execution_plan.member_payload(0).fill_value(), 0x0000_00ab);
        assert_eq!(bulk_execution_plan.member_payload(0).access_byte_width(), 4);
        assert_eq!(bulk_execution_plan.member_payload(0).access_width(), Some(Arm7tdmiMemoryAccessWidth::Word));
        assert_eq!(bulk_execution_plan.member_payload(0).transfer_count(), 3);
        assert_eq!(
            bulk_execution_plan.member_payload(1).kind(),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy
        );
        assert_eq!(bulk_execution_plan.member_payload(1).instruction_address(), 0x0800_0104);
        assert_eq!(bulk_execution_plan.member_payload(1).transfer_byte_count(), 16);
        assert!(bulk_execution_plan.member_payload(1).has_lowered_operands());
        assert_eq!(bulk_execution_plan.member_payload(1).source_start_address(), 0x0200_0040);
        assert_eq!(
            bulk_execution_plan
                .member_payload(1)
                .destination_start_address(),
            0x0200_0080
        );
        assert_eq!(bulk_execution_plan.member_payload(1).access_byte_width(), 4);
        assert_eq!(bulk_execution_plan.member_payload(1).access_width(), Some(Arm7tdmiMemoryAccessWidth::Word));
        assert_eq!(bulk_execution_plan.member_payload(1).transfer_count(), 4);
        assert_eq!(bulk_execution_plan.member_payload(1).data_register_index(), Some(2));
        assert_eq!(
            bulk_execution_plan.member_payload(2),
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::default()
        );
        assert!(bulk_execution_outcome.is_completed());
        assert_eq!(bulk_execution_outcome.member_count(), 2);
        assert_eq!(bulk_execution_outcome.fill_member_count(), 1);
        assert_eq!(bulk_execution_outcome.copy_member_count(), 1);
        assert_eq!(bulk_execution_outcome.source_instruction_count(), 7);
        assert_eq!(bulk_execution_outcome.transfer_byte_count(), 28);
    }
}
