use common_errors::DolrusError;
use emulation_powerpc_interpreter::InterpreterStepBudget;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use crate::{WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest};

const WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

impl WiiMachine {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn execute_current_apploader_callback_from_main_ram_until_return(
        &mut self,
        maximum_instruction_count: u64,
    ) -> Result<u64, DolrusError> {
        let current_phase = self.broadway_boot_state.apploader_phase();
        if !matches!(
            current_phase,
            WiiMachineApploaderPhase::Entry | WiiMachineApploaderPhase::Init | WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close
        ) {
            return Err(DolrusError::new(format!(
                "wii machine can only execute an apploader callback from the entry, init, main, or close phases but the current phase is {}",
                current_phase.as_str()
            )));
        }

        let expected_return_address = self.broadway_boot_state.link_register() & !0x3;
        let mut execution_state = self.read_broadway_boot_execution_state()?;
        let mut executed_instruction_count = 0;

        while executed_instruction_count < maximum_instruction_count {
            self.execute_broadway_instructions_from_main_ram(&mut execution_state, InterpreterStepBudget::new(1))?;
            executed_instruction_count += 1;

            if execution_state.program_counter() == expected_return_address {
                self.broadway_boot_state.capture_execution_state(
                    &execution_state,
                    matches!(current_phase, WiiMachineApploaderPhase::Main | WiiMachineApploaderPhase::Close),
                );
                return Ok(executed_instruction_count);
            }
        }

        Err(DolrusError::new(format!(
            "wii machine apploader {} callback did not return to 0x{expected_return_address:08X} within {maximum_instruction_count} executed instruction(s)",
            current_phase.as_str()
        )))
    }

    pub(crate) fn begin_apploader_init_call(&mut self) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Entry {
            return Err(DolrusError::new(format!(
                "wii machine can only begin the apploader init call from the entry phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let function_table = self.read_apploader_entry_function_table()?;
        if function_table.init_function_address() == 0 {
            return Err(DolrusError::new(
                "wii machine cannot begin the apploader init call before the entry callback populates the init function address",
            ));
        }

        self.broadway_boot_state
            .begin_apploader_init(self.apploader_bootstrap_surface, function_table);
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

        let function_table = self.read_apploader_entry_function_table()?;
        if function_table.main_function_address() == 0 {
            return Err(DolrusError::new(
                "wii machine cannot begin the apploader main call before the entry callback populates the main function address",
            ));
        }

        self.broadway_boot_state
            .begin_apploader_main(self.apploader_bootstrap_surface, function_table);
        Ok(())
    }

    pub(crate) fn read_apploader_entry_function_table(&self) -> Result<WiiMachineApploaderEntryFunctionTable, DolrusError> {
        Ok(WiiMachineApploaderEntryFunctionTable::new(
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.init_function_pointer_address())?,
            self.main_ram
                .read_u32(self.apploader_bootstrap_surface.main_function_pointer_address())?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .close_function_pointer_address(),
            )?,
        ))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn write_apploader_entry_function_table(
        &mut self,
        function_table: WiiMachineApploaderEntryFunctionTable,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface.init_function_pointer_address(),
            function_table.init_function_address(),
        )?;
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface.main_function_pointer_address(),
            function_table.main_function_address(),
        )?;
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface
                .close_function_pointer_address(),
            function_table.close_function_address(),
        )?;
        Ok(())
    }

    pub(crate) fn read_apploader_transfer_request(&self) -> Result<WiiMachineApploaderTransferRequest, DolrusError> {
        Ok(WiiMachineApploaderTransferRequest::new(
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_target_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_length_pointer_address(),
            )?,
            self.main_ram.read_u32(
                self.apploader_bootstrap_surface
                    .transfer_disc_offset_pointer_address(),
            )?,
        ))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn write_apploader_transfer_request(
        &mut self,
        transfer_request: WiiMachineApploaderTransferRequest,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface
                .transfer_target_pointer_address(),
            transfer_request.target_address(),
        )?;
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface
                .transfer_length_pointer_address(),
            transfer_request.byte_count(),
        )?;
        self.main_ram.write_u32(
            self.apploader_bootstrap_surface
                .transfer_disc_offset_pointer_address(),
            transfer_request.disc_offset_word_units(),
        )?;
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
            let close_function_address = self.read_apploader_close_function_address(
                "wii machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address",
            )?;
            self.broadway_boot_state
                .begin_apploader_close(close_function_address);
            return Ok(WiiMachineApploaderMainLoopDisposition::AdvanceToClose);
        }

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
        let transfer_request = self.read_apploader_transfer_request()?;
        if transfer_request.byte_count() == 0 {
            return Ok(());
        }

        let disc_offset_bytes = u64::from(transfer_request.disc_offset_word_units())
            .checked_mul(WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT)
            .ok_or_else(|| DolrusError::new("wii machine apploader transfer request disc offset overflowed"))?;
        let transfer_bytes = partition_data_image.read_bytes(disc_offset_bytes, u64::from(transfer_request.byte_count()))?;
        self.main_ram
            .write_bytes(transfer_request.target_address(), transfer_bytes)?;

        Ok(())
    }

    fn read_apploader_close_function_address(
        &self,
        missing_close_function_message: &str,
    ) -> Result<u32, DolrusError> {
        let function_table = self.read_apploader_entry_function_table()?;
        if function_table.close_function_address() == 0 {
            return Err(DolrusError::new(missing_close_function_message));
        }

        Ok(function_table.close_function_address())
    }
}
