use emulation_common_effect_graph::EffectGraphBulkMemoryPlan;

use super::GbaMachine;
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiBulkMemoryPlanExecutionResult {
    Fallback,
}

impl GbaMachine {
    pub(super) fn try_execute_guarded_active_tail_bulk_memory_plan(
        &mut self,
        plan: EffectGraphBulkMemoryPlan,
        guard_snapshot: GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot,
    ) -> GbaMachineArm7tdmiBulkMemoryPlanExecutionResult {
        let _source_start_address = guard_snapshot.source_start_address();
        let _destination_start_address = guard_snapshot.destination_start_address();
        let _data_value = guard_snapshot.data_value();
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_candidate(plan, guard_snapshot.transfer_byte_count());
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback();

        GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_common_effect_graph::{
        EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };

    #[test]
    fn guarded_bulk_plan_execution_records_candidate_then_fallback() {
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

        assert_eq!(
            machine.try_execute_guarded_active_tail_bulk_memory_plan(plan, guard_snapshot),
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback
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
        assert_eq!(counters.runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(), 1);
    }

    fn bulk_fill_plan() -> EffectGraphBulkMemoryPlan {
        let rom_bytes = [0u8; 16];
        let execution_snapshot = emulation_common_effect_graph::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let report = build_effect_graph_audit(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, None, 1, 2, 4, 4),
        ]);
        let bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &report, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&bundle, &contracts);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill effect block");

        *plans.plan(plans.plan_handle_for_effect_block(effect_block_handle))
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
}
