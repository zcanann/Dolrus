use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;
use emulation_arm_interpreter::{
    try_execute_arm_branch_opcode, try_execute_arm_data_processing_immediate_opcode, try_execute_arm_data_processing_register_opcode,
    try_execute_arm_multiply_opcode, try_execute_arm_program_status_transfer_opcode,
};

use crate::{
    Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiMemory, try_execute_arm7tdmi_arm_block_data_transfer_opcode, try_execute_arm7tdmi_arm_exception_opcode,
    try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode, try_execute_arm7tdmi_arm_single_data_swap_opcode,
    try_execute_arm7tdmi_arm_single_data_transfer_opcode,
};

pub fn try_execute_arm7tdmi_arm_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    if let Some(execution_outcome) = try_execute_arm_branch_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::Branch(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm_program_status_transfer_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_arm_single_data_swap_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataSwap(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm_multiply_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::Multiply(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_arm_block_data_transfer_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_arm_single_data_transfer_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_arm_exception_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::Exception(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm_data_processing_register_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingRegister(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm_data_processing_immediate_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate(execution_outcome)));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};
    use emulation_arm_interpreter::{ArmBranchExecutionOutcome, ArmProgramStatusTransferExecutionOutcome};

    use super::try_execute_arm7tdmi_arm_opcode;
    use crate::{
        Arm7tdmiArmExceptionExecutionOutcome, Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiArmSingleDataSwapExecutionOutcome, Arm7tdmiMemory,
        Arm7tdmiMemoryAccessWidth,
    };

    #[derive(Clone, Debug, Eq, PartialEq)]
    enum RecordedMemoryAccess {
        Load {
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        },
        Store {
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        },
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    struct RecordingMemory {
        next_load_value: u32,
        accesses: Vec<RecordedMemoryAccess>,
    }

    impl Arm7tdmiMemory for RecordingMemory {
        fn load(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        ) -> Result<u32, DolrusError> {
            self.accesses
                .push(RecordedMemoryAccess::Load { address, access_width });
            Ok(self.next_load_value)
        }

        fn store(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        ) -> Result<(), DolrusError> {
            self.accesses
                .push(RecordedMemoryAccess::Store { address, access_width, value });
            Ok(())
        }
    }

    #[test]
    fn dispatches_arm_branches_through_the_shared_branch_family() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0xEA00_0001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::Branch(ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_000C,
                target_execution_mode: emulation_arm_core::ArmExecutionMode::Arm,
            },))
        );
    }

    #[test]
    fn dispatches_program_status_transfer_before_generic_data_processing() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = ArmProgramStatusRegister::from_bits(0);
        current_program_status_register.set_negative(true);
        current_program_status_register.set_carry(true);
        current_program_status_register.set_privilege_mode(ArmPrivilegeMode::Irq);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0xE10F_1000).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer(
                ArmProgramStatusTransferExecutionOutcome::RegisterWrite {
                    register_index: 1,
                    value: current_program_status_register.bits(),
                },
            ))
        );
    }

    #[test]
    fn dispatches_single_data_swap_before_other_miscellaneous_arm_families() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0003).unwrap();
        register_file.write_register(4, 0x1234_56AB).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_00CD,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut memory, 0xE142_3094).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataSwap(
                Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
                    register_index: 3,
                    value: 0x0000_00CD,
                },
            ))
        );
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Load {
                    address: 0x0200_0003,
                    access_width: Arm7tdmiMemoryAccessWidth::Byte,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0200_0003,
                    access_width: Arm7tdmiMemoryAccessWidth::Byte,
                    value: 0x1234_56AB,
                },
            ]
        );
    }

    #[test]
    fn dispatches_arm_software_interrupts_to_the_arm7tdmi_exception_family() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0108)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0xEF12_3456).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::Exception(
                Arm7tdmiArmExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0x0012_3456 },
            ))
        );
    }
}
