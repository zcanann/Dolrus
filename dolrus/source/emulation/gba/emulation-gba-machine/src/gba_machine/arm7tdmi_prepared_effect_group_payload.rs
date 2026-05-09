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
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    #[default]
    Noop,
    BulkMemory(GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload),
}

impl GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload {
    pub(crate) const fn fill(
        instruction_address: u32,
        transfer_byte_count: u32,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Fill,
            instruction_address,
            transfer_byte_count,
        }
    }

    pub(crate) const fn copy(
        instruction_address: u32,
        transfer_byte_count: u32,
    ) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayloadKind::Copy,
            instruction_address,
            transfer_byte_count,
        }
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
}

impl GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload {
    pub(crate) const fn bulk_memory(payload: GbaMachineArm7tdmiPreparedEffectGroupBulkMemoryPayload) -> Self {
        Self::BulkMemory(payload)
    }
}
