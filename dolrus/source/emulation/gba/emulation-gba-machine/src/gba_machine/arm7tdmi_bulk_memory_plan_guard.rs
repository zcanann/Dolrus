use emulation_common_effect_graph_representations::{EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind};

use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason;

use super::GbaMachine;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot {
    source_start_address: Option<u32>,
    destination_start_address: Option<u32>,
    data_value: Option<u32>,
    transfer_byte_count: u64,
}

impl GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot {
    const fn new(
        source_start_address: Option<u32>,
        destination_start_address: Option<u32>,
        data_value: Option<u32>,
        transfer_byte_count: u64,
    ) -> Self {
        Self {
            source_start_address,
            destination_start_address,
            data_value,
            transfer_byte_count,
        }
    }

    pub(super) const fn source_start_address(self) -> Option<u32> {
        self.source_start_address
    }

    pub(super) const fn destination_start_address(self) -> Option<u32> {
        self.destination_start_address
    }

    pub(super) const fn data_value(self) -> Option<u32> {
        self.data_value
    }

    pub(super) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiBulkMemoryPlanGuardResult {
    NoPlan,
    Pass(GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot),
    Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason),
}

impl GbaMachine {
    pub(super) fn guard_active_tail_bulk_memory_plan(
        &self,
        plan: EffectGraphBulkMemoryPlan,
    ) -> GbaMachineArm7tdmiBulkMemoryPlanGuardResult {
        if plan.is_noop() {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan;
        }

        let guard_plan = plan.guard_plan();
        if guard_plan.required_register_invariant_mask() & !guard_plan.dynamic_register_mask() != 0 {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::UnsupportedRegisterMask);
        }

        match plan.kind() {
            EffectGraphBulkMemoryPlanKind::Noop => GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan,
            EffectGraphBulkMemoryPlanKind::Fill => self.guard_active_tail_bulk_fill_plan(plan),
            EffectGraphBulkMemoryPlanKind::Copy => self.guard_active_tail_bulk_copy_plan(plan),
        }
    }

    fn guard_active_tail_bulk_fill_plan(
        &self,
        plan: EffectGraphBulkMemoryPlan,
    ) -> GbaMachineArm7tdmiBulkMemoryPlanGuardResult {
        let Some(destination_base_register_index) = plan.destination_base_register_index() else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::MissingAddressRegister);
        };
        let Some(data_register_index) = plan.data_register_index() else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::MissingDataRegister);
        };

        let Some(destination_start_address) =
            self.read_bulk_memory_plan_register_start_address(destination_base_register_index, plan.destination_start_offset())
        else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::RegisterReadFailed);
        };
        if !bulk_memory_plan_address_range_fits(destination_start_address, plan.transfer_byte_count()) {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow);
        }
        let Some(data_value) = self.read_bulk_memory_plan_register(data_register_index) else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::RegisterReadFailed);
        };

        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot::new(
            None,
            Some(destination_start_address),
            Some(data_value),
            plan.transfer_byte_count(),
        ))
    }

    fn guard_active_tail_bulk_copy_plan(
        &self,
        plan: EffectGraphBulkMemoryPlan,
    ) -> GbaMachineArm7tdmiBulkMemoryPlanGuardResult {
        let Some(source_base_register_index) = plan.source_base_register_index() else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::MissingAddressRegister);
        };
        let Some(destination_base_register_index) = plan.destination_base_register_index() else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::MissingAddressRegister);
        };
        let Some(data_register_index) = plan.data_register_index() else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::MissingDataRegister);
        };

        let Some(source_start_address) = self.read_bulk_memory_plan_register_start_address(source_base_register_index, plan.source_start_offset()) else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::RegisterReadFailed);
        };
        let Some(destination_start_address) =
            self.read_bulk_memory_plan_register_start_address(destination_base_register_index, plan.destination_start_offset())
        else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::RegisterReadFailed);
        };
        if !bulk_memory_plan_address_range_fits(source_start_address, plan.transfer_byte_count())
            || !bulk_memory_plan_address_range_fits(destination_start_address, plan.transfer_byte_count())
        {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow);
        }
        let Some(data_value) = self.read_bulk_memory_plan_register(data_register_index) else {
            return GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::RegisterReadFailed);
        };

        GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(GbaMachineArm7tdmiBulkMemoryPlanGuardSnapshot::new(
            Some(source_start_address),
            Some(destination_start_address),
            Some(data_value),
            plan.transfer_byte_count(),
        ))
    }

    fn read_bulk_memory_plan_register_start_address(
        &self,
        register_index: u8,
        start_offset: u32,
    ) -> Option<u32> {
        self.read_bulk_memory_plan_register(register_index)?
            .checked_add(start_offset)
    }

    fn read_bulk_memory_plan_register(
        &self,
        register_index: u8,
    ) -> Option<u32> {
        self.arm7tdmi_register_file
            .read_register(usize::from(register_index))
            .ok()
    }
}

fn bulk_memory_plan_address_range_fits(
    start_address: u32,
    transfer_byte_count: u64,
) -> bool {
    let Some(last_transfer_byte_offset) = transfer_byte_count.checked_sub(1) else {
        return false;
    };
    let Ok(last_transfer_byte_offset) = u32::try_from(last_transfer_byte_offset) else {
        return false;
    };
    start_address.checked_add(last_transfer_byte_offset).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_common_effect_graph_pipeline::{
        EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };

    #[test]
    fn noop_plan_returns_no_guard_work() {
        let machine = GbaMachine::new().unwrap();

        assert_eq!(
            machine.guard_active_tail_bulk_memory_plan(EffectGraphBulkMemoryPlan::default()),
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan
        );
    }

    #[test]
    fn fill_plan_guard_reads_destination_and_data_registers() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, 0x0200_0040)?;
                register_file.write_register(2, 0x1122_3344)
            })
            .unwrap();

        let GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(snapshot) = machine.guard_active_tail_bulk_memory_plan(bulk_fill_plan()) else {
            panic!("expected fill guard pass");
        };

        assert_eq!(snapshot.source_start_address(), None);
        assert_eq!(snapshot.destination_start_address(), Some(0x0200_0040));
        assert_eq!(snapshot.data_value(), Some(0x1122_3344));
        assert_eq!(snapshot.transfer_byte_count(), 8);
    }

    #[test]
    fn fill_plan_guard_rejects_address_range_overflow() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .with_arm7tdmi_register_file_mut(|register_file| {
                register_file.write_register(1, 0xFFFF_FFFC)?;
                register_file.write_register(2, 0x1122_3344)
            })
            .unwrap();

        assert_eq!(
            machine.guard_active_tail_bulk_memory_plan(bulk_fill_plan()),
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(GbaMachineArm7tdmiBulkMemoryPlanGuardFailReason::AddressRangeOverflow)
        );
    }

    fn bulk_fill_plan() -> EffectGraphBulkMemoryPlan {
        let rom_bytes = [0u8; 16];
        let execution_snapshot = emulation_common_effect_graph_representations::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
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
