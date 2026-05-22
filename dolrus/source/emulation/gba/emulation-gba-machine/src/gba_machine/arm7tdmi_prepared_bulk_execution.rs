use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlanFootprints, EffectGraphPreparedEffectGroupMemberPayloadRef, EffectGraphPreparedVectorLanePlan,
};

use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_prepared_bulk_runtime_contract::GbaMachineArm7tdmiPreparedBulkRuntimeContract;
use super::arm7tdmi_prepared_effect_group_payload::{
    GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload, GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
};
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillExecution {
    access_width: Arm7tdmiMemoryAccessWidth,
    destination_start_address: u32,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_value: u32,
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    footprints: EffectGraphBulkMemoryPlanFootprints,
}

impl GbaMachineArm7tdmiPreparedBulkFillExecution {
    pub(super) const fn new(
        access_width: Arm7tdmiMemoryAccessWidth,
        destination_start_address: u32,
        transfer_count: u32,
        transfer_byte_count: u64,
        data_value: u32,
        vector_lane_plan: EffectGraphPreparedVectorLanePlan,
        footprints: EffectGraphBulkMemoryPlanFootprints,
    ) -> Self {
        Self {
            access_width,
            destination_start_address,
            transfer_count,
            transfer_byte_count,
            data_value,
            vector_lane_plan,
            footprints,
        }
    }

    pub(super) const fn access_width(&self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn destination_start_address(&self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(&self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(&self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_value(&self) -> u32 {
        self.data_value
    }

    pub(super) const fn vector_lane_plan(&self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(&self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        &self,
        instruction_address: u32,
    ) -> GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
        GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_fill(
                instruction_address,
                self.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                self.destination_start_address(),
                self.data_value(),
                self.access_width().byte_count() as u8,
                self.transfer_count(),
            )
            .with_vector_lane_plan(self.vector_lane_plan()),
        )
    }

    pub(super) fn try_build_run_contract(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkFillRunContract> {
        let runtime_contract =
            GbaMachineArm7tdmiPreparedBulkRuntimeContract::try_new(active_block_tail_cursor, u16::try_from(self.transfer_count).ok()?, max_cycle_count)?;
        Some(GbaMachineArm7tdmiPreparedBulkFillRunContract {
            runtime_contract,
            prepared_fill: self,
        })
    }

    pub(super) fn try_build_static_run_contract(
        self,
        static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        if static_contract.max_cycle_count() == 0 || self.transfer_count == 0 || u32::from(static_contract.op_count()) != self.transfer_count {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
            static_contract,
            prepared_fill: self,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkFillRunContract {
    runtime_contract: GbaMachineArm7tdmiPreparedBulkRuntimeContract,
    prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
}

impl GbaMachineArm7tdmiPreparedBulkFillRunContract {
    pub(super) const fn runtime_contract(&self) -> &GbaMachineArm7tdmiPreparedBulkRuntimeContract {
        &self.runtime_contract
    }

    pub(super) const fn prepared_fill(&self) -> &GbaMachineArm7tdmiPreparedBulkFillExecution {
        &self.prepared_fill
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
    static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
}

impl GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
    pub(super) const fn static_contract(&self) -> &GbaMachineArm7tdmiPreparedStaticEntryContract {
        &self.static_contract
    }

    pub(super) const fn prepared_fill(&self) -> &GbaMachineArm7tdmiPreparedBulkFillExecution {
        &self.prepared_fill
    }

    pub(super) const fn executed_instruction_count(&self) -> u32 {
        self.prepared_fill.transfer_count()
    }

    pub(crate) fn can_append_fill(
        self,
        next: Self,
    ) -> bool {
        let static_contract = self.static_contract();
        let next_static_contract = next.static_contract();
        let Ok(fallthrough_instruction_address) = static_contract.instruction_address_for_op_index(static_contract.op_count()) else {
            return false;
        };
        if static_contract.execution_mode() != next_static_contract.execution_mode()
            || fallthrough_instruction_address != next_static_contract.instruction_address()
        {
            return false;
        }

        let prepared_fill = self.prepared_fill();
        let next_prepared_fill = next.prepared_fill();
        if prepared_fill.access_width() != next_prepared_fill.access_width() || prepared_fill.data_value() != next_prepared_fill.data_value() {
            return false;
        }
        if prepared_fill.footprints().has_barrier()
            || next_prepared_fill.footprints().has_barrier()
            || prepared_fill.footprints().register_guard_footprint() != next_prepared_fill.footprints().register_guard_footprint()
        {
            return false;
        }

        let Ok(transfer_byte_count) = u32::try_from(prepared_fill.transfer_byte_count()) else {
            return false;
        };
        prepared_fill
            .destination_start_address()
            .checked_add(transfer_byte_count)
            == Some(next_prepared_fill.destination_start_address())
    }

    pub(super) fn try_append_fill(
        self,
        next: Self,
    ) -> Option<Self> {
        if !self.can_append_fill(next) {
            return None;
        }
        let prepared_fill = self.prepared_fill();
        let next_prepared_fill = next.prepared_fill();
        let transfer_count = prepared_fill
            .transfer_count()
            .checked_add(next_prepared_fill.transfer_count())?;
        let transfer_byte_count = prepared_fill
            .transfer_byte_count()
            .checked_add(next_prepared_fill.transfer_byte_count())?;
        let op_count = u16::try_from(transfer_count).ok()?;
        let static_contract = self
            .static_contract()
            .with_op_count_and_static_exit_program_counter(op_count, next.static_contract().static_exit_program_counter());
        let footprints = EffectGraphBulkMemoryPlanFootprints::fill(
            prepared_fill.footprints().register_guard_footprint(),
            u64::from(prepared_fill.destination_start_address()),
            transfer_byte_count,
        );
        let prepared_fill = GbaMachineArm7tdmiPreparedBulkFillExecution::new(
            prepared_fill.access_width(),
            prepared_fill.destination_start_address(),
            transfer_count,
            transfer_byte_count,
            prepared_fill.data_value(),
            EffectGraphPreparedVectorLanePlan::preferred_fill(transfer_byte_count),
            footprints,
        );
        prepared_fill.try_build_static_run_contract(static_contract)
    }

    pub(super) fn member_payload_ref(&self) -> Result<EffectGraphPreparedEffectGroupMemberPayloadRef, DolrusError> {
        Ok(EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(
            u64::from(self.static_contract.instruction_address()),
            self.source_instruction_count()?,
        ))
    }

    fn source_instruction_count(&self) -> Result<u16, DolrusError> {
        u16::try_from(self.executed_instruction_count())
            .map_err(|_| DolrusError::new("gba machine prepared static bulk fill source instruction count exceeded u16"))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract {
    Fill(GbaMachineArm7tdmiPreparedStaticBulkFillRunContract),
    Copy(GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract),
}

impl GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract {
    pub(crate) const fn as_fill(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkFillRunContract> {
        match self {
            Self::Fill(fill_run_contract) => Some(fill_run_contract),
            Self::Copy(_) => None,
        }
    }

    pub(crate) const fn as_copy(&self) -> Option<&GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        match self {
            Self::Fill(_) => None,
            Self::Copy(copy_run_contract) => Some(copy_run_contract),
        }
    }

    pub(super) const fn executed_instruction_count(&self) -> u32 {
        match self {
            Self::Fill(fill_run_contract) => fill_run_contract.executed_instruction_count(),
            Self::Copy(copy_run_contract) => copy_run_contract.executed_instruction_count(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkCopyExecution {
    access_width: Arm7tdmiMemoryAccessWidth,
    source_start_address: u32,
    destination_start_address: u32,
    transfer_count: u32,
    transfer_byte_count: u64,
    data_register_index: u8,
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    footprints: EffectGraphBulkMemoryPlanFootprints,
}

impl GbaMachineArm7tdmiPreparedBulkCopyExecution {
    pub(super) const fn new(
        access_width: Arm7tdmiMemoryAccessWidth,
        source_start_address: u32,
        destination_start_address: u32,
        transfer_count: u32,
        transfer_byte_count: u64,
        data_register_index: u8,
        vector_lane_plan: EffectGraphPreparedVectorLanePlan,
        footprints: EffectGraphBulkMemoryPlanFootprints,
    ) -> Self {
        Self {
            access_width,
            source_start_address,
            destination_start_address,
            transfer_count,
            transfer_byte_count,
            data_register_index,
            vector_lane_plan,
            footprints,
        }
    }

    pub(super) const fn access_width(&self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn source_start_address(&self) -> u32 {
        self.source_start_address
    }

    pub(super) const fn destination_start_address(&self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(&self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(&self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_register_index(&self) -> u8 {
        self.data_register_index
    }

    pub(super) const fn vector_lane_plan(&self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(&self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        &self,
        instruction_address: u32,
    ) -> GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
        GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload::bulk_memory(
            GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload::lowered_copy(
                instruction_address,
                self.transfer_byte_count().min(u64::from(u32::MAX)) as u32,
                self.source_start_address(),
                self.destination_start_address(),
                self.access_width().byte_count() as u8,
                self.transfer_count(),
                self.data_register_index(),
            )
            .with_vector_lane_plan(self.vector_lane_plan()),
        )
    }

    pub(super) fn try_build_run_contract(
        self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        max_cycle_count: u32,
    ) -> Option<GbaMachineArm7tdmiPreparedBulkCopyRunContract> {
        let transfer_count = u16::try_from(self.transfer_count).ok()?;
        let runtime_contract =
            GbaMachineArm7tdmiPreparedBulkRuntimeContract::try_new(active_block_tail_cursor, transfer_count.checked_mul(2)?, max_cycle_count)?;
        Some(GbaMachineArm7tdmiPreparedBulkCopyRunContract {
            runtime_contract,
            prepared_copy: self,
        })
    }

    pub(super) fn try_build_static_run_contract(
        self,
        static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract> {
        let expected_op_count = self.transfer_count.checked_mul(2)?;
        if static_contract.max_cycle_count() == 0 || self.transfer_count == 0 || u32::from(static_contract.op_count()) != expected_op_count {
            return None;
        }
        Some(GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
            static_contract,
            prepared_copy: self,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedBulkCopyRunContract {
    runtime_contract: GbaMachineArm7tdmiPreparedBulkRuntimeContract,
    prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
}

impl GbaMachineArm7tdmiPreparedBulkCopyRunContract {
    pub(super) const fn runtime_contract(&self) -> &GbaMachineArm7tdmiPreparedBulkRuntimeContract {
        &self.runtime_contract
    }

    pub(super) const fn prepared_copy(&self) -> &GbaMachineArm7tdmiPreparedBulkCopyExecution {
        &self.prepared_copy
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
    static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
}

impl GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
    pub(super) const fn static_contract(&self) -> &GbaMachineArm7tdmiPreparedStaticEntryContract {
        &self.static_contract
    }

    pub(super) const fn prepared_copy(&self) -> &GbaMachineArm7tdmiPreparedBulkCopyExecution {
        &self.prepared_copy
    }

    pub(super) const fn executed_instruction_count(&self) -> u32 {
        self.prepared_copy.transfer_count().saturating_mul(2)
    }

    pub(crate) fn can_append_copy(
        self,
        next: Self,
    ) -> bool {
        let static_contract = self.static_contract();
        let next_static_contract = next.static_contract();
        let Ok(fallthrough_instruction_address) = static_contract.instruction_address_for_op_index(static_contract.op_count()) else {
            return false;
        };
        if static_contract.execution_mode() != next_static_contract.execution_mode()
            || fallthrough_instruction_address != next_static_contract.instruction_address()
        {
            return false;
        }

        let prepared_copy = self.prepared_copy();
        let next_prepared_copy = next.prepared_copy();
        if prepared_copy.access_width() != next_prepared_copy.access_width() || prepared_copy.data_register_index() != next_prepared_copy.data_register_index()
        {
            return false;
        }
        if prepared_copy.footprints().has_barrier()
            || next_prepared_copy.footprints().has_barrier()
            || prepared_copy.footprints().register_guard_footprint() != next_prepared_copy.footprints().register_guard_footprint()
        {
            return false;
        }

        let Ok(transfer_byte_count) = u32::try_from(prepared_copy.transfer_byte_count()) else {
            return false;
        };
        prepared_copy
            .source_start_address()
            .checked_add(transfer_byte_count)
            == Some(next_prepared_copy.source_start_address())
            && prepared_copy
                .destination_start_address()
                .checked_add(transfer_byte_count)
                == Some(next_prepared_copy.destination_start_address())
    }

    pub(super) fn try_append_copy(
        self,
        next: Self,
    ) -> Option<Self> {
        if !self.can_append_copy(next) {
            return None;
        }
        let prepared_copy = self.prepared_copy();
        let next_prepared_copy = next.prepared_copy();
        let transfer_count = prepared_copy
            .transfer_count()
            .checked_add(next_prepared_copy.transfer_count())?;
        let transfer_byte_count = prepared_copy
            .transfer_byte_count()
            .checked_add(next_prepared_copy.transfer_byte_count())?;
        let expected_op_count = transfer_count.checked_mul(2)?;
        let op_count = u16::try_from(expected_op_count).ok()?;
        let static_contract = self
            .static_contract()
            .with_op_count_and_static_exit_program_counter(op_count, next.static_contract().static_exit_program_counter());
        let footprints = EffectGraphBulkMemoryPlanFootprints::copy(
            prepared_copy.footprints().register_guard_footprint(),
            u64::from(prepared_copy.source_start_address()),
            u64::from(prepared_copy.destination_start_address()),
            transfer_byte_count,
        );
        let prepared_copy = GbaMachineArm7tdmiPreparedBulkCopyExecution::new(
            prepared_copy.access_width(),
            prepared_copy.source_start_address(),
            prepared_copy.destination_start_address(),
            transfer_count,
            transfer_byte_count,
            prepared_copy.data_register_index(),
            EffectGraphPreparedVectorLanePlan::copy(transfer_byte_count, 16, 16, 16, false),
            footprints,
        );
        prepared_copy.try_build_static_run_contract(static_contract)
    }

    pub(super) fn member_payload_ref(&self) -> Result<EffectGraphPreparedEffectGroupMemberPayloadRef, DolrusError> {
        Ok(EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(
            u64::from(self.static_contract.instruction_address()),
            self.source_instruction_count()?,
        ))
    }

    fn source_instruction_count(&self) -> Result<u16, DolrusError> {
        u16::try_from(self.executed_instruction_count())
            .map_err(|_| DolrusError::new("gba machine prepared static bulk copy source instruction count exceeded u16"))
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::*;

    fn static_fill_run_contract(
        instruction_address: u32,
        static_exit_program_counter: u32,
        destination_start_address: u32,
        transfer_count: u32,
        data_value: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
        GbaMachineArm7tdmiPreparedBulkFillExecution::new(
            Arm7tdmiMemoryAccessWidth::Word,
            destination_start_address,
            transfer_count,
            u64::from(transfer_count) * u64::from(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
            data_value,
            EffectGraphPreparedVectorLanePlan::noop(),
            EffectGraphBulkMemoryPlanFootprints::default(),
        )
        .try_build_static_run_contract(GbaMachineArm7tdmiPreparedStaticEntryContract::new(
            instruction_address,
            ArmExecutionMode::Thumb,
            64,
            u16::try_from(transfer_count).expect("test transfer count fits u16"),
            static_exit_program_counter,
        ))
        .expect("test fill run contract is valid")
    }

    fn static_copy_run_contract(
        instruction_address: u32,
        static_exit_program_counter: u32,
        source_start_address: u32,
        destination_start_address: u32,
        transfer_count: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
        let transfer_byte_count = u64::from(transfer_count) * u64::from(Arm7tdmiMemoryAccessWidth::Word.byte_count());
        GbaMachineArm7tdmiPreparedBulkCopyExecution::new(
            Arm7tdmiMemoryAccessWidth::Word,
            source_start_address,
            destination_start_address,
            transfer_count,
            transfer_byte_count,
            1,
            EffectGraphPreparedVectorLanePlan::noop(),
            EffectGraphBulkMemoryPlanFootprints::copy(
                emulation_common_effect_graph_representations::EffectGraphEffectFootprint::register_read(0b1110),
                u64::from(source_start_address),
                u64::from(destination_start_address),
                transfer_byte_count,
            ),
        )
        .try_build_static_run_contract(GbaMachineArm7tdmiPreparedStaticEntryContract::new(
            instruction_address,
            ArmExecutionMode::Thumb,
            64,
            u16::try_from(transfer_count.saturating_mul(2)).expect("test op count fits u16"),
            static_exit_program_counter,
        ))
        .expect("test copy run contract is valid")
    }

    #[test]
    fn adjacent_static_fill_run_contracts_can_append_when_data_and_destinations_are_contiguous() {
        let first = static_fill_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 2, 0xAABB_CCDD);
        let second = static_fill_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0008, 2, 0xAABB_CCDD);

        assert!(first.can_append_fill(second));
    }

    #[test]
    fn adjacent_static_fill_run_contracts_append_into_one_contiguous_fill() {
        let first = static_fill_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 2, 0xAABB_CCDD);
        let second = static_fill_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0008, 2, 0xAABB_CCDD);

        let appended = first
            .try_append_fill(second)
            .expect("adjacent compatible fills append");

        assert_eq!(appended.static_contract().instruction_address(), 0x0800_0000);
        assert_eq!(appended.static_contract().op_count(), 4);
        assert_eq!(appended.static_contract().static_exit_program_counter(), 0x0800_0008);
        assert_eq!(appended.prepared_fill().destination_start_address(), 0x0200_0000);
        assert_eq!(appended.prepared_fill().transfer_count(), 4);
        assert_eq!(appended.prepared_fill().transfer_byte_count(), 16);
        assert_eq!(appended.prepared_fill().data_value(), 0xAABB_CCDD);
        assert!(!appended.prepared_fill().vector_lane_plan().is_noop());
        assert_eq!(
            appended.prepared_fill().footprints().destination_footprint(),
            emulation_common_effect_graph_representations::EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)
        );
    }

    #[test]
    fn adjacent_static_fill_run_contracts_reject_noncontiguous_memory_or_different_data() {
        let first = static_fill_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 2, 0xAABB_CCDD);
        let memory_gap = static_fill_run_contract(0x0800_0004, 0x0800_0008, 0x0200_000C, 2, 0xAABB_CCDD);
        let different_data = static_fill_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0008, 2, 0x1122_3344);

        assert!(!first.can_append_fill(memory_gap));
        assert!(!first.can_append_fill(different_data));
    }

    #[test]
    fn static_bulk_memory_run_contract_reports_fill_shape() {
        let fill = static_fill_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 2, 0xAABB_CCDD);
        let run_contract = GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Fill(fill);

        assert_eq!(run_contract.as_fill(), Some(&fill));
        assert_eq!(run_contract.executed_instruction_count(), 2);
    }

    #[test]
    fn adjacent_static_copy_run_contracts_append_into_one_contiguous_copy() {
        let first = static_copy_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 0x0300_0000, 1);
        let second = static_copy_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0004, 0x0300_0004, 1);

        assert!(first.can_append_copy(second));
        let appended = first
            .try_append_copy(second)
            .expect("adjacent compatible copies append");

        assert_eq!(appended.static_contract().instruction_address(), 0x0800_0000);
        assert_eq!(appended.static_contract().op_count(), 4);
        assert_eq!(appended.static_contract().static_exit_program_counter(), 0x0800_0008);
        assert_eq!(appended.prepared_copy().source_start_address(), 0x0200_0000);
        assert_eq!(appended.prepared_copy().destination_start_address(), 0x0300_0000);
        assert_eq!(appended.prepared_copy().transfer_count(), 2);
        assert_eq!(appended.prepared_copy().transfer_byte_count(), 8);
        assert_eq!(
            appended.prepared_copy().footprints().source_footprint(),
            emulation_common_effect_graph_representations::EffectGraphEffectFootprint::memory_read(0x0200_0000, 8)
        );
        assert_eq!(
            appended.prepared_copy().footprints().destination_footprint(),
            emulation_common_effect_graph_representations::EffectGraphEffectFootprint::memory_write(0x0300_0000, 8)
        );
    }

    #[test]
    fn adjacent_static_copy_run_contracts_reject_noncontiguous_memory() {
        let first = static_copy_run_contract(0x0800_0000, 0x0800_0004, 0x0200_0000, 0x0300_0000, 1);
        let source_gap = static_copy_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0008, 0x0300_0004, 1);
        let destination_gap = static_copy_run_contract(0x0800_0004, 0x0800_0008, 0x0200_0004, 0x0300_0008, 1);

        assert!(!first.can_append_copy(source_gap));
        assert!(!first.can_append_copy(destination_gap));
    }
}
