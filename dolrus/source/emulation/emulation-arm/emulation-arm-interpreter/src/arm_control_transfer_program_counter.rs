use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

pub fn align_control_transfer_target_for_execution_mode(
    address: u32,
    execution_mode: ArmExecutionMode,
) -> u32 {
    match execution_mode {
        ArmExecutionMode::Arm => address & 0xFFFF_FFFC,
        ArmExecutionMode::Thumb => address & 0xFFFF_FFFE,
    }
}

pub fn prepare_program_counter_for_control_transfer(
    register_file: &mut ArmRegisterFile,
    target_instruction_address: u32,
    target_execution_mode: ArmExecutionMode,
) -> Result<u32, DolrusError> {
    // ARM R15 observes the current instruction address plus two instruction widths.
    let next_program_counter = target_instruction_address.wrapping_add(target_execution_mode.instruction_width_bytes().wrapping_mul(2));
    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)?;
    Ok(next_program_counter)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::{align_control_transfer_target_for_execution_mode, prepare_program_counter_for_control_transfer};

    #[test]
    fn aligns_control_transfer_targets_to_the_target_execution_mode() {
        assert_eq!(
            align_control_transfer_target_for_execution_mode(0x0300_01C2, ArmExecutionMode::Arm),
            0x0300_01C0
        );
        assert_eq!(
            align_control_transfer_target_for_execution_mode(0x0300_01C3, ArmExecutionMode::Thumb),
            0x0300_01C2
        );
    }

    #[test]
    fn prepares_arm_program_counter_with_the_architectural_pipeline_bias() {
        let mut register_file = ArmRegisterFile::default();

        let next_program_counter = prepare_program_counter_for_control_transfer(&mut register_file, 0x0800_0018, ArmExecutionMode::Arm).unwrap();

        assert_eq!(next_program_counter, 0x0800_0020);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0020
        );
    }

    #[test]
    fn prepares_thumb_program_counter_with_the_architectural_pipeline_bias() {
        let mut register_file = ArmRegisterFile::default();

        let next_program_counter = prepare_program_counter_for_control_transfer(&mut register_file, 0x0800_0100, ArmExecutionMode::Thumb).unwrap();

        assert_eq!(next_program_counter, 0x0800_0104);
    }

    #[test]
    fn wraps_on_control_transfer_overflow() {
        let mut register_file = ArmRegisterFile::default();

        let next_program_counter = prepare_program_counter_for_control_transfer(&mut register_file, u32::MAX - 3, ArmExecutionMode::Arm).unwrap();

        assert_eq!(next_program_counter, 4);
    }
}
