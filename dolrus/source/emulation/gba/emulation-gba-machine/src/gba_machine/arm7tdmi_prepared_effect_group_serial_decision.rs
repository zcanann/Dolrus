use super::arm7tdmi_prepared_effect_group_serial_summary::GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
    #[default]
    Noop,
    ExecutableBulkMemory,
    UnsupportedPayloads,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
    kind: GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind,
    summary: GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
    pub(crate) const fn count_ordinal(self) -> usize {
        match self {
            Self::Noop => 0,
            Self::ExecutableBulkMemory => 1,
            Self::UnsupportedPayloads => 2,
        }
    }
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDecision {
    pub(crate) const fn from_summary(summary: GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary) -> Self {
        let kind = if summary.member_count() == 0 {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::Noop
        } else if summary.all_members_are_executable_bulk_memory() {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory
        } else {
            GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::UnsupportedPayloads
        };
        Self { kind, summary }
    }

    pub(crate) const fn kind(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind {
        self.kind
    }

    pub(crate) const fn summary(self) -> GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
        self.summary
    }

    pub(crate) const fn can_execute_bulk_memory(self) -> bool {
        matches!(self.kind, GbaMachineArm7tdmiPreparedEffectGroupSerialDecisionKind::ExecutableBulkMemory)
    }
}
