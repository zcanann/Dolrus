use crate::EffectGraphPreparedEntryKey;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedInlineDecisionKind {
    #[default]
    Noop,
    Inline,
    Reject,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedInlineRejectionReason {
    #[default]
    None,
    UnknownTarget,
    MutableRegion,
    DynamicReturn,
    EventBoundary,
    UnsupportedInstruction,
    MemoryProofMissing,
    CallDepthExceeded,
    InstructionBudgetExceeded,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedInlineDecision {
    kind: EffectGraphPreparedInlineDecisionKind,
    caller_entry_key: EffectGraphPreparedEntryKey,
    callee_entry_key: EffectGraphPreparedEntryKey,
    call_instruction_address: u64,
    return_address: u64,
    flattened_instruction_count: u32,
    required_register_invariant_mask: u16,
    rejection_reason: EffectGraphPreparedInlineRejectionReason,
}

impl EffectGraphPreparedInlineDecision {
    pub fn inline(
        caller_entry_key: EffectGraphPreparedEntryKey,
        callee_entry_key: EffectGraphPreparedEntryKey,
        call_instruction_address: u64,
        return_address: u64,
        flattened_instruction_count: u32,
        required_register_invariant_mask: u16,
    ) -> Self {
        if caller_entry_key.is_dummy() || callee_entry_key.is_dummy() || flattened_instruction_count == 0 {
            return Self::default();
        }
        Self {
            kind: EffectGraphPreparedInlineDecisionKind::Inline,
            caller_entry_key,
            callee_entry_key,
            call_instruction_address,
            return_address,
            flattened_instruction_count,
            required_register_invariant_mask,
            rejection_reason: EffectGraphPreparedInlineRejectionReason::None,
        }
    }

    pub fn reject(
        caller_entry_key: EffectGraphPreparedEntryKey,
        call_instruction_address: u64,
        rejection_reason: EffectGraphPreparedInlineRejectionReason,
    ) -> Self {
        if caller_entry_key.is_dummy() || matches!(rejection_reason, EffectGraphPreparedInlineRejectionReason::None) {
            return Self::default();
        }
        Self {
            kind: EffectGraphPreparedInlineDecisionKind::Reject,
            caller_entry_key,
            callee_entry_key: EffectGraphPreparedEntryKey::default(),
            call_instruction_address,
            return_address: 0,
            flattened_instruction_count: 0,
            required_register_invariant_mask: 0,
            rejection_reason,
        }
    }

    pub const fn kind(self) -> EffectGraphPreparedInlineDecisionKind {
        self.kind
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedInlineDecisionKind::Noop)
    }

    pub const fn is_inline(self) -> bool {
        matches!(self.kind, EffectGraphPreparedInlineDecisionKind::Inline)
    }

    pub const fn is_reject(self) -> bool {
        matches!(self.kind, EffectGraphPreparedInlineDecisionKind::Reject)
    }

    pub const fn caller_entry_key(self) -> EffectGraphPreparedEntryKey {
        self.caller_entry_key
    }

    pub const fn callee_entry_key(self) -> EffectGraphPreparedEntryKey {
        self.callee_entry_key
    }

    pub const fn call_instruction_address(self) -> u64 {
        self.call_instruction_address
    }

    pub const fn return_address(self) -> u64 {
        self.return_address
    }

    pub const fn flattened_instruction_count(self) -> u32 {
        self.flattened_instruction_count
    }

    pub const fn required_register_invariant_mask(self) -> u16 {
        self.required_register_invariant_mask
    }

    pub const fn rejection_reason(self) -> EffectGraphPreparedInlineRejectionReason {
        self.rejection_reason
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedVectorLaneKind {
    #[default]
    Noop,
    Copy,
    Fill,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedVectorLanePlan {
    kind: EffectGraphPreparedVectorLaneKind,
    lane_byte_width: u8,
    transfer_byte_count: u64,
    full_lane_count: u32,
    tail_byte_count: u8,
    required_source_alignment: u8,
    required_destination_alignment: u8,
    overlap_safe: bool,
}

impl EffectGraphPreparedVectorLanePlan {
    pub const fn noop() -> Self {
        Self {
            kind: EffectGraphPreparedVectorLaneKind::Noop,
            lane_byte_width: 0,
            transfer_byte_count: 0,
            full_lane_count: 0,
            tail_byte_count: 0,
            required_source_alignment: 0,
            required_destination_alignment: 0,
            overlap_safe: false,
        }
    }

    pub fn copy(
        transfer_byte_count: u64,
        lane_byte_width: u8,
        required_source_alignment: u8,
        required_destination_alignment: u8,
        overlap_safe: bool,
    ) -> Self {
        Self::new(
            EffectGraphPreparedVectorLaneKind::Copy,
            transfer_byte_count,
            lane_byte_width,
            required_source_alignment,
            required_destination_alignment,
            overlap_safe,
        )
    }

    pub fn fill(
        transfer_byte_count: u64,
        lane_byte_width: u8,
        required_destination_alignment: u8,
    ) -> Self {
        Self::new(
            EffectGraphPreparedVectorLaneKind::Fill,
            transfer_byte_count,
            lane_byte_width,
            0,
            required_destination_alignment,
            true,
        )
    }

    pub fn preferred_fill(transfer_byte_count: u64) -> Self {
        let Some(lane_byte_width) = preferred_vector_lane_byte_width(transfer_byte_count) else {
            return Self::default();
        };
        Self::fill(transfer_byte_count, lane_byte_width, lane_byte_width)
    }

    fn new(
        kind: EffectGraphPreparedVectorLaneKind,
        transfer_byte_count: u64,
        lane_byte_width: u8,
        required_source_alignment: u8,
        required_destination_alignment: u8,
        overlap_safe: bool,
    ) -> Self {
        if matches!(kind, EffectGraphPreparedVectorLaneKind::Noop) || transfer_byte_count == 0 || !matches!(lane_byte_width, 16 | 32 | 64) {
            return Self::default();
        }
        let full_lane_count = transfer_byte_count / u64::from(lane_byte_width);
        let Ok(full_lane_count) = u32::try_from(full_lane_count) else {
            return Self::default();
        };
        Self {
            kind,
            lane_byte_width,
            transfer_byte_count,
            full_lane_count,
            tail_byte_count: (transfer_byte_count % u64::from(lane_byte_width)) as u8,
            required_source_alignment,
            required_destination_alignment,
            overlap_safe,
        }
    }

    pub const fn kind(self) -> EffectGraphPreparedVectorLaneKind {
        self.kind
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedVectorLaneKind::Noop)
    }

    pub const fn lane_byte_width(self) -> u8 {
        self.lane_byte_width
    }

    pub const fn transfer_byte_count(self) -> u64 {
        self.transfer_byte_count
    }

    pub const fn full_lane_count(self) -> u32 {
        self.full_lane_count
    }

    pub const fn tail_byte_count(self) -> u8 {
        self.tail_byte_count
    }

    pub const fn required_source_alignment(self) -> u8 {
        self.required_source_alignment
    }

    pub const fn required_destination_alignment(self) -> u8 {
        self.required_destination_alignment
    }

    pub const fn overlap_safe(self) -> bool {
        self.overlap_safe
    }
}

const fn preferred_vector_lane_byte_width(transfer_byte_count: u64) -> Option<u8> {
    if transfer_byte_count >= 64 {
        Some(64)
    } else if transfer_byte_count >= 32 {
        Some(32)
    } else if transfer_byte_count >= 16 {
        Some(16)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EffectGraphPreparedInlineDecision, EffectGraphPreparedInlineDecisionKind, EffectGraphPreparedInlineRejectionReason, EffectGraphPreparedVectorLaneKind,
        EffectGraphPreparedVectorLanePlan,
    };
    use crate::{EffectGraphPreparedEntryKey, EffectInstructionSet};

    #[test]
    fn inline_decision_is_per_callsite_and_uses_zero_as_noop() {
        let caller_key = EffectGraphPreparedEntryKey::new(0x0800_0100, EffectInstructionSet::ARM7TDMI_THUMB, 7);
        let callee_key = EffectGraphPreparedEntryKey::new(0x0800_4000, EffectInstructionSet::ARM7TDMI_THUMB, 7);
        let decision = EffectGraphPreparedInlineDecision::inline(caller_key, callee_key, 0x0800_0110, 0x0800_0114, 12, 0x0003);

        assert!(EffectGraphPreparedInlineDecision::default().is_noop());
        assert_eq!(decision.kind(), EffectGraphPreparedInlineDecisionKind::Inline);
        assert!(decision.is_inline());
        assert_eq!(decision.caller_entry_key(), caller_key);
        assert_eq!(decision.callee_entry_key(), callee_key);
        assert_eq!(decision.call_instruction_address(), 0x0800_0110);
        assert_eq!(decision.return_address(), 0x0800_0114);
        assert_eq!(decision.flattened_instruction_count(), 12);
        assert_eq!(decision.required_register_invariant_mask(), 0x0003);
    }

    #[test]
    fn inline_rejection_records_callsite_reason_without_callee() {
        let caller_key = EffectGraphPreparedEntryKey::new(0x0800_0100, EffectInstructionSet::ARM7TDMI_THUMB, 7);
        let decision = EffectGraphPreparedInlineDecision::reject(caller_key, 0x0800_0110, EffectGraphPreparedInlineRejectionReason::MemoryProofMissing);

        assert_eq!(decision.kind(), EffectGraphPreparedInlineDecisionKind::Reject);
        assert!(decision.is_reject());
        assert_eq!(decision.caller_entry_key(), caller_key);
        assert_eq!(decision.callee_entry_key(), EffectGraphPreparedEntryKey::default());
        assert_eq!(decision.rejection_reason(), EffectGraphPreparedInlineRejectionReason::MemoryProofMissing);
    }

    #[test]
    fn vector_lane_plan_accepts_only_explicit_lane_widths() {
        let noop = EffectGraphPreparedVectorLanePlan::copy(128, 24, 4, 4, true);
        let plan = EffectGraphPreparedVectorLanePlan::copy(144, 64, 4, 16, true);

        assert!(noop.is_noop());
        assert_eq!(plan.kind(), EffectGraphPreparedVectorLaneKind::Copy);
        assert_eq!(plan.transfer_byte_count(), 144);
        assert_eq!(plan.lane_byte_width(), 64);
        assert_eq!(plan.full_lane_count(), 2);
        assert_eq!(plan.tail_byte_count(), 16);
        assert_eq!(plan.required_source_alignment(), 4);
        assert_eq!(plan.required_destination_alignment(), 16);
        assert!(plan.overlap_safe());
    }

    #[test]
    fn vector_fill_plan_needs_only_destination_alignment() {
        let plan = EffectGraphPreparedVectorLanePlan::fill(96, 32, 4);

        assert_eq!(plan.kind(), EffectGraphPreparedVectorLaneKind::Fill);
        assert_eq!(plan.full_lane_count(), 3);
        assert_eq!(plan.tail_byte_count(), 0);
        assert_eq!(plan.required_source_alignment(), 0);
        assert_eq!(plan.required_destination_alignment(), 4);
        assert!(plan.overlap_safe());
    }
}
