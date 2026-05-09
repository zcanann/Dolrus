use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind {
    #[default]
    Noop,
    Completed,
    Rejected,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
    kind: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind,
    member_count: u8,
    fill_member_count: u8,
    copy_member_count: u8,
    source_instruction_count: u32,
    transfer_byte_count: u64,
    reject_reason: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcome {
    pub(super) fn completed(
        member_count: u8,
        fill_member_count: u8,
        copy_member_count: u8,
        source_instruction_count: u32,
        transfer_byte_count: u64,
    ) -> Self {
        if member_count == 0 {
            return Self::default();
        }

        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Completed,
            member_count,
            fill_member_count,
            copy_member_count,
            source_instruction_count,
            transfer_byte_count,
            reject_reason: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason::EmptyPlan,
        }
    }

    pub(super) const fn rejected(reason: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason) -> Self {
        Self {
            kind: GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Rejected,
            member_count: 0,
            fill_member_count: 0,
            copy_member_count: 0,
            source_instruction_count: 0,
            transfer_byte_count: 0,
            reject_reason: reason,
        }
    }

    pub(crate) const fn is_completed(self) -> bool {
        matches!(self.kind, GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Completed)
    }

    pub(crate) const fn is_rejected(self) -> bool {
        matches!(self.kind, GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionOutcomeKind::Rejected)
    }

    pub(crate) const fn reject_reason(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialBulkExecutionRejectReason {
        self.reject_reason
    }

    #[cfg(test)]
    pub(crate) const fn member_count(self) -> u8 {
        self.member_count
    }

    #[cfg(test)]
    pub(crate) const fn fill_member_count(self) -> u8 {
        self.fill_member_count
    }

    #[cfg(test)]
    pub(crate) const fn copy_member_count(self) -> u8 {
        self.copy_member_count
    }

    #[cfg(test)]
    pub(crate) const fn source_instruction_count(self) -> u32 {
        self.source_instruction_count
    }

    #[cfg(test)]
    pub(crate) const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }
}
