use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

pub(in crate::gba_machine) fn direct_safe_arm_store_value(
    source_register_index: usize,
    register_value: u32,
) -> u32 {
    if source_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        register_value.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes())
    } else {
        register_value
    }
}
