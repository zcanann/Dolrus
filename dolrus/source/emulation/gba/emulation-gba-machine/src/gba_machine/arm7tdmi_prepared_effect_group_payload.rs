use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_common_effect_graph::EffectGraphPreparedVectorLanePlan;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind {
    #[default]
    Noop,
    Fill,
    Copy,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload {
    kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind,
    instruction_address: u32,
    transfer_byte_count: u32,
    source_start_address: u32,
    destination_start_address: u32,
    fill_value: u32,
    access_byte_width: u8,
    transfer_count: u32,
    data_register_index_plus_one: u8,
    vector_lane_plan: EffectGraphPreparedVectorLanePlan,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    #[default]
    Noop,
    BulkMemory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload),
}

impl GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload {
    pub(crate) const fn lowered_fill(
        instruction_address: u32,
        transfer_byte_count: u32,
        destination_start_address: u32,
        fill_value: u32,
        access_byte_width: u8,
        transfer_count: u32,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill,
            instruction_address,
            transfer_byte_count,
            source_start_address: 0,
            destination_start_address,
            fill_value,
            access_byte_width,
            transfer_count,
            data_register_index_plus_one: 0,
            vector_lane_plan: EffectGraphPreparedVectorLanePlan::noop(),
        }
    }

    pub(crate) const fn lowered_copy(
        instruction_address: u32,
        transfer_byte_count: u32,
        source_start_address: u32,
        destination_start_address: u32,
        access_byte_width: u8,
        transfer_count: u32,
        data_register_index: u8,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy,
            instruction_address,
            transfer_byte_count,
            source_start_address,
            destination_start_address,
            fill_value: 0,
            access_byte_width,
            transfer_count,
            data_register_index_plus_one: data_register_index.saturating_add(1),
            vector_lane_plan: EffectGraphPreparedVectorLanePlan::noop(),
        }
    }

    pub(crate) const fn with_vector_lane_plan(
        mut self,
        vector_lane_plan: EffectGraphPreparedVectorLanePlan,
    ) -> Self {
        self.vector_lane_plan = vector_lane_plan;
        self
    }

    pub(crate) const fn kind(self) -> GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind {
        self.kind
    }

    pub(crate) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(crate) const fn transfer_byte_count(self) -> u32 {
        self.transfer_byte_count
    }

    pub(crate) const fn source_start_address(self) -> u32 {
        self.source_start_address
    }

    pub(crate) const fn destination_start_address(self) -> u32 {
        self.destination_start_address
    }

    pub(crate) const fn fill_value(self) -> u32 {
        self.fill_value
    }

    pub(crate) const fn access_byte_width(self) -> u8 {
        self.access_byte_width
    }

    pub(crate) const fn access_width(self) -> Option<Arm7tdmiMemoryAccessWidth> {
        match self.access_byte_width {
            1 => Some(Arm7tdmiMemoryAccessWidth::Byte),
            2 => Some(Arm7tdmiMemoryAccessWidth::Halfword),
            4 => Some(Arm7tdmiMemoryAccessWidth::Word),
            _ => None,
        }
    }

    pub(crate) const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub(crate) const fn data_register_index(self) -> Option<u8> {
        if self.data_register_index_plus_one == 0 {
            None
        } else {
            Some(self.data_register_index_plus_one - 1)
        }
    }

    pub(crate) const fn vector_lane_plan(self) -> EffectGraphPreparedVectorLanePlan {
        self.vector_lane_plan
    }

    pub(crate) const fn has_lowered_operands(self) -> bool {
        self.access_byte_width != 0 && self.transfer_count != 0
    }

    pub(crate) const fn has_valid_transfer_shape(self) -> bool {
        self.transfer_byte_count
            == self
                .transfer_count
                .saturating_mul(self.access_byte_width as u32)
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    pub(crate) const fn bulk_memory(payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload) -> Self {
        Self::BulkMemory(payload)
    }
}
