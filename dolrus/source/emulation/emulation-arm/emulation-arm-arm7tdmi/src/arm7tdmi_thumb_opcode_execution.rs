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

const THUMB_SHIFT_BY_IMMEDIATE_CLASS_MASK: u16 = 0xE000;
const THUMB_SHIFT_BY_IMMEDIATE_CLASS_BITS: u16 = 0x0000;
const THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_MASK: u16 = 0xE000;
const THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_BITS: u16 = 0x2000;
const THUMB_ADD_SUBTRACT_CLASS_MASK: u16 = 0xF800;
const THUMB_ADD_SUBTRACT_CLASS_BITS: u16 = 0x1800;
const THUMB_REGISTER_ALU_CLASS_MASK: u16 = 0xFC00;
const THUMB_REGISTER_ALU_CLASS_BITS: u16 = 0x4000;
const THUMB_HIGH_REGISTER_CLASS_MASK: u16 = 0xFC00;
const THUMB_HIGH_REGISTER_CLASS_BITS: u16 = 0x4400;
const THUMB_LITERAL_LOAD_CLASS_MASK: u16 = 0xF800;
const THUMB_LITERAL_LOAD_CLASS_BITS: u16 = 0x4800;
const THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK: u16 = 0xF200;
const THUMB_REGISTER_OFFSET_WORD_BYTE_CLASS_BITS: u16 = 0x5000;
const THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS: u16 = 0x5200;
const THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_MASK: u16 = 0xE000;
const THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_BITS: u16 = 0x6000;
const THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_MASK: u16 = 0xF000;
const THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_BITS: u16 = 0x8000;
const THUMB_STACK_POINTER_RELATIVE_CLASS_MASK: u16 = 0xF000;
const THUMB_STACK_POINTER_RELATIVE_CLASS_BITS: u16 = 0x9000;
const THUMB_ADDRESS_REGISTER_CLASS_MASK: u16 = 0xF000;
const THUMB_ADDRESS_REGISTER_CLASS_BITS: u16 = 0xA000;
const THUMB_STACK_POINTER_ADJUST_CLASS_MASK: u16 = 0xFF00;
const THUMB_STACK_POINTER_ADJUST_CLASS_BITS: u16 = 0xB000;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK: u16 = 0xF000;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS: u16 = 0xC000;
const THUMB_PUSH_POP_CLASS_MASK: u16 = 0xF600;
const THUMB_PUSH_POP_CLASS_BITS: u16 = 0xB400;
const THUMB_EXCEPTION_CLASS_MASK: u16 = 0xFF00;
const THUMB_UNDEFINED_INSTRUCTION_CLASS_BITS: u16 = 0xDE00;
const THUMB_SOFTWARE_INTERRUPT_CLASS_BITS: u16 = 0xDF00;
const THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_MASK: u16 = 0xF800;
const THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_BITS: u16 = 0xE800;
const THUMB_CONDITIONAL_BRANCH_CLASS_MASK: u16 = 0xF000;
const THUMB_CONDITIONAL_BRANCH_CLASS_BITS: u16 = 0xD000;
const THUMB_UNCONDITIONAL_BRANCH_CLASS_MASK: u16 = 0xF800;
const THUMB_UNCONDITIONAL_BRANCH_CLASS_BITS: u16 = 0xE000;
const THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_MASK: u16 = 0xF800;
const THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_BITS: u16 = 0xF000;
const THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_MASK: u16 = 0xF800;
const THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_BITS: u16 = 0xF800;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbOpcodeFamily {
    DataProcessing,
    RegisterOperation,
    LoadStore,
    AddressOperation,
    BlockDataTransfer,
    Branch,
    Exception,
}

pub fn try_execute_arm7tdmi_thumb_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u16,
) -> Result<Option<Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    let Some(opcode_family) = classify_arm7tdmi_thumb_opcode_family(opcode) else {
        return Ok(None);
    };

    try_execute_arm7tdmi_thumb_opcode_in_family(register_file, memory, opcode, opcode_family)
}

pub fn try_execute_arm7tdmi_thumb_opcode_in_family(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u16,
    opcode_family: Arm7tdmiThumbOpcodeFamily,
) -> Result<Option<Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    match opcode_family {
        Arm7tdmiThumbOpcodeFamily::DataProcessing => {
            if let Some(execution_outcome) = try_execute_thumb_data_processing_opcode(register_file, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::DataProcessing(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::RegisterOperation => {
            if let Some(execution_outcome) = try_execute_thumb_register_operation_opcode(register_file, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::LoadStore => {
            if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_load_store_opcode(register_file, memory, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::AddressOperation => {
            if let Some(execution_outcome) = try_execute_thumb_address_operation_opcode(register_file, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::AddressOperation(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::BlockDataTransfer => {
            if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_block_data_transfer_opcode(register_file, memory, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::Branch => {
            if let Some(execution_outcome) = try_execute_thumb_branch_opcode(register_file, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::Branch(execution_outcome)));
            }
        }
        Arm7tdmiThumbOpcodeFamily::Exception => {
            if let Some(execution_outcome) = try_execute_arm7tdmi_thumb_exception_opcode(register_file, opcode)? {
                return Ok(Some(Arm7tdmiThumbOpcodeExecutionOutcome::Exception(execution_outcome)));
            }
        }
    }

    Ok(None)
}

pub fn classify_arm7tdmi_thumb_opcode_family(opcode: u16) -> Option<Arm7tdmiThumbOpcodeFamily> {
    if opcode & THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_MASK == THUMB_IMMEDIATE_DATA_PROCESSING_CLASS_BITS
        || opcode & THUMB_ADD_SUBTRACT_CLASS_MASK == THUMB_ADD_SUBTRACT_CLASS_BITS
        || opcode & THUMB_SHIFT_BY_IMMEDIATE_CLASS_MASK == THUMB_SHIFT_BY_IMMEDIATE_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::DataProcessing);
    }

    if opcode & THUMB_REGISTER_ALU_CLASS_MASK == THUMB_REGISTER_ALU_CLASS_BITS || opcode & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS {
        return Some(Arm7tdmiThumbOpcodeFamily::RegisterOperation);
    }

    if opcode & THUMB_LITERAL_LOAD_CLASS_MASK == THUMB_LITERAL_LOAD_CLASS_BITS
        || opcode & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK == THUMB_REGISTER_OFFSET_WORD_BYTE_CLASS_BITS
        || opcode & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK == THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS
        || opcode & THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_MASK == THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_BITS
        || opcode & THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_MASK == THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_BITS
        || opcode & THUMB_STACK_POINTER_RELATIVE_CLASS_MASK == THUMB_STACK_POINTER_RELATIVE_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::LoadStore);
    }

    if opcode & THUMB_EXCEPTION_CLASS_MASK == THUMB_UNDEFINED_INSTRUCTION_CLASS_BITS
        || opcode & THUMB_EXCEPTION_CLASS_MASK == THUMB_SOFTWARE_INTERRUPT_CLASS_BITS
        || opcode & THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_MASK == THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::Exception);
    }

    if opcode & THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK == THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS || opcode & THUMB_PUSH_POP_CLASS_MASK == THUMB_PUSH_POP_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::BlockDataTransfer);
    }

    if opcode & THUMB_ADDRESS_REGISTER_CLASS_MASK == THUMB_ADDRESS_REGISTER_CLASS_BITS
        || opcode & THUMB_STACK_POINTER_ADJUST_CLASS_MASK == THUMB_STACK_POINTER_ADJUST_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::AddressOperation);
    }

    if opcode & THUMB_CONDITIONAL_BRANCH_CLASS_MASK == THUMB_CONDITIONAL_BRANCH_CLASS_BITS
        || opcode & THUMB_UNCONDITIONAL_BRANCH_CLASS_MASK == THUMB_UNCONDITIONAL_BRANCH_CLASS_BITS
        || opcode & THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_MASK == THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_BITS
        || opcode & THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_MASK == THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_BITS
    {
        return Some(Arm7tdmiThumbOpcodeFamily::Branch);
    }

    None
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{
        ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile,
    };
    use emulation_arm_interpreter::{ThumbAddressOperationExecutionOutcome, ThumbBranchExecutionOutcome, ThumbDataProcessingExecutionOutcome};

    use super::{
        Arm7tdmiThumbOpcodeFamily, classify_arm7tdmi_thumb_opcode_family, try_execute_arm7tdmi_thumb_opcode, try_execute_arm7tdmi_thumb_opcode_in_family,
    };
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
    fn classifies_thumb_load_store_families_for_cached_dispatch() {
        assert_eq!(classify_arm7tdmi_thumb_opcode_family(0x4800), Some(Arm7tdmiThumbOpcodeFamily::LoadStore));
    }

    #[test]
    fn execute_in_known_thumb_family_matches_generic_dispatch() {
        let mut generic_register_file = thumb_register_file();
        let mut generic_memory = RecordingMemory::default();
        let generic_execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut generic_register_file, &mut generic_memory, 0x21AB).unwrap();

        let mut cached_register_file = thumb_register_file();
        let mut cached_memory = RecordingMemory::default();
        let cached_execution_outcome =
            try_execute_arm7tdmi_thumb_opcode_in_family(&mut cached_register_file, &mut cached_memory, 0x21AB, Arm7tdmiThumbOpcodeFamily::DataProcessing)
                .unwrap();

        assert_eq!(cached_execution_outcome, generic_execution_outcome);
        assert_eq!(cached_register_file, generic_register_file);
        assert_eq!(cached_memory, generic_memory);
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

    #[test]
    fn dispatches_thumb_reserved_undefined_instructions_to_the_exception_family() {
        let mut register_file = thumb_register_file();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xE825).unwrap();

        assert_eq!(classify_arm7tdmi_thumb_opcode_family(0xE825), Some(Arm7tdmiThumbOpcodeFamily::Exception));
        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::Exception(
                Arm7tdmiThumbExceptionExecutionOutcome::UndefinedInstruction { comment_field: 0x25 },
            ))
        );
    }

    #[test]
    fn dispatches_thumb_conditional_branches_to_the_branch_family() {
        let mut register_file = thumb_register_file();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0104)
            .unwrap();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xD001).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiThumbOpcodeExecutionOutcome::Branch(ThumbBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0106,
                target_execution_mode: ArmExecutionMode::Thumb,
            },))
        );
    }

    #[test]
    fn unsupported_breakpoint_class_remains_unclassified() {
        let mut register_file = thumb_register_file();

        let execution_outcome = try_execute_arm7tdmi_thumb_opcode(&mut register_file, &mut RecordingMemory::default(), 0xBE00).unwrap();

        assert_eq!(execution_outcome, None);
    }

    fn thumb_register_file() -> ArmRegisterFile {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        register_file
    }
}
