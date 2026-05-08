use emulation_arm_core::ArmExecutionMode;

use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiConsumedActiveBlockTailCursor;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiStandardExecutionSource {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
}

impl GbaMachineArm7tdmiStandardExecutionSource {
    pub(in crate::gba_machine) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }
}

pub(super) const fn standard_execution_source_from_consumed_active_block_tail_cursor(
    consumed_tail_cursor: GbaMachineArm7tdmiConsumedActiveBlockTailCursor
) -> GbaMachineArm7tdmiStandardExecutionSource {
    GbaMachineArm7tdmiStandardExecutionSource::new(consumed_tail_cursor.instruction_address(), consumed_tail_cursor.execution_mode())
}
