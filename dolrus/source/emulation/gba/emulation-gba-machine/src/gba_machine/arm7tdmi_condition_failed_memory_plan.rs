use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister};
use emulation_arm_interpreter::should_execute_arm_opcode;

use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailCursor;
use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;

pub(super) fn active_tail_cursor_is_condition_failed_arm_memory_plan(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    program_status_register: ArmProgramStatusRegister,
) -> bool {
    if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
        return false;
    }
    if !matches!(
        active_block_tail_cursor.memory_plan_kind(),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
            | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
    ) {
        return false;
    }

    !should_execute_arm_opcode(active_block_tail_cursor.decoded_instruction().raw_opcode_bits, program_status_register)
}
