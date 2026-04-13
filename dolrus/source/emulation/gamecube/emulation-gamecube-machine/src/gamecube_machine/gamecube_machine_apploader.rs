use common_errors::DolrusError;
use emulation_common_loader::{GcWiiReservedMem1Region, validate_gc_wii_staged_mem1_reservations};
use emulation_gamecube_loader::GameCubeProgramLoadReport;
use emulation_powerpc_interpreter::InterpreterStepBudget;

use super::GameCubeMachine;
use crate::{
    GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineApploaderMainLoopDisposition, GameCubeMachineApploaderTransferRequest,
    GameCubeMachineGekkoBootPhase,
};

const GAMECUBE_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

impl GameCubeMachine {
    pub(crate) fn execute_current_apploader_callback_from_main_ram_until_return(
        &mut self,
        maximum_instruction_count: u64,
    ) -> Result<u64, DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        if !matches!(
            current_phase,
            GameCubeMachineGekkoBootPhase::Entry
                | GameCubeMachineGekkoBootPhase::Init
                | GameCubeMachineGekkoBootPhase::Main
                | GameCubeMachineGekkoBootPhase::Close
        ) {
            return Err(DolrusError::new(format!(
                "gamecube machine can only execute an apploader callback from the entry, init, main, or close phases but the current phase is {}",
                current_phase.as_str()
            )));
        }

        let expected_return_address = self.gekko_boot_state.link_register() & !0x3;
        let mut execution_state = self.read_gekko_boot_execution_state()?;
        let mut executed_instruction_count = 0;

        while executed_instruction_count < maximum_instruction_count {
            self.execute_gekko_instructions_from_main_ram(&mut execution_state, InterpreterStepBudget::new(1))?;
            executed_instruction_count += 1;

            if execution_state.program_counter() == expected_return_address {
                if matches!(current_phase, GameCubeMachineGekkoBootPhase::Entry | GameCubeMachineGekkoBootPhase::Init) {
                    self.capture_apploader_entry_function_table_from_main_ram()?;
                }
                self.gekko_boot_state.capture_execution_state(
                    &execution_state,
                    matches!(current_phase, GameCubeMachineGekkoBootPhase::Main | GameCubeMachineGekkoBootPhase::Close),
                );
                return Ok(executed_instruction_count);
            }
        }

        Err(DolrusError::new(format!(
            "gamecube machine apploader {} callback did not return to 0x{expected_return_address:08X} within {maximum_instruction_count} executed instruction(s)",
            current_phase.as_str()
        )))
    }

    pub(crate) fn begin_apploader_init_call(&mut self) -> Result<(), DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::Entry {
            return Err(DolrusError::new(format!(
                "gamecube machine can only begin the apploader init call from the entry phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        let function_table = self.read_apploader_entry_function_table()?;
        if function_table.init_function_address() == 0 {
            return Err(DolrusError::new(
                "gamecube machine cannot begin the apploader init call before the entry callback populates the init function address",
            ));
        }

        self.gekko_boot_state
            .begin_apploader_init(self.apploader_bootstrap_surface, function_table);
        Ok(())
    }

    pub(crate) fn begin_apploader_main_call(&mut self) -> Result<(), DolrusError> {
        let current_phase = self.gekko_boot_state.boot_phase();
        if current_phase != GameCubeMachineGekkoBootPhase::Init && current_phase != GameCubeMachineGekkoBootPhase::Main {
            return Err(DolrusError::new(format!(
                "gamecube machine can only begin the apploader main call from the init or main phase but the current phase is {}",
                current_phase.as_str()
            )));
        }

        let function_table = self.read_apploader_entry_function_table()?;
        if function_table.main_function_address() == 0 {
            return Err(DolrusError::new(
                "gamecube machine cannot begin the apploader main call before the entry callback populates the main function address",
            ));
        }

        self.gekko_boot_state
            .begin_apploader_main(self.apploader_bootstrap_surface, function_table);
        Ok(())
    }

    pub(crate) fn read_apploader_entry_function_table(&self) -> Result<GameCubeMachineApploaderEntryFunctionTable, DolrusError> {
        match self.apploader_entry_function_table {
            Some(function_table) => Ok(function_table),
            None => self.read_apploader_entry_function_table_from_main_ram(),
        }
    }

    pub(crate) fn read_apploader_transfer_request(&self) -> Result<GameCubeMachineApploaderTransferRequest, DolrusError> {
        Ok(GameCubeMachineApploaderTransferRequest::new(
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

    pub(crate) fn complete_apploader_main_call_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<GameCubeMachineApploaderMainLoopDisposition, DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::Main {
            return Err(DolrusError::new(format!(
                "gamecube machine can only complete an apploader main call from the main phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        let should_continue_loading = self.gekko_boot_state.try_call_return_value()? != 0;
        if !should_continue_loading {
            let close_function_address = self.read_apploader_close_function_address(
                "gamecube machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address",
            )?;
            self.gekko_boot_state
                .begin_apploader_close(close_function_address);
            return Ok(GameCubeMachineApploaderMainLoopDisposition::AdvanceToClose);
        }

        self.capture_apploader_entry_function_table_from_main_ram()?;
        self.satisfy_apploader_transfer_request_from_load_report(load_report)?;
        self.begin_apploader_main_call()?;

        Ok(GameCubeMachineApploaderMainLoopDisposition::Continue)
    }

    pub(crate) fn complete_apploader_close_call(&mut self) -> Result<u32, DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::Close {
            return Err(DolrusError::new(format!(
                "gamecube machine can only complete an apploader close call from the close phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        let main_dol_entry_point_address = self.gekko_boot_state.try_call_return_value()?;
        self.gekko_boot_state
            .begin_main_dol(main_dol_entry_point_address);

        Ok(main_dol_entry_point_address)
    }

    pub(crate) fn satisfy_apploader_transfer_request_from_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        let transfer_request = self.read_apploader_transfer_request()?;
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

    fn capture_apploader_entry_function_table_from_main_ram(&mut self) -> Result<(), DolrusError> {
        self.apploader_entry_function_table = Some(self.read_apploader_entry_function_table_from_main_ram()?);
        Ok(())
    }

    fn read_apploader_entry_function_table_from_main_ram(&self) -> Result<GameCubeMachineApploaderEntryFunctionTable, DolrusError> {
        Ok(GameCubeMachineApploaderEntryFunctionTable::new(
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
}

fn validate_gamecube_apploader_transfer_target_range(
    machine: &GameCubeMachine,
    transfer_request: GameCubeMachineApploaderTransferRequest,
) -> Result<(), DolrusError> {
    let mut reserved_regions = vec![GcWiiReservedMem1Region::new(
        "retained apploader report surface",
        machine.apploader_bootstrap_surface.report_stub_address(),
        0x10,
    )];
    if let Some(ipl_apploader_handoff_state) = machine.retained_ipl_apploader_handoff_state.as_ref() {
        let boot_header_byte_count = u32::try_from(ipl_apploader_handoff_state.boot_header_block().bytes().len()).map_err(|_| {
            DolrusError::new(format!(
                "gamecube machine could not represent retained IPL boot header size {} as u32",
                ipl_apploader_handoff_state.boot_header_block().bytes().len()
            ))
        })?;
        let bi2_byte_count = u32::try_from(ipl_apploader_handoff_state.bi2_block().bytes().len()).map_err(|_| {
            DolrusError::new(format!(
                "gamecube machine could not represent retained IPL BI2 size {} as u32",
                ipl_apploader_handoff_state.bi2_block().bytes().len()
            ))
        })?;
        reserved_regions.push(GcWiiReservedMem1Region::new(
            "retained IPL boot header",
            ipl_apploader_handoff_state
                .boot_header_block()
                .main_ram_address(),
            boot_header_byte_count,
        ));
        reserved_regions.push(GcWiiReservedMem1Region::new(
            "retained IPL BI2",
            ipl_apploader_handoff_state.bi2_block().main_ram_address(),
            bi2_byte_count,
        ));
        for retained_low_memory_word in ipl_apploader_handoff_state.low_memory_words().iter().copied() {
            reserved_regions.push(GcWiiReservedMem1Region::new(
                format!("retained IPL low-memory word at 0x{:08X}", retained_low_memory_word.main_ram_address()),
                retained_low_memory_word.main_ram_address(),
                4,
            ));
        }
    }

    validate_gc_wii_staged_mem1_reservations(
        "gamecube machine",
        "apploader transfer payload",
        transfer_request.target_address(),
        transfer_request.byte_count(),
        &reserved_regions,
    )
}
