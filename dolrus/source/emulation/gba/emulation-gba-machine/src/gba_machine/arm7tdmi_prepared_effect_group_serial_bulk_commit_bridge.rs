use common_errors::DolrusError;
use emulation_common_effect_graph::{EffectGraphBulkMemoryPlanFootprints, EffectGraphPreparedEffectGroupMemberPayloadRef};

use super::GbaMachine;
use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload;
use super::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
use super::arm7tdmi_prepared_effect_group_serial_executor::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;

impl GbaMachine {
    pub(super) fn execute_prepared_bulk_serial_memory_commit(
        &mut self,
        member_payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        executable_payload: GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
        footprints: EffectGraphBulkMemoryPlanFootprints,
        record_active_tail_bridge_counters: bool,
    ) -> Result<(), DolrusError> {
        if record_active_tail_bridge_counters {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt();
        }
        let mut serial_build_plan = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        let append_outcome = serial_build_plan.append_serial_member(member_payload_ref, executable_payload, &footprints.footprints());
        if append_outcome.is_rejected() {
            return Err(DolrusError::new(format!(
                "gba machine prepared bulk serial commit rejected its single member group: {:?}",
                append_outcome.kind()
            )));
        }
        let serial_bulk_execution_plan = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(serial_build_plan.serial_handoff())
            .ok_or_else(|| DolrusError::new("gba machine prepared bulk serial commit failed to build a bulk execution plan"))?;
        let execution_outcome = self.execute_prepared_effect_group_serial_bulk_memory_plan(serial_bulk_execution_plan, true)?;
        if execution_outcome.is_rejected() {
            if record_active_tail_bridge_counters {
                self.arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject(execution_outcome.reject_reason());
            }
            return Err(DolrusError::new(format!(
                "gba machine prepared bulk serial commit rejected execution: {:?}",
                execution_outcome.reject_reason()
            )));
        }
        if record_active_tail_bridge_counters {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed();
        }

        Ok(())
    }
}
