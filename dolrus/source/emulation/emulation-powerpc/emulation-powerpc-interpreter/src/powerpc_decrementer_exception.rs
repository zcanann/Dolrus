use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::{powerpc_program_exception::POWERPC_PROGRAM_VECTOR_ADDRESS, powerpc_system_call::POWERPC_SYSTEM_CALL_VECTOR_ADDRESS};

pub const POWERPC_DECREMENTER_VECTOR_ADDRESS: u32 = 0x8000_0900;

pub trait PowerPcDecrementerExceptionExecutionState {
    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn pending_decrementer_exception_value(&self) -> bool;

    fn program_counter_value(&self) -> u32;

    fn set_pending_decrementer_exception_value(
        &mut self,
        pending_decrementer_exception: bool,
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

pub fn execute_pending_decrementer_exception<ExecutionState>(
    execution_state: &mut ExecutionState,
    decrementer_value_before_tick: u32,
) where
    ExecutionState: PowerPcDecrementerExceptionExecutionState,
{
    if decrementer_value_before_tick == 0 {
        execution_state.set_pending_decrementer_exception_value(true);
    }

    if !execution_state.pending_decrementer_exception_value() {
        return;
    }

    let saved_machine_state_register = execution_state.machine_state_register_value();
    if !saved_machine_state_register.external_interrupt_enabled {
        return;
    }

    let resume_program_counter = execution_state.program_counter_value();
    if !powerpc_decrementer_exception_can_interrupt_program_counter(resume_program_counter) {
        return;
    }

    execution_state.set_pending_decrementer_exception_value(false);
    execution_state.set_srr0_value(resume_program_counter);
    execution_state.set_srr1_value(saved_machine_state_register.to_powerpc_bits());
    execution_state.set_machine_state_register_value(MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false));
    execution_state.set_program_counter_value(POWERPC_DECREMENTER_VECTOR_ADDRESS);
}

const fn powerpc_decrementer_exception_can_interrupt_program_counter(program_counter: u32) -> bool {
    !matches!(
        program_counter,
        POWERPC_PROGRAM_VECTOR_ADDRESS | POWERPC_SYSTEM_CALL_VECTOR_ADDRESS | POWERPC_DECREMENTER_VECTOR_ADDRESS
    )
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::{POWERPC_DECREMENTER_VECTOR_ADDRESS, PowerPcDecrementerExceptionExecutionState, execute_pending_decrementer_exception};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        pending_decrementer_exception: bool,
        program_counter: u32,
        srr0: u32,
        srr1: u32,
    }

    impl PowerPcDecrementerExceptionExecutionState for TestExecutionState {
        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn pending_decrementer_exception_value(&self) -> bool {
            self.pending_decrementer_exception
        }

        fn program_counter_value(&self) -> u32 {
            self.program_counter
        }

        fn set_pending_decrementer_exception_value(
            &mut self,
            pending_decrementer_exception: bool,
        ) {
            self.pending_decrementer_exception = pending_decrementer_exception;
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
    fn captures_the_retired_next_program_counter_and_machine_state_when_the_decrementer_underflows() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new_with_external_interrupt_enabled(PowerPcPrivilegeLevel::User, true, true, true),
            pending_decrementer_exception: false,
            program_counter: 0x8000_3104,
            srr0: 0xDEAD_BEEF,
            srr1: 0xCAFE_BABE,
        };

        execute_pending_decrementer_exception(&mut execution_state, 0);

        assert_eq!(
            execution_state,
            TestExecutionState {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                pending_decrementer_exception: false,
                program_counter: POWERPC_DECREMENTER_VECTOR_ADDRESS,
                srr0: 0x8000_3104,
                srr1: 0xC030,
            }
        );
    }

    #[test]
    fn does_not_override_an_already_modeled_exception_vector_entry() {
        let original_execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
            pending_decrementer_exception: true,
            program_counter: 0x8000_0700,
            srr0: 0xDEAD_BEEF,
            srr1: 0xCAFE_BABE,
        };
        let mut execution_state = original_execution_state;

        execute_pending_decrementer_exception(&mut execution_state, 0);

        assert_eq!(execution_state, original_execution_state);
    }

    #[test]
    fn ignores_non_underflowing_decrementer_ticks() {
        let original_execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false),
            pending_decrementer_exception: false,
            program_counter: 0x8000_3104,
            srr0: 0xDEAD_BEEF,
            srr1: 0xCAFE_BABE,
        };
        let mut execution_state = original_execution_state;

        execute_pending_decrementer_exception(&mut execution_state, 1);

        assert_eq!(execution_state, original_execution_state);
    }

    #[test]
    fn ignores_underflow_when_external_interrupts_are_disabled() {
        let original_execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
            pending_decrementer_exception: false,
            program_counter: 0x8000_3104,
            srr0: 0xDEAD_BEEF,
            srr1: 0xCAFE_BABE,
        };
        let mut execution_state = original_execution_state;

        execute_pending_decrementer_exception(&mut execution_state, 0);

        assert_eq!(
            execution_state,
            TestExecutionState {
                pending_decrementer_exception: true,
                ..original_execution_state
            }
        );
    }

    #[test]
    fn delivers_a_latched_pending_underflow_once_external_interrupts_are_enabled() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new_with_external_interrupt_enabled(PowerPcPrivilegeLevel::Supervisor, false, false, true),
            pending_decrementer_exception: true,
            program_counter: 0x8000_3108,
            srr0: 0xDEAD_BEEF,
            srr1: 0xCAFE_BABE,
        };

        execute_pending_decrementer_exception(&mut execution_state, 0xFFFF_FFFE);

        assert_eq!(
            execution_state,
            TestExecutionState {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                pending_decrementer_exception: false,
                program_counter: POWERPC_DECREMENTER_VECTOR_ADDRESS,
                srr0: 0x8000_3108,
                srr1: 0x8000,
            }
        );
    }
}
