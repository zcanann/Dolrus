use common_errors::DolrusError;
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlanFootprints, EffectGraphPreparedEffectGroupMemberPayloadKind, EffectGraphPreparedEffectGroupMemberPayloadRef,
};

use super::GbaMachine;
use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload;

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
        if member_payload_ref.kind() != EffectGraphPreparedEffectGroupMemberPayloadKind::BulkMemory
            || member_payload_ref.source_instruction_count() == 0
            || footprints.has_barrier()
        {
            return Err(DolrusError::new(
                "gba machine prepared bulk direct commit received an invalid single member contract",
            ));
        }
        let GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::BulkMemory(member_payload) = executable_payload else {
            return Err(DolrusError::new("gba machine prepared bulk direct commit received a non-bulk payload"));
        };
        if let Some(reject_reason) = self.prepared_effect_group_single_bulk_memory_payload_reject_reason(member_payload) {
            if record_active_tail_bridge_counters {
                self.arm7tdmi_performance_counters
                    .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject(reject_reason);
            }
            return Err(DolrusError::new(format!(
                "gba machine prepared bulk direct commit rejected execution: {:?}",
                reject_reason
            )));
        }
        self.execute_prepared_effect_group_single_bulk_memory_payload(member_payload)?;
        if record_active_tail_bridge_counters {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed();
        }

        Ok(())
    }
}
