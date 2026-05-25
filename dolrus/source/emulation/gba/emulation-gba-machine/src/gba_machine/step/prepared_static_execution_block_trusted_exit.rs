use emulation_arm_core::ArmExecutionMode;

use super::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit {
    static_exit_program_counter: u32,
    execution_mode: ArmExecutionMode,
    successor_source: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit {
    pub(super) const fn new(
        static_exit_program_counter: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            static_exit_program_counter,
            execution_mode,
            successor_source: None,
        }
    }

    pub(super) const fn with_successor_source(
        self,
        successor_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> Self {
        Self {
            static_exit_program_counter: self.static_exit_program_counter,
            execution_mode: self.execution_mode,
            successor_source: Some(successor_source),
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.static_exit_program_counter
            .wrapping_sub(self.execution_mode.instruction_width_bytes().wrapping_mul(2))
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn successor_source(self) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.successor_source
    }
}

pub(super) fn prepared_static_source_for_execution_block_span_member(
    span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    member_offset: u16,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    let span_member = span.member_at_offset(member_offset);
    if span_member.is_dummy() {
        return None;
    }
    let successor_offset = member_offset.checked_add(1)?;
    let successor_member = if successor_offset < span.count() {
        span.member_at_offset(successor_offset)
    } else {
        GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default()
    };
    Some(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_span_head(
        span_member.instruction_address(),
        span_member.execution_mode(),
        span_member.execution_block_handle(),
        GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(span_member, successor_member),
    ))
}

pub(super) fn trusted_static_exit_for_execution_block_span_member(
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
    if !span_member.allows_trusted_static_exit() {
        return None;
    }
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(
        span_member.static_exit_program_counter(),
        span_member.execution_mode(),
    ))
}
