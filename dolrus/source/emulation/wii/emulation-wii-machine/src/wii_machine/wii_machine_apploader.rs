use common_errors::DolrusError;
use emulation_common_loader::{GcWiiApploaderCallbackKind, execute_gc_wii_apploader_callback_until_return, validate_gc_wii_staged_mem1_reservations};
use emulation_powerpc_interpreter::InterpreterStepBudget;
use emulation_wii_loader::{WiiProgramLoadReport, build_wii_bootstrap_mem1_reservations};

use super::WiiMachine;
use crate::{WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest};

const WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

impl WiiMachine {
    pub(crate) fn execute_current_apploader_callback_from_main_ram_until_return(
        &mut self,
        maximum_instruction_count: u64,
    ) -> Result<u64, DolrusError> {
        let current_phase = self.broadway_boot_state.apploader_phase();
        let expected_return_address = self.broadway_boot_state.link_register() & !0x3;
        let mut execution_state = self.read_broadway_boot_execution_state()?;
        let callback_execution = execute_gc_wii_apploader_callback_until_return(
            "wii machine",
            shared_callback_kind_for_phase(current_phase),
            current_phase.as_str(),
            expected_return_address,
            maximum_instruction_count,
            &mut execution_state,
            |execution_state| {
                self.execute_broadway_instructions_from_main_ram(execution_state, InterpreterStepBudget::new(1))?;
                Ok(())
            },
            |execution_state| execution_state.program_counter(),
        )?;

        if callback_execution.should_capture_bootstrap_state() {
            self.capture_apploader_bootstrap_state_from_main_ram()?;
        }
        self.broadway_boot_state
            .capture_execution_state(&execution_state, callback_execution.call_return_value_is_available());

        Ok(callback_execution.executed_instruction_count())
    }

    pub(crate) fn begin_apploader_init_call(&mut self) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Entry {
            return Err(DolrusError::new(format!(
                "wii machine can only begin the apploader init call from the entry phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let bootstrap_state = self.read_apploader_bootstrap_state()?;
        if bootstrap_state.init_function_address() == 0 {
            return Err(DolrusError::new(
                "wii machine cannot begin the apploader init call before the entry callback populates the init function address",
            ));
        }

        self.broadway_boot_state
            .begin_apploader_init(self.apploader_bootstrap_surface, bootstrap_state);
        Ok(())
    }

    pub(crate) fn begin_apploader_main_call(&mut self) -> Result<(), DolrusError> {
        let current_phase = self.broadway_boot_state.apploader_phase();
        if current_phase != WiiMachineApploaderPhase::Init && current_phase != WiiMachineApploaderPhase::Main {
            return Err(DolrusError::new(format!(
                "wii machine can only begin the apploader main call from the init or main phase but the current phase is {}",
                current_phase.as_str()
            )));
        }

        let bootstrap_state = self.read_apploader_bootstrap_state()?;
        if bootstrap_state.main_function_address() == 0 {
            return Err(DolrusError::new(
                "wii machine cannot begin the apploader main call before the entry callback populates the main function address",
            ));
        }

        self.broadway_boot_state
            .begin_apploader_main(self.apploader_bootstrap_surface, bootstrap_state);
        Ok(())
    }

    pub(crate) fn complete_apploader_main_call_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
    ) -> Result<WiiMachineApploaderMainLoopDisposition, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Main {
            return Err(DolrusError::new(format!(
                "wii machine can only complete an apploader main call from the main phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let should_continue_loading = self.broadway_boot_state.try_call_return_value()? != 0;
        if !should_continue_loading {
            let bootstrap_state = self.read_apploader_bootstrap_state()?;
            if bootstrap_state.close_function_address() == 0 {
                return Err(DolrusError::new(
                    "wii machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address",
                ));
            }
            self.broadway_boot_state.begin_apploader_close(bootstrap_state);
            return Ok(WiiMachineApploaderMainLoopDisposition::AdvanceToClose);
        }

        self.capture_apploader_bootstrap_state_from_main_ram()?;
        self.satisfy_apploader_transfer_request_from_load_report(load_report)?;
        self.begin_apploader_main_call()?;

        Ok(WiiMachineApploaderMainLoopDisposition::Continue)
    }

    pub(crate) fn complete_apploader_close_call(&mut self) -> Result<u32, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Close {
            return Err(DolrusError::new(format!(
                "wii machine can only complete an apploader close call from the close phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let main_dol_entry_point_address = self.broadway_boot_state.try_call_return_value()?;
        self.broadway_boot_state
            .begin_main_dol(main_dol_entry_point_address);

        Ok(main_dol_entry_point_address)
    }

    pub(crate) fn satisfy_apploader_transfer_request_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
    ) -> Result<(), DolrusError> {
        let partition_data_image = load_report.data_partition_image().ok_or_else(|| {
            DolrusError::new("wii machine requires a decrypted data partition image in the load report before apploader transfer requests can be serviced")
        })?;
        let transfer_request = self.read_apploader_bootstrap_state()?.transfer_request();
        if transfer_request.byte_count() == 0 {
            return Ok(());
        }
        validate_wii_apploader_transfer_target_range(load_report, transfer_request)?;

        let disc_offset_bytes = u64::from(transfer_request.disc_offset_word_units())
            .checked_mul(WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT)
            .ok_or_else(|| DolrusError::new("wii machine apploader transfer request disc offset overflowed"))?;
        let transfer_bytes = partition_data_image.read_bytes(disc_offset_bytes, u64::from(transfer_request.byte_count()))?;
        self.main_ram
            .write_bytes(transfer_request.target_address(), transfer_bytes)?;

        Ok(())
    }

    pub(crate) fn capture_apploader_bootstrap_state_from_main_ram(&mut self) -> Result<(), DolrusError> {
        self.apploader_bootstrap_state = Some(self.read_apploader_bootstrap_state_from_main_ram()?);
        Ok(())
    }
}

fn validate_wii_apploader_transfer_target_range(
    load_report: &WiiProgramLoadReport,
    transfer_request: WiiMachineApploaderTransferRequest,
) -> Result<(), DolrusError> {
    let reserved_regions = build_wii_bootstrap_mem1_reservations(
        load_report
            .decrypted_partition_boot_metadata()
            .map(|boot_metadata| boot_metadata.fst_maximum_size_bytes()),
    )?;

    validate_gc_wii_staged_mem1_reservations(
        "wii machine",
        "apploader transfer payload",
        transfer_request.target_address(),
        transfer_request.byte_count(),
        &reserved_regions,
    )
}

fn shared_callback_kind_for_phase(apploader_phase: WiiMachineApploaderPhase) -> Option<GcWiiApploaderCallbackKind> {
    match apploader_phase {
        WiiMachineApploaderPhase::Entry => Some(GcWiiApploaderCallbackKind::Entry),
        WiiMachineApploaderPhase::Init => Some(GcWiiApploaderCallbackKind::Init),
        WiiMachineApploaderPhase::Main => Some(GcWiiApploaderCallbackKind::Main),
        WiiMachineApploaderPhase::Close => Some(GcWiiApploaderCallbackKind::Close),
        WiiMachineApploaderPhase::NotStarted | WiiMachineApploaderPhase::BootDol | WiiMachineApploaderPhase::MainDolReady => None,
    }
}
