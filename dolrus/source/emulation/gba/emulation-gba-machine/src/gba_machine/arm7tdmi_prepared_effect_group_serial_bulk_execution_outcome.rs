use super::arm7tdmi_prepared_effect_group_serial_bulk_execution_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind {
    #[default]
    Noop,
    Completed,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
    kind: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind,
    member_count: u8,
    fill_member_count: u8,
    copy_member_count: u8,
    source_instruction_count: u32,
    transfer_byte_count: u64,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
    pub(crate) fn completed_from_plan(plan: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionPlan) -> Self {
        if plan.member_count() == 0 {
            return Self::default();
        }

        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Completed,
            member_count: plan.member_count(),
            fill_member_count: plan.fill_member_count(),
            copy_member_count: plan.copy_member_count(),
            source_instruction_count: plan.source_instruction_count(),
            transfer_byte_count: plan.payload_transfer_byte_count(),
        }
    }

    pub(crate) const fn is_completed(self) -> bool {
        matches!(self.kind, GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Completed)
    }

    pub(crate) const fn member_count(self) -> u8 {
        self.member_count
    }

    pub(crate) const fn fill_member_count(self) -> u8 {
        self.fill_member_count
    }

    pub(crate) const fn copy_member_count(self) -> u8 {
        self.copy_member_count
    }

    pub(crate) const fn source_instruction_count(self) -> u32 {
        self.source_instruction_count
    }

    pub(crate) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }
}
