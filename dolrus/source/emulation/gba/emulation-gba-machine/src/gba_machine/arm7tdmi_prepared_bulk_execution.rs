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

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn destination_start_address(self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_value(self) -> u32 {
        self.data_value
    }

    pub(super) const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        self,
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
    pub(super) const fn runtime_contract(self) -> GbaMachineArm7tdmiPreparedBulkRuntimeContract {
        self.runtime_contract
    }

    pub(super) const fn prepared_fill(self) -> GbaMachineArm7tdmiPreparedBulkFillExecution {
        self.prepared_fill
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
    static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
}

impl GbaMachineArm7tdmiPreparedStaticBulkFillRunContract {
    pub(super) const fn static_contract(self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.static_contract
    }

    pub(super) const fn prepared_fill(self) -> GbaMachineArm7tdmiPreparedBulkFillExecution {
        self.prepared_fill
    }

    pub(super) const fn executed_instruction_count(self) -> u32 {
        self.prepared_fill.transfer_count()
    }

    pub(super) fn member_payload_ref(self) -> Result<EffectGraphPreparedEffectGroupMemberPayloadRef, DolrusError> {
        Ok(EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(
            u64::from(self.static_contract.instruction_address()),
            self.source_instruction_count()?,
        ))
    }

    fn source_instruction_count(self) -> Result<u16, DolrusError> {
        u16::try_from(self.executed_instruction_count())
            .map_err(|_| DolrusError::new("gba machine prepared static bulk fill source instruction count exceeded u16"))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract {
    Fill(GbaMachineArm7tdmiPreparedStaticBulkFillRunContract),
    Copy(GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract),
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

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn source_start_address(self) -> u32 {
        self.source_start_address
    }

    pub(super) const fn destination_start_address(self) -> u32 {
        self.destination_start_address
    }

    pub(super) const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub(super) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub(super) const fn data_register_index(self) -> u8 {
        self.data_register_index
    }

    pub(super) const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(super) const fn footprints(self) -> EffectGraphBulkMemoryPlanFootprints {
        self.footprints
    }

    pub(super) fn lowered_effect_group_payload(
        self,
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
    pub(super) const fn runtime_contract(self) -> GbaMachineArm7tdmiPreparedBulkRuntimeContract {
        self.runtime_contract
    }

    pub(super) const fn prepared_copy(self) -> GbaMachineArm7tdmiPreparedBulkCopyExecution {
        self.prepared_copy
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
    static_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
}

impl GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract {
    pub(super) const fn static_contract(self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.static_contract
    }

    pub(super) const fn prepared_copy(self) -> GbaMachineArm7tdmiPreparedBulkCopyExecution {
        self.prepared_copy
    }

    pub(super) const fn executed_instruction_count(self) -> u32 {
        self.prepared_copy.transfer_count().saturating_mul(2)
    }

    pub(super) fn member_payload_ref(self) -> Result<EffectGraphPreparedEffectGroupMemberPayloadRef, DolrusError> {
        Ok(EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(
            u64::from(self.static_contract.instruction_address()),
            self.source_instruction_count()?,
        ))
    }

    fn source_instruction_count(self) -> Result<u16, DolrusError> {
        u16::try_from(self.executed_instruction_count())
            .map_err(|_| DolrusError::new("gba machine prepared static bulk copy source instruction count exceeded u16"))
    }
}
