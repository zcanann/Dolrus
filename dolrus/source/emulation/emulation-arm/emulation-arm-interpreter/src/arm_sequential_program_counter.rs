use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

pub fn advance_program_counter_for_sequential_execution(register_file: &mut ArmRegisterFile) -> Result<u32, DolrusError> {
    let instruction_width_bytes = register_file
        .program_status_register()
        .execution_mode()
        .instruction_width_bytes();
    let next_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
        .wrapping_add(instruction_width_bytes);

    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)?;
    Ok(next_program_counter)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::advance_program_counter_for_sequential_execution;

    #[test]
    fn advances_the_program_counter_by_four_bytes_in_arm_state() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let next_program_counter = advance_program_counter_for_sequential_execution(&mut register_file).unwrap();

        assert_eq!(next_program_counter, 0x0800_000C);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_000C
        );
    }

    #[test]
    fn advances_the_program_counter_by_two_bytes_in_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = register_file.program_status_register();
        current_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0004)
            .unwrap();

        let next_program_counter = advance_program_counter_for_sequential_execution(&mut register_file).unwrap();

        assert_eq!(next_program_counter, 0x0800_0006);
    }

    #[test]
    fn wraps_the_program_counter_on_u32_overflow() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, u32::MAX - 1)
            .unwrap();

        let next_program_counter = advance_program_counter_for_sequential_execution(&mut register_file).unwrap();

        assert_eq!(next_program_counter, 2);
    }
}
