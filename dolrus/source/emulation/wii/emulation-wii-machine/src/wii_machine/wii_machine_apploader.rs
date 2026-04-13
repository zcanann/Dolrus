use common_errors::DolrusError;
use emulation_common_loader::{GcWiiReservedMem1Region, validate_gc_wii_staged_mem1_reservations};
use emulation_powerpc_interpreter::InterpreterStepBudget;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use super::wii_machine_bootstrap_file_system_table::WiiMachineBootstrapFileSystemTableLayout;
use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS, WII_MACHINE_DISC_ID_ADDRESS, WII_MACHINE_EXI_WORD_0_ADDRESS,
    WII_MACHINE_OS_INIT_BYTE_ADDRESS, WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS, WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS,
    WII_MACHINE_THREAD_INIT_WORD_ADDRESS, WII_MACHINE_TV_MODE_WORD_ADDRESS, WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS,
};
use crate::{WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest};

const WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

impl WiiMachine {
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
        validate_wii_apploader_transfer_target_range(load_report, transfer_request)?;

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

fn validate_wii_apploader_transfer_target_range(
    load_report: &WiiProgramLoadReport,
    transfer_request: WiiMachineApploaderTransferRequest,
) -> Result<(), DolrusError> {
    let mut reserved_regions = vec![
        GcWiiReservedMem1Region::new("wii low-memory disc id", WII_MACHINE_DISC_ID_ADDRESS, 6),
        GcWiiReservedMem1Region::new("wii low-memory bootstrap words", WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, 0x20),
        GcWiiReservedMem1Region::new("wii low-memory TV mode word", WII_MACHINE_TV_MODE_WORD_ADDRESS, 4),
        GcWiiReservedMem1Region::new("wii low-memory thread init word", WII_MACHINE_THREAD_INIT_WORD_ADDRESS, 4),
        GcWiiReservedMem1Region::new("wii low-memory MEM1 shadow words", WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS, 0x10),
        GcWiiReservedMem1Region::new("wii low-memory EXI words", WII_MACHINE_EXI_WORD_0_ADDRESS, 8),
        GcWiiReservedMem1Region::new("wii low-memory boot scratch words", WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS, 0x0A),
        GcWiiReservedMem1Region::new("wii low-memory console type halfword", WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS, 2),
        GcWiiReservedMem1Region::new("wii low-memory apploader state word", 0x8000_30F0, 4),
        GcWiiReservedMem1Region::new("wii low-memory OS init block", WII_MACHINE_OS_INIT_BYTE_ADDRESS, 4),
        GcWiiReservedMem1Region::new("wii low-memory running game id block", 0x8000_3180, 8),
        GcWiiReservedMem1Region::new("wii low-memory partition handoff words", WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS, 8),
        GcWiiReservedMem1Region::new("wii apploader callback table", 0x8000_4000, 0x0C),
        GcWiiReservedMem1Region::new("wii apploader report surface", 0x8130_0000, 0x10),
    ];
    if let Some(fst_layout) = WiiMachineBootstrapFileSystemTableLayout::from_program_load_report(load_report)? {
        reserved_regions.push(GcWiiReservedMem1Region::new(
            "wii bootstrap FST reservation",
            fst_layout.destination_address(),
            fst_layout.maximum_size_bytes(),
        ));
    }

    validate_gc_wii_staged_mem1_reservations(
        "wii machine",
        "apploader transfer payload",
        transfer_request.target_address(),
        transfer_request.byte_count(),
        &reserved_regions,
    )
}
