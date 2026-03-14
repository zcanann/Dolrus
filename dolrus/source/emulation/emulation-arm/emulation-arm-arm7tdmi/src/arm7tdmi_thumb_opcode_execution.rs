use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;
use emulation_arm_interpreter::{
    try_execute_thumb_address_operation_opcode, try_execute_thumb_branch_opcode, try_execute_thumb_data_processing_opcode,
    try_execute_thumb_register_operation_opcode,
};

use crate::{
    Arm7tdmiMemory, Arm7tdmiThumbOpcodeExecutionOutcome, try_execute_arm7tdmi_thumb_block_data_transfer_opcode, try_execute_arm7tdmi_thumb_exception_opcode,
    try_execute_arm7tdmi_thumb_load_store_opcode,
};

pub fn try_execute_arm7tdmi_thumb_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u16,
) -> Result<Option<Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    if let Some(execution_outcome) = try_execute_thumb_data_processing_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::DataProcessing(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_thumb_register_operation_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_load_store_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_thumb_address_operation_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::AddressOperation(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(register_file, memory, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_thumb_branch_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::Branch(execution_outcome)));
    }

    if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_exception_opcode(register_file, opcode)? {
        return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::Exception(execution_outcome)));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{
        ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile,
    };
    use emulation_arm_interpreter::{ThumbAddressOperationExecutionOutcome, ThumbDataProcessingExecutionOutcome};

    use super::try_execute_arm7tdmi_thumb_opcode;
    use crate::{
        Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferExecutionOutcome,
        Arm7tdmiThumbExceptionExecutionOutcome, Arm7tdmiThumbOpcodeExecutionOutcome,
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
    fn dispatches_thumb_data_processing_before_later_thumb_families() {
        let mut register_file = thumb_register_file();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0x21AB).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::DataProcessing(
                ThumbDataProcessingExecutionOutcome::RegisterWrite {
                    register_index: 1,
                    value: 0x0000_00AB,
                },
            ))
        );
    }

    #[test]
    fn dispatches_thumb_stack_pointer_adjustments_to_address_operations() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F00)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xB003).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::AddressOperation(
                ThumbAddressOperationExecutionOutcome::RegisterWrite {
                    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                    value: 0x0300_7F0C,
                },
            ))
        );
    }

    #[test]
    fn dispatches_thumb_push_through_the_arm7tdmi_block_transfer_family() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7F10)
            .unwrap();
        register_file.write_register(4, 0xAAAA_0004).unwrap();
        register_file.write_register(5, 0xBBBB_0005).unwrap();
        register_file
            .write_register(ARM_LINK_REGISTER_INDEX, 0xCCCC_000E)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xB530).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                    register_list: 0x4030,
                    base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                        register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                        value: 0x0300_7F04,
                    },
                },
            ))
        );
    }

    #[test]
    fn dispatches_thumb_software_interrupts_to_the_arm7tdmi_exception_family() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xDFAB).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::Exception(
                Arm7tdmiThumbExceptionExecutionOutcome::SoftwareInterrupt { immediate: 0xAB },
            ))
        );
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
