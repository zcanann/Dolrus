use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_outcome::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan;

pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink;

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink {
    pub(crate) fn execute_plan(
        plan: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan
    ) -> GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
        if plan.member_count() == 0 {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::default();
        }
        let planned_payload_member_count = plan
            .fill_member_count()
            .saturating_add(plan.copy_member_count());
        if planned_payload_member_count != plan.member_count() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::default();
        }

        let mut member_count = 0u8;
        let mut fill_member_count = 0u8;
        let mut copy_member_count = 0u8;
        let mut transfer_byte_count = 0u64;

        for member_ordinal in 0..usize::from(plan.member_count()) {
            let member_payload = plan.member_payload(member_ordinal);
            match member_payload.kind() {
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => {
                    fill_member_count = fill_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => {
                    copy_member_count = copy_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => {
                    return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::default();
                }
            }

            member_count = member_count.saturating_add(1);
            transfer_byte_count = transfer_byte_count.saturating_add(u64::from(member_payload.transfer_byte_count()));
        }
        if transfer_byte_count != plan.payload_transfer_byte_count() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::default();
        }

        GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::completed(
            member_count,
            fill_member_count,
            copy_member_count,
            plan.source_instruction_count(),
            transfer_byte_count,
        )
    }
}
