use common_errors::DolrusError;
use emulation_arm_core::{ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};
use emulation_arm_interpreter::{
    should_execute_arm_opcode, try_execute_arm_branch_opcode, try_execute_arm_data_processing_immediate_opcode,
    try_execute_arm_data_processing_register_opcode, try_execute_arm_multiply_opcode, try_execute_arm_program_status_transfer_opcode,
};

use crate::{
    Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiMemory, try_execute_arm7tdmi_arm_block_data_transfer_opcode, try_execute_arm7tdmi_arm_exception_opcode,
    try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode, try_execute_arm7tdmi_arm_single_data_swap_opcode,
    try_execute_arm7tdmi_arm_single_data_transfer_opcode,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmOpcodeFamily {
    Branch,
    ProgramStatusTransfer,
    SingleDataSwap,
    HalfwordSignedDataTransfer,
    Multiply,
    BlockDataTransfer,
    SingleDataTransfer,
    Exception,
    DataProcessingRegister,
    DataProcessingImmediate,
}

pub fn try_execute_arm7tdmi_arm_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmOpcodeExecutionOutcome::ConditionFailed));
    }

    let Some(opcode_family) = classify_arm7tdmi_arm_opcode_family(opcode)? else {
        return Ok(None);
    };

    try_execute_arm7tdmi_arm_opcode_in_family(register_file, memory, opcode, opcode_family)
}

pub fn classify_arm7tdmi_arm_opcode_family(opcode: u32) -> Result<Option<Arm7tdmiArmOpcodeFamily>, DolrusError> {
    let mut register_file = build_classifier_register_file()?;
    let mut memory = ClassifierMemory;

    if try_execute_arm_branch_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::Branch));
    }

    if try_execute_arm_program_status_transfer_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer));
    }

    if try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::SingleDataSwap));
    }

    if try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(&mut register_file, &mut memory, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::HalfwordSignedDataTransfer));
    }

    if try_execute_arm_multiply_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::Multiply));
    }

    if try_execute_arm7tdmi_arm_block_data_transfer_opcode(&mut register_file, &mut memory, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::BlockDataTransfer));
    }

    if try_execute_arm7tdmi_arm_single_data_transfer_opcode(&mut register_file, &mut memory, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::SingleDataTransfer));
    }

    if try_execute_arm7tdmi_arm_exception_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::Exception));
    }

    if try_execute_arm_data_processing_register_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::DataProcessingRegister));
    }

    if try_execute_arm_data_processing_immediate_opcode(&mut register_file, opcode)?.is_some() {
        return Ok(Some(Arm7tdmiArmOpcodeFamily::DataProcessingImmediate));
    }

    Ok(None)
}

fn build_classifier_register_file() -> Result<ArmRegisterFile, DolrusError> {
    let mut register_file = ArmRegisterFile::default();
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0x0000_001F))?;
    Ok(register_file)
}

pub fn try_execute_arm7tdmi_arm_opcode_in_family(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
    opcode_family: Arm7tdmiArmOpcodeFamily,
) -> Result<Option<Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    match opcode_family {
        Arm7tdmiArmOpcodeFamily::Branch => {
            try_execute_arm_branch_opcode(register_file, opcode).map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::Branch))
        }
        Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer => try_execute_arm_program_status_transfer_opcode(register_file, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer)),
        Arm7tdmiArmOpcodeFamily::SingleDataSwap => try_execute_arm7tdmi_arm_single_data_swap_opcode(register_file, memory, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataSwap)),
        Arm7tdmiArmOpcodeFamily::HalfwordSignedDataTransfer => try_execute_arm7tdmi_arm_halfword_signed_data_transfer_opcode(register_file, memory, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer)),
        Arm7tdmiArmOpcodeFamily::Multiply => {
            try_execute_arm_multiply_opcode(register_file, opcode).map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::Multiply))
        }
        Arm7tdmiArmOpcodeFamily::BlockDataTransfer => try_execute_arm7tdmi_arm_block_data_transfer_opcode(register_file, memory, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer)),
        Arm7tdmiArmOpcodeFamily::SingleDataTransfer => try_execute_arm7tdmi_arm_single_data_transfer_opcode(register_file, memory, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer)),
        Arm7tdmiArmOpcodeFamily::Exception => try_execute_arm7tdmi_arm_exception_opcode(register_file, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::Exception)),
        Arm7tdmiArmOpcodeFamily::DataProcessingRegister => try_execute_arm_data_processing_register_opcode(register_file, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingRegister)),
        Arm7tdmiArmOpcodeFamily::DataProcessingImmediate => try_execute_arm_data_processing_immediate_opcode(register_file, opcode)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate)),
    }
}

struct ClassifierMemory;

impl Arm7tdmiMemory for ClassifierMemory {
    fn load(
        &mut self,
        _address: u32,
        _access_width: crate::Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        Ok(0)
    }

    fn store(
        &mut self,
        _address: u32,
        _access_width: crate::Arm7tdmiMemoryAccessWidth,
        _value: u32,
    ) -> Result<(), DolrusError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};
    use emulation_arm_interpreter::{ArmBranchExecutionOutcome, ArmProgramStatusTransferExecutionOutcome};

    use super::{Arm7tdmiArmOpcodeFamily, classify_arm7tdmi_arm_opcode_family, try_execute_arm7tdmi_arm_opcode, try_execute_arm7tdmi_arm_opcode_in_family};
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

    #[test]
    fn dispatches_invalid_arm7tdmi_extension_space_words_as_undefined_instruction_traps() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0300_005C)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0xE08C_62FF).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::Exception(
                Arm7tdmiArmExceptionExecutionOutcome::UndefinedInstruction { opcode: 0xE08C_62FF },
            ))
        );
    }

    #[test]
    fn dispatches_reserved_data_processing_words_as_undefined_instruction_traps() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0xFCFF_8222)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0xC10D_C10C).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmOpcodeExecutionOutcome::Exception(
                Arm7tdmiArmExceptionExecutionOutcome::UndefinedInstruction { opcode: 0xC10D_C10C },
            ))
        );
    }

    #[test]
    fn classifies_arm_branch_families_for_cached_dispatch() {
        assert_eq!(classify_arm7tdmi_arm_opcode_family(0xEA00_0001).unwrap(), Some(Arm7tdmiArmOpcodeFamily::Branch));
    }

    #[test]
    fn classifies_program_status_transfer_families_without_runtime_mode_errors() {
        assert_eq!(
            classify_arm7tdmi_arm_opcode_family(0xE129_F000).unwrap(),
            Some(Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer)
        );
        assert_eq!(
            classify_arm7tdmi_arm_opcode_family(0xE14F_0000).unwrap(),
            Some(Arm7tdmiArmOpcodeFamily::ProgramStatusTransfer)
        );
    }

    #[test]
    fn execute_in_known_arm_family_matches_generic_dispatch() {
        let mut generic_register_file = ArmRegisterFile::default();
        let mut generic_memory = RecordingMemory::default();
        let generic_execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut generic_register_file, &mut generic_memory, 0xEA00_0001).unwrap();

        let mut cached_register_file = ArmRegisterFile::default();
        let mut cached_memory = RecordingMemory::default();
        let cached_execution_outcome =
            try_execute_arm7tdmi_arm_opcode_in_family(&mut cached_register_file, &mut cached_memory, 0xEA00_0001, Arm7tdmiArmOpcodeFamily::Branch).unwrap();

        assert_eq!(cached_execution_outcome, generic_execution_outcome);
        assert_eq!(cached_register_file, generic_register_file);
        assert_eq!(cached_memory, generic_memory);
    }

    #[test]
    fn condition_failed_arm_words_short_circuit_before_family_classification() {
        let mut register_file = ArmRegisterFile::default();
        let mut current_program_status_register = ArmProgramStatusRegister::from_bits(0x0000_001F);
        current_program_status_register.set_zero(false);
        register_file
            .apply_cpsr(current_program_status_register)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_arm_opcode(&mut register_file, &mut RecordingMemory::default(), 0x0304_0000).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmOpcodeExecutionOutcome::ConditionFailed));
    }
}
