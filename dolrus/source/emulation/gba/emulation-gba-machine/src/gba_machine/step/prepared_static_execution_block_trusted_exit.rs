use emulation_arm_core::ArmExecutionMode;

use super::GbaMachineArm7tdmiPreparedStaticBlockEntrySource;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit {
    static_exit_program_counter: u32,
    execution_mode: ArmExecutionMode,
    successor_source: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanTrustedExit {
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
