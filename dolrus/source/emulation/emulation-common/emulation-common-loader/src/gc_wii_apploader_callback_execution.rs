use common_errors::DolrusError;

use crate::GcWiiApploaderCallbackKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderCallbackExecutionResult {
    executed_instruction_count: u64,
    should_capture_bootstrap_state: bool,
    call_return_value_is_available: bool,
}

impl GcWiiApploaderCallbackExecutionResult {
    pub const fn executed_instruction_count(self) -> u64 {
        self.executed_instruction_count
    }

    pub const fn should_capture_bootstrap_state(self) -> bool {
        self.should_capture_bootstrap_state
    }

    pub const fn call_return_value_is_available(self) -> bool {
        self.call_return_value_is_available
    }
}

pub fn execute_gc_wii_apploader_callback_until_return<ExecutionState, ExecuteInstruction, ReadProgramCounter>(
    machine_name: &str,
    current_callback_kind: Option<GcWiiApploaderCallbackKind>,
    current_phase_name: &str,
    expected_return_address: u32,
    maximum_instruction_count: u64,
    execution_state: &mut ExecutionState,
    mut execute_instruction: ExecuteInstruction,
    read_program_counter: ReadProgramCounter,
) -> Result<GcWiiApploaderCallbackExecutionResult, DolrusError>
where
    ExecuteInstruction: FnMut(&mut ExecutionState) -> Result<(), DolrusError>,
    ReadProgramCounter: Fn(&ExecutionState) -> u32,
{
    let current_callback_kind = current_callback_kind.ok_or_else(|| {
        DolrusError::new(format!(
            "{machine_name} can only execute an apploader callback from the entry, init, main, or close phases but the current phase is {current_phase_name}"
        ))
    })?;
    let mut executed_instruction_count = 0;

    while executed_instruction_count < maximum_instruction_count {
        execute_instruction(execution_state)?;
        executed_instruction_count += 1;

        if read_program_counter(execution_state) == expected_return_address {
            return Ok(GcWiiApploaderCallbackExecutionResult {
                executed_instruction_count,
                should_capture_bootstrap_state: matches!(current_callback_kind, GcWiiApploaderCallbackKind::Entry | GcWiiApploaderCallbackKind::Init),
                call_return_value_is_available: matches!(current_callback_kind, GcWiiApploaderCallbackKind::Main | GcWiiApploaderCallbackKind::Close),
            });
        }
    }

    Err(DolrusError::new(format!(
        "{machine_name} apploader {} callback did not return to 0x{expected_return_address:08X} within {maximum_instruction_count} executed instruction(s)",
        current_callback_kind.as_str()
    )))
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderCallbackExecutionResult, execute_gc_wii_apploader_callback_until_return};
    use crate::GcWiiApploaderCallbackKind;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        program_counter: u32,
    }

    impl TestExecutionState {
        const fn new(program_counter: u32) -> Self {
            Self { program_counter }
        }
    }

    #[test]
    fn rejects_non_callback_phases() {
        let mut execution_state = TestExecutionState::new(0x8120_0000);

        let phase_error = execute_gc_wii_apploader_callback_until_return(
            "gamecube machine",
            None,
            "boot-dol",
            0x8130_0000,
            1,
            &mut execution_state,
            |_| Ok(()),
            |execution_state| execution_state.program_counter,
        )
        .unwrap_err();

        assert_eq!(
            phase_error.message(),
            "gamecube machine can only execute an apploader callback from the entry, init, main, or close phases but the current phase is boot-dol"
        );
    }

    #[test]
    fn marks_entry_callbacks_for_bootstrap_recapture_without_a_return_value() {
        let execution_result = execute_and_finish_callback(GcWiiApploaderCallbackKind::Entry, [0x8120_0004, 0x8130_0000], 0x8130_0000);

        assert_eq!(
            execution_result,
            GcWiiApploaderCallbackExecutionResult {
                executed_instruction_count: 2,
                should_capture_bootstrap_state: true,
                call_return_value_is_available: false,
            }
        );
    }

    #[test]
    fn marks_main_callbacks_for_return_value_capture_without_bootstrap_recapture() {
        let execution_result = execute_and_finish_callback(GcWiiApploaderCallbackKind::Main, [0x8120_0004, 0x8130_0000], 0x8130_0000);

        assert_eq!(
            execution_result,
            GcWiiApploaderCallbackExecutionResult {
                executed_instruction_count: 2,
                should_capture_bootstrap_state: false,
                call_return_value_is_available: true,
            }
        );
    }

    #[test]
    fn reports_the_callback_kind_when_execution_does_not_return() {
        let mut execution_state = TestExecutionState::new(0x8120_0000);

        let execution_error = execute_gc_wii_apploader_callback_until_return(
            "wii machine",
            Some(GcWiiApploaderCallbackKind::Close),
            "close",
            0x8130_0000,
            2,
            &mut execution_state,
            |execution_state| {
                execution_state.program_counter = execution_state.program_counter.wrapping_add(4);
                Ok(())
            },
            |execution_state| execution_state.program_counter,
        )
        .unwrap_err();

        assert_eq!(
            execution_error.message(),
            "wii machine apploader close callback did not return to 0x81300000 within 2 executed instruction(s)"
        );
    }

    fn execute_and_finish_callback(
        callback_kind: GcWiiApploaderCallbackKind,
        executed_program_counters: [u32; 2],
        expected_return_address: u32,
    ) -> GcWiiApploaderCallbackExecutionResult {
        let mut execution_state = TestExecutionState::new(0x8120_0000);
        let mut executed_program_counters = executed_program_counters.into_iter();

        execute_gc_wii_apploader_callback_until_return(
            "gamecube machine",
            Some(callback_kind),
            callback_kind.as_str(),
            expected_return_address,
            4,
            &mut execution_state,
            |execution_state| {
                execution_state.program_counter = executed_program_counters.next().unwrap();
                Ok(())
            },
            |execution_state| execution_state.program_counter,
        )
        .unwrap()
    }
}
