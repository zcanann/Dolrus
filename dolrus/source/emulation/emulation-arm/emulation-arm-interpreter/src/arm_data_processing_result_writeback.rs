use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmRegisterFile};

use crate::arm_control_transfer_program_counter::prepare_program_counter_for_control_transfer;
use crate::arm_data_processing_execution_outcome::ArmDataProcessingExecutionOutcome;

const ARM_CONTROL_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

pub(crate) fn commit_arm_data_processing_result(
    register_file: &mut ArmRegisterFile,
    destination_register_index: usize,
    result_value: u32,
) -> Result<ArmDataProcessingExecutionOutcome, DolrusError> {
    if destination_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        let target_execution_mode = register_file.program_status_register().execution_mode();
        let target_instruction_address = result_value & ARM_CONTROL_TRANSFER_TARGET_MASK;
        prepare_program_counter_for_control_transfer(register_file, target_instruction_address, target_execution_mode)?;

        return Ok(ArmDataProcessingExecutionOutcome::ProgramCounterWrite {
            target_instruction_address,
            target_execution_mode,
        });
    }

    register_file.write_register(destination_register_index, result_value)?;
    Ok(ArmDataProcessingExecutionOutcome::RegisterWrite {
        register_index: destination_register_index,
        value: result_value,
    })
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::commit_arm_data_processing_result;
    use crate::arm_data_processing_execution_outcome::ArmDataProcessingExecutionOutcome;

    #[test]
    fn writes_general_register_results_without_touching_the_program_counter() {
        let mut register_file = ArmRegisterFile::default();

        let execution_outcome = commit_arm_data_processing_result(&mut register_file, 4, 0x1234_5678).unwrap();

        assert_eq!(
            execution_outcome,
            ArmDataProcessingExecutionOutcome::RegisterWrite {
                register_index: 4,
                value: 0x1234_5678,
            }
        );
        assert_eq!(register_file.read_register(4).unwrap(), 0x1234_5678);
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0
        );
    }

    #[test]
    fn uses_the_current_execution_mode_for_program_counter_writeback() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();

        let execution_outcome = commit_arm_data_processing_result(&mut register_file, ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0101).unwrap();

        assert_eq!(
            execution_outcome,
            ArmDataProcessingExecutionOutcome::ProgramCounterWrite {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Thumb,
            }
        );
        assert_eq!(
            register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            0x0800_0104
        );
    }
}
