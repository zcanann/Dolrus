use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_common_effect_graph::{EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind};
use emulation_gba_memory::GbaMemoryMapDirectSafeBulkFillSurface;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillExecution {
    surface: GbaMemoryMapDirectSafeBulkFillSurface,
    access_width: Arm7tdmiMemoryAccessWidth,
    destination_start_address: u32,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_value: u32,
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

    pub(super) const fn data_value(self) -> u32 {
        self.data_value
    }

    pub(super) fn try_build_run_contract(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkFillRunContract> {
        let consumed_op_count = u16::try_from(self.transfer_count).ok()?;
        let next_tail_cursor = active_block_tail_cursor.trusted_next_tail_cursor_after_op_count(consumed_op_count)?;
        Some(GbaMachineArm7tdmiPreparedBulkFillRunContract {
            first_tail_cursor: active_block_tail_cursor,
            prepared_fill: self,
            next_tail_cursor,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillRunContract {
    first_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
}

impl GbaMachineArm7tdmiPreparedBulkFillRunContract {
    pub(super) const fn first_tail_cursor(self) -> GbaMachineArm7tdmiActiveBlockTailCursor {
        self.first_tail_cursor
    }

    pub(super) const fn prepared_fill(self) -> GbaMachineArm7tdmiPreparedBulkFillExecution {
        self.prepared_fill
    }

    pub(super) const fn executed_instruction_count(self) -> u32 {
        self.prepared_fill.transfer_count()
    }

    pub(super) const fn next_tail_cursor(self) -> Option<GbaMachineArm7tdmiActiveBlockTailCursor> {
        self.next_tail_cursor
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiBulkMemoryPlanExecutionResult {
    Fallback,
    PreparedFill(GbaMachineArm7tdmiPreparedBulkFillExecution),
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
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
    use emulation_common_effect_graph::{
        EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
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
        const ENTRY_ADDRESS: u32 = 0x0800_0000;
        const DESTINATION_ADDRESS: u32 = 0x0200_0040;
        const DATA_VALUE: u32 = 0x1122_3344;

        let plan = bulk_fill_plan();
        let mut machine = GbaMachine::new().unwrap();
        machine
            .load_cartridge_rom_bytes(&thumb_bulk_fill_test_rom())
            .unwrap();
        machine
            .warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(
                GbaMachineArm7tdmiRomBlockWarmupCandidate::new(ENTRY_ADDRESS, ArmExecutionMode::Thumb, 2).with_memory_effect_start(),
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
        let run_contract = prepared_fill
            .try_build_run_contract(active_tail_cursor)
            .expect("expected two-op fill contract to carry the trusted tail cursor");

        let run_step = machine
            .try_execute_prepared_bulk_fill_active_block_tail_run(run_contract, 64)
            .unwrap()
            .expect("expected prepared fill to execute inside the runtime budget");

        assert_eq!(run_step.executed_instruction_count(), 2);
        assert_eq!(run_step.next_tail_cursor(), None);
        assert_eq!(machine.memory_map.read_word(DESTINATION_ADDRESS).unwrap(), DATA_VALUE);
        assert_eq!(machine.memory_map.read_word(DESTINATION_ADDRESS + 4).unwrap(), DATA_VALUE);
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            ENTRY_ADDRESS + 8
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
                .runtime_safe_active_block_tail_bulk_memory_plan_execution_fallback_count(),
            0
        );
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

    fn thumb_bulk_fill_test_rom() -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x200];
        rom_bytes[0x0000..0x0002].copy_from_slice(&0x600A_u16.to_le_bytes());
        rom_bytes[0x0002..0x0004].copy_from_slice(&0x604A_u16.to_le_bytes());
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
