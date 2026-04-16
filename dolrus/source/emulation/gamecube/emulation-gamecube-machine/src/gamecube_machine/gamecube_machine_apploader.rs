use common_errors::DolrusError;
use emulation_common_loader::{
    GcWiiApploaderCallbackKind, GcWiiApploaderMainCallCompletion, complete_gc_wii_apploader_close_call, complete_gc_wii_apploader_main_call,
    execute_gc_wii_apploader_callback_until_return, resolve_gc_wii_apploader_callback_start_address, validate_gc_wii_staged_mem1_reservations,
};
use emulation_gamecube_loader::{GameCubeProgramLoadReport, build_gamecube_bootstrap_mem1_reservations};
use emulation_powerpc_interpreter::InterpreterStepBudget;

use super::GameCubeMachine;
use crate::{GameCubeMachineApploaderMainLoopDisposition, GameCubeMachineApploaderTransferRequest, GameCubeMachineGekkoBootPhase};

const GAMECUBE_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

impl GameCubeMachine {
    pub(crate) fn execute_current_apploader_callback_from_main_ram_until_return(
        &mut self,
        maximum_instruction_count: u64,
    ) -> Result<u64, DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        let expected_return_address = self.gekko_boot_state.link_register() & !0x3;
        let mut execution_state = self.read_gekko_boot_execution_state()?;
        let callback_execution = execute_gc_wii_apploader_callback_until_return(
            "gamecube machine",
            shared_callback_kind_for_phase(current_phase),
            current_phase.as_str(),
            expected_return_address,
            maximum_instruction_count,
            &mut execution_state,
            |execution_state| {
                self.execute_gekko_instructions_from_main_ram(execution_state, InterpreterStepBudget::new(1))?;
                Ok(())
            },
            |execution_state| execution_state.program_counter(),
        )?;

        if callback_execution.should_capture_bootstrap_state() {
            self.capture_apploader_bootstrap_state_from_main_ram()?;
        }
        self.gekko_boot_state
            .capture_execution_state(&execution_state, callback_execution.call_return_value_is_available());

        Ok(callback_execution.executed_instruction_count())
    }

    pub(crate) fn begin_apploader_init_call(&mut self) -> Result<(), DolrusError> {
        let init_function_address = resolve_gc_wii_apploader_callback_start_address(
            "gamecube machine",
            GcWiiApploaderCallbackKind::Init,
            self.gekko_boot_state.boot_phase().as_str(),
            "the entry phase",
            self.gekko_boot_state.boot_phase() == GameCubeMachineGekkoBootPhase::Entry,
            || {
                self.read_apploader_bootstrap_state()
                    .map(|bootstrap_state| bootstrap_state.init_function_address())
            },
        )?;

        self.gekko_boot_state
            .begin_apploader_init(self.apploader_bootstrap_surface, init_function_address);
        Ok(())
    }

    pub(crate) fn begin_apploader_main_call(&mut self) -> Result<(), DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        let main_function_address = resolve_gc_wii_apploader_callback_start_address(
            "gamecube machine",
            GcWiiApploaderCallbackKind::Main,
            current_phase.as_str(),
            "the init or main phase",
            current_phase == GameCubeMachineGekkoBootPhase::Init || current_phase == GameCubeMachineGekkoBootPhase::Main,
            || {
                self.read_apploader_bootstrap_state()
                    .map(|bootstrap_state| bootstrap_state.main_function_address())
            },
        )?;

        self.gekko_boot_state
            .begin_apploader_main(self.apploader_bootstrap_surface, main_function_address);
        Ok(())
    }

    pub(crate) fn complete_apploader_main_call_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<GameCubeMachineApploaderMainLoopDisposition, DolrusError> {
        match complete_gc_wii_apploader_main_call(
            "gamecube machine",
            self.gekko_boot_state.boot_phase().as_str(),
            self.gekko_boot_state.boot_phase() == GameCubeMachineGekkoBootPhase::Main,
            || self.gekko_boot_state.try_call_return_value(),
            || {
                self.read_apploader_bootstrap_state()
                    .map(|bootstrap_state| bootstrap_state.close_function_address())
            },
        )? {
            GcWiiApploaderMainCallCompletion::Continue => {}
            GcWiiApploaderMainCallCompletion::AdvanceToClose { close_function_address } => {
                self.gekko_boot_state
                    .begin_apploader_close(close_function_address);
                return Ok(GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose);
            }
        }

        self.capture_apploader_bootstrap_state_from_main_ram()?;
        self.satisfy_apploader_transfer_request_from_load_report(load_report)?;
        self.begin_apploader_main_call()?;

        Ok(GameCubeMachineApploaderMainLoopDisposition::Continue)
    }

    pub(crate) fn complete_apploader_close_call(&mut self) -> Result<u32, DolrusError> {
        let main_dol_entry_point_address = complete_gc_wii_apploader_close_call(
            "gamecube machine",
            self.gekko_boot_state.boot_phase().as_str(),
            self.gekko_boot_state.boot_phase() == GameCubeMachineGekkoBootPhase::Close,
            || self.gekko_boot_state.try_call_return_value(),
        )?;
        self.gekko_boot_state
            .begin_main_dol(main_dol_entry_point_address);

        Ok(main_dol_entry_point_address)
    }

    pub(crate) fn satisfy_apploader_transfer_request_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        let transfer_request = self.read_apploader_bootstrap_state()?.transfer_request();
        if transfer_request.byte_count() == 0 {
            return Ok(());
        }
        validate_gamecube_apploader_transfer_target_range(self, transfer_request)?;

        let disc_offset_bytes = u64::from(transfer_request.disc_offset_word_units())
            .checked_mul(GAMECUBE_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT)
            .ok_or_else(|| DolrusError::new("gamecube machine apploader transfer request disc offset overflowed"))?;
        let transfer_bytes = load_report
            .optical_disc_image()
            .read_bytes(disc_offset_bytes, u64::from(transfer_request.byte_count()))?;
        self.main_ram
            .write_bytes(transfer_request.target_address(), transfer_bytes)?;

        Ok(())
    }

    pub(crate) fn capture_apploader_bootstrap_state_from_main_ram(&mut self) -> Result<(), DolrusError> {
        self.apploader_bootstrap_state = Some(self.read_apploader_bootstrap_state_from_main_ram()?);
        Ok(())
    }
}

fn validate_gamecube_apploader_transfer_target_range(
    machine: &GameCubeMachine,
    transfer_request: GameCubeMachineApploaderTransferRequest,
) -> Result<(), DolrusError> {
    let reserved_regions = build_gamecube_bootstrap_mem1_reservations(machine.retained_ipl_apploader_handoff_state.as_ref())?;

    validate_gc_wii_staged_mem1_reservations(
        "gamecube machine",
        "apploader transfer payload",
        transfer_request.target_address(),
        transfer_request.byte_count(),
        &reserved_regions,
    )
}

fn shared_callback_kind_for_phase(boot_phase: GameCubeMachineGekkoBootPhase) -> Option<GcWiiApploaderCallbackKind> {
    match boot_phase {
        GameCubeMachineGekkoBootPhase::Entry => Some(GcWiiApploaderCallbackKind::Entry),
        GameCubeMachineGekkoBootPhase::Init => Some(GcWiiApploaderCallbackKind::Init),
        GameCubeMachineGekkoBootPhase::Main => Some(GcWiiApploaderCallbackKind::Main),
        GameCubeMachineGekkoBootPhase::Close => Some(GcWiiApploaderCallbackKind::Close),
        GameCubeMachineGekkoBootPhase::NotStarted
        | GameCubeMachineGekkoBootPhase::Ipl
        | GameCubeMachineGekkoBootPhase::BootDol
        | GameCubeMachineGekkoBootPhase::MainDolReady => None,
    }
}
