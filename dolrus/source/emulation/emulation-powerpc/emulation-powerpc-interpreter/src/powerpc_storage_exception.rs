use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::powerpc_block_address_translation::PowerPcAddressTranslationFault;

pub const POWERPC_DATA_STORAGE_VECTOR_ADDRESS: u32 = 0x8000_0300;
pub const POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS: u32 = 0x8000_0400;

const POWERPC_STORAGE_EXCEPTION_PAGE_FAULT_BIT: u32 = 1 << 30;
const POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_STORE_BIT: u32 = 1 << 25;

pub trait PowerPcStorageExceptionExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn set_data_storage_interrupt_status_register_value(
        &mut self,
        data_storage_interrupt_status_register: u32,
    );

    fn set_data_address_register_value(
        &mut self,
        data_address_register: u32,
    );

    fn set_srr0_value(
        &mut self,
        srr0: u32,
    );

    fn set_srr1_value(
        &mut self,
        srr1: u32,
    );

    fn set_machine_state_register_value(
        &mut self,
        machine_state_register: MachineStateRegister,
    );

    fn set_program_counter_value(
        &mut self,
        program_counter: u32,
    );
}

pub fn execute_storage_exception_from_address_translation_fault<ExecutionState>(
    execution_state: &mut ExecutionState,
    current_instruction_address: u32,
    translation_fault: PowerPcAddressTranslationFault,
) where
    ExecutionState: PowerPcStorageExceptionExecutionState,
{
    let saved_machine_state_register = execution_state.machine_state_register_value();

    match translation_fault {
        PowerPcAddressTranslationFault::InstructionPageFault { effective_address } => {
            execution_state.set_srr0_value(effective_address);
            execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits() | POWERPC_STORAGE_EXCEPTION_PAGE_FAULT_BIT);
            execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
            execution_state.set_program_counter_value(POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS);
        }
        PowerPcAddressTranslationFault::InstructionProtectionFault { effective_address } => {
            execution_state.set_srr0_value(effective_address);
            execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits());
            execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
            execution_state.set_program_counter_value(POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS);
        }
        PowerPcAddressTranslationFault::DataPageFault { effective_address, is_write } => {
            execution_state.set_data_storage_interrupt_status_register_value(
                POWERPC_STORAGE_EXCEPTION_PAGE_FAULT_BIT
                    | if is_write {
                        POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_STORE_BIT
                    } else {
                        0
                    },
            );
            execution_state.set_data_address_register_value(effective_address);
            execution_state.set_srr0_value(current_instruction_address);
            execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits());
            execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
            execution_state.set_program_counter_value(POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
        }
        PowerPcAddressTranslationFault::DataProtectionFault { effective_address, is_write } => {
            execution_state.set_data_storage_interrupt_status_register_value(if is_write {
                POWERPC_DATA_STORAGE_INTERRUPT_STATUS_REGISTER_STORE_BIT
            } else {
                0
            });
            execution_state.set_data_address_register_value(effective_address);
            execution_state.set_srr0_value(current_instruction_address);
            execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits());
            execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
            execution_state.set_program_counter_value(POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use crate::powerpc_block_address_translation::PowerPcAddressTranslationFault;

    use super::{
        POWERPC_DATA_STORAGE_VECTOR_ADDRESS, POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS, PowerPcStorageExceptionExecutionState,
        execute_storage_exception_from_address_translation_fault,
    };

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        data_storage_interrupt_status_register: u32,
        data_address_register: u32,
        srr0: u32,
        srr1: u32,
        program_counter: u32,
    }

    impl PowerPcStorageExceptionExecutionState for TestExecutionState {
        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn set_data_storage_interrupt_status_register_value(
            &mut self,
            data_storage_interrupt_status_register: u32,
        ) {
            self.data_storage_interrupt_status_register = data_storage_interrupt_status_register;
        }

        fn set_data_address_register_value(
            &mut self,
            data_address_register: u32,
        ) {
            self.data_address_register = data_address_register;
        }

        fn set_srr0_value(
            &mut self,
            srr0: u32,
        ) {
            self.srr0 = srr0;
        }

        fn set_srr1_value(
            &mut self,
            srr1: u32,
        ) {
            self.srr1 = srr1;
        }

        fn set_machine_state_register_value(
            &mut self,
            machine_state_register: MachineStateRegister,
        ) {
            self.machine_state_register = machine_state_register;
        }

        fn set_program_counter_value(
            &mut self,
            program_counter: u32,
        ) {
            self.program_counter = program_counter;
        }
    }

    #[test]
    fn takes_instruction_storage_page_faults_on_the_instruction_vector() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false),
            data_storage_interrupt_status_register: 0xFFFF_FFFF,
            data_address_register: 0xDEAD_BEEF,
            srr0: 0,
            srr1: 0,
            program_counter: 0x9000_3400,
        };

        execute_storage_exception_from_address_translation_fault(
            &mut execution_state,
            0x9000_3400,
            PowerPcAddressTranslationFault::InstructionPageFault {
                effective_address: 0x9000_3400,
            },
        );

        assert_eq!(
            execution_state,
            TestExecutionState {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                data_storage_interrupt_status_register: 0xFFFF_FFFF,
                data_address_register: 0xDEAD_BEEF,
                srr0: 0x9000_3400,
                srr1: 0x4000_4020,
                program_counter: POWERPC_INSTRUCTION_STORAGE_VECTOR_ADDRESS,
            }
        );
    }

    #[test]
    fn takes_data_storage_page_faults_on_the_data_vector_and_records_dar_and_dsisr() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
            data_storage_interrupt_status_register: 0,
            data_address_register: 0,
            srr0: 0,
            srr1: 0,
            program_counter: 0x8000_3400,
        };

        execute_storage_exception_from_address_translation_fault(
            &mut execution_state,
            0x8000_3400,
            PowerPcAddressTranslationFault::DataPageFault {
                effective_address: 0x9000_3200,
                is_write: true,
            },
        );

        assert_eq!(
            execution_state,
            TestExecutionState {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                data_storage_interrupt_status_register: 0x4200_0000,
                data_address_register: 0x9000_3200,
                srr0: 0x8000_3400,
                srr1: 0x0010,
                program_counter: POWERPC_DATA_STORAGE_VECTOR_ADDRESS,
            }
        );
    }

    #[test]
    fn takes_data_storage_protection_faults_without_setting_the_page_fault_status_bit() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
            data_storage_interrupt_status_register: 0,
            data_address_register: 0,
            srr0: 0,
            srr1: 0,
            program_counter: 0x8000_3400,
        };

        execute_storage_exception_from_address_translation_fault(
            &mut execution_state,
            0x8000_3400,
            PowerPcAddressTranslationFault::DataProtectionFault {
                effective_address: 0x9000_3200,
                is_write: true,
            },
        );

        assert_eq!(execution_state.data_storage_interrupt_status_register, 0x0200_0000);
        assert_eq!(execution_state.data_address_register, 0x9000_3200);
        assert_eq!(execution_state.srr0, 0x8000_3400);
        assert_eq!(execution_state.srr1, 0x0010);
        assert_eq!(execution_state.program_counter, POWERPC_DATA_STORAGE_VECTOR_ADDRESS);
    }
}
