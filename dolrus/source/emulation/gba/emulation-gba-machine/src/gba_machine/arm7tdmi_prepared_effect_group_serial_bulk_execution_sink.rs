use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_outcome::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome;
use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason;

pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink;

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionSink {
    pub(crate) fn execute_plan(
        plan: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan
    ) -> GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
        if plan.member_count() == 0 {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::EmptyPlan,
            );
        }
        let planned_payload_member_count = plan
            .fill_member_count()
            .saturating_add(plan.copy_member_count());
        if planned_payload_member_count != plan.member_count() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::PayloadMemberCountMismatch,
            );
        }

        let mut member_count = 0u8;
        let mut fill_member_count = 0u8;
        let mut copy_member_count = 0u8;
        let mut transfer_byte_count = 0u64;

        for member_ordinal in 0..usize::from(plan.member_count()) {
            let member_payload = plan.member_payload(member_ordinal);
            if !member_payload.has_lowered_operands() {
                return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                    GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::MissingLoweredOperands,
                );
            }
            let Some(_access_width) = member_payload.access_width() else {
                return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                    GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnsupportedAccessWidth,
                );
            };
            if !member_payload.has_valid_transfer_shape() {
                return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                    GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::InvalidTransferShape,
                );
            }
            let _access_byte_width = member_payload.access_byte_width();
            let _transfer_count = member_payload.transfer_count();
            match member_payload.kind() {
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill => {
                    let _destination_start_address = member_payload.destination_start_address();
                    let _fill_value = member_payload.fill_value();
                    fill_member_count = fill_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy => {
                    let _source_start_address = member_payload.source_start_address();
                    let _destination_start_address = member_payload.destination_start_address();
                    if member_payload.data_register_index().is_none() {
                        return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                            GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::MissingCopyDataRegister,
                        );
                    }
                    copy_member_count = copy_member_count.saturating_add(1);
                }
                GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Noop => {
                    return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                        GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::UnsupportedNoopMember,
                    );
                }
            }

            member_count = member_count.saturating_add(1);
            transfer_byte_count = transfer_byte_count.saturating_add(u64::from(member_payload.transfer_byte_count()));
        }
        if transfer_byte_count != plan.payload_transfer_byte_count() {
            return GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome::rejected(
                GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::TransferByteCountMismatch,
            );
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
