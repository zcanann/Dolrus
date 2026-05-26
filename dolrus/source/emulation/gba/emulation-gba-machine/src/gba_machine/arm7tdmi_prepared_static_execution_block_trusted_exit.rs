use emulation_arm_core::ArmExecutionMode;

use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedExecutionBlockSpanMember;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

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

pub(super) const fn trusted_static_exit_for_execution_block_member(
    execution_block_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
    if !execution_block_member.allows_trusted_static_exit() {
        return None;
    }
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(
        execution_block_member.static_exit_program_counter(),
        execution_block_member.execution_mode(),
    ))
}
