use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::should_execute_arm_opcode;

use crate::Arm7tdmiMemory;
use crate::arm7tdmi_arm_single_data_swap_execution_outcome::Arm7tdmiArmSingleDataSwapExecutionOutcome;
use crate::arm7tdmi_arm_single_data_swap_opcode::{Arm7tdmiArmSingleDataSwapOpcode, decode_arm7tdmi_arm_single_data_swap_opcode};

pub fn try_execute_arm7tdmi_arm_single_data_swap_opcode(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    opcode: u32,
) -> Result<Option<Arm7tdmiArmSingleDataSwapExecutionOutcome>, DolrusError> {
    let Some(single_data_swap_opcode) = decode_arm7tdmi_arm_single_data_swap_opcode(opcode) else {
        return Ok(None);
    };

    if register_file.program_status_register().execution_mode() != ArmExecutionMode::Arm {
        return Err(arm7tdmi_arm_single_data_swap_execution_mode_error());
    }

    if !should_execute_arm_opcode(opcode, register_file.program_status_register()) {
        return Ok(Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::ConditionFailed));
    }

    execute_arm7tdmi_arm_single_data_swap(register_file, memory, single_data_swap_opcode).map(Some)
}

fn execute_arm7tdmi_arm_single_data_swap(
    register_file: &mut ArmRegisterFile,
    memory: &mut impl Arm7tdmiMemory,
    single_data_swap_opcode: Arm7tdmiArmSingleDataSwapOpcode,
) -> Result<Arm7tdmiArmSingleDataSwapExecutionOutcome, DolrusError> {
    let address = register_file.read_register(single_data_swap_opcode.base_register_index)?;
    let loaded_value = memory.load(address, single_data_swap_opcode.access_width)?;
    // mGBA uses the raw source register value here rather than the STR-style
    // program-counter-plus-four path, so the current seam mirrors that.
    let stored_value = register_file.read_register(single_data_swap_opcode.source_register_index)?;
    memory.store(address, single_data_swap_opcode.access_width, stored_value)?;
    register_file.write_register(single_data_swap_opcode.destination_register_index, loaded_value)?;

    Ok(Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
        register_index: single_data_swap_opcode.destination_register_index,
        value: loaded_value,
    })
}

fn arm7tdmi_arm_single_data_swap_execution_mode_error() -> DolrusError {
    DolrusError::new("arm7tdmi ARM single-data-swap execution requires ARM state")
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

    use super::try_execute_arm7tdmi_arm_single_data_swap_opcode;
    use crate::arm7tdmi_default_memory_access::{Arm7tdmiAlignedMemory, load_arm7tdmi_default_memory, store_arm7tdmi_default_memory};
    use crate::{Arm7tdmiArmSingleDataSwapExecutionOutcome, Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

    #[derive(Default)]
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

    #[derive(Default)]
    struct DefaultAccessMemory {
        word_value: u32,
        last_word_load_address: Option<u32>,
        last_word_store: Option<(u32, u32)>,
    }

    impl Arm7tdmiAlignedMemory for DefaultAccessMemory {
        fn load_byte(
            &mut self,
            _address: u32,
        ) -> Result<u8, DolrusError> {
            Ok(0)
        }

        fn load_halfword_aligned(
            &mut self,
            _aligned_address: u32,
        ) -> Result<u16, DolrusError> {
            Ok(0)
        }

        fn load_word_aligned(
            &mut self,
            aligned_address: u32,
        ) -> Result<u32, DolrusError> {
            self.last_word_load_address = Some(aligned_address);
            Ok(self.word_value)
        }

        fn store_byte(
            &mut self,
            _address: u32,
            _value: u8,
        ) -> Result<(), DolrusError> {
            Ok(())
        }

        fn store_halfword_aligned(
            &mut self,
            _aligned_address: u32,
            _value: u16,
        ) -> Result<(), DolrusError> {
            Ok(())
        }

        fn store_word_aligned(
            &mut self,
            aligned_address: u32,
            value: u32,
        ) -> Result<(), DolrusError> {
            self.last_word_store = Some((aligned_address, value));
            Ok(())
        }
    }

    impl Arm7tdmiMemory for DefaultAccessMemory {
        fn load(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
        ) -> Result<u32, DolrusError> {
            load_arm7tdmi_default_memory(self, address, access_width)
        }

        fn store(
            &mut self,
            address: u32,
            access_width: Arm7tdmiMemoryAccessWidth,
            value: u32,
        ) -> Result<(), DolrusError> {
            store_arm7tdmi_default_memory(self, address, access_width, value)
        }
    }

    #[test]
    fn ignores_non_matching_and_reserved_single_data_swap_opcodes() {
        let mut register_file = ArmRegisterFile::default();
        let mut memory = RecordingMemory::default();

        let non_matching_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE592_1000).unwrap();
        let reserved_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE102_1193).unwrap();

        assert_eq!(non_matching_outcome, None);
        assert_eq!(reserved_outcome, None);
        assert!(memory.accesses.is_empty());
    }

    #[test]
    fn reports_condition_failures_without_mutating_registers_or_memory() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        register_file.write_register(1, 0x1234_5678).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0xCAFE_BABE,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0x0102_1093).unwrap();

        assert_eq!(execution_outcome, Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::ConditionFailed));
        assert_eq!(register_file.read_register(1).unwrap(), 0x1234_5678);
        assert!(memory.accesses.is_empty());
    }

    #[test]
    fn executes_byte_swaps_and_writes_the_loaded_value_to_the_destination_register() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0003).unwrap();
        register_file.write_register(4, 0x1234_56AB).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_00CD,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE142_3094).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
                register_index: 3,
                value: 0x0000_00CD,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x0000_00CD);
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
    fn reads_the_source_register_before_overwriting_the_same_destination_register() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(2, 0x0200_0000).unwrap();
        register_file.write_register(3, 0x0000_0055).unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0x0000_00AA,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE142_3093).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
                register_index: 3,
                value: 0x0000_00AA,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x0000_00AA);
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Load {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Byte,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Byte,
                    value: 0x0000_0055,
                },
            ]
        );
    }

    #[test]
    fn stores_the_program_counter_value_directly_like_mgba() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(0, 0x0200_0000).unwrap();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();
        let mut memory = RecordingMemory {
            next_load_value: 0xDEAD_BEEF,
            ..RecordingMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE100_109F).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
                register_index: 1,
                value: 0xDEAD_BEEF,
            })
        );
        assert_eq!(
            memory.accesses,
            vec![
                RecordedMemoryAccess::Load {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                },
                RecordedMemoryAccess::Store {
                    address: 0x0200_0000,
                    access_width: Arm7tdmiMemoryAccessWidth::Word,
                    value: 0x0800_0008,
                },
            ]
        );
    }

    #[test]
    fn applies_default_arm7tdmi_word_rotation_rules_to_unaligned_swap_addresses() {
        let mut register_file = ArmRegisterFile::default();
        register_file.write_register(1, 0x0800_0001).unwrap();
        register_file.write_register(2, 0xAABB_CCDD).unwrap();
        let mut memory = DefaultAccessMemory {
            word_value: 0x1122_3344,
            ..DefaultAccessMemory::default()
        };

        let execution_outcome = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE101_3092).unwrap();

        assert_eq!(
            execution_outcome,
            Some(Arm7tdmiArmSingleDataSwapExecutionOutcome::RegisterWrite {
                register_index: 3,
                value: 0x4411_2233,
            })
        );
        assert_eq!(register_file.read_register(3).unwrap(), 0x4411_2233);
        assert_eq!(memory.last_word_load_address, Some(0x0800_0000));
        assert_eq!(memory.last_word_store, Some((0x0800_0000, 0xAABB_CCDD)));
    }

    #[test]
    fn rejects_execution_from_thumb_state() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
        register_file.apply_cpsr(program_status_register).unwrap();
        let mut memory = RecordingMemory::default();

        let error = try_execute_arm7tdmi_arm_single_data_swap_opcode(&mut register_file, &mut memory, 0xE102_1093).unwrap_err();

        assert_eq!(error.message(), "arm7tdmi ARM single-data-swap execution requires ARM state");
    }
}
