use common_errors::DolrusError;
use emulation_powerpc_broadway::BroadwayExecutionState;
#[cfg(test)]
use emulation_powerpc_broadway::BroadwayLaunchState;
use emulation_wii_loader::WiiProgramLoadReport;

use crate::{
    WiiMachineApploaderBootstrapSurface, WiiMachineApploaderCloseCallResult, WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderMainCallResult,
    WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest, WiiMachineBroadwayBootState,
    wii_main_ram::WiiMainRam,
};

const WII_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION: u32 = 0x4E80_0020;
const WII_MACHINE_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

#[derive(Debug)]
pub struct WiiMachine {
    apploader_bootstrap_surface: WiiMachineApploaderBootstrapSurface,
    broadway_boot_state: WiiMachineBroadwayBootState,
    main_ram: WiiMainRam,
}

impl WiiMachine {
    /// Builds the first Wii machine bootstrap state from a load report with decrypted apploader bytes.
    pub fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Self, DolrusError> {
        let apploader_bootstrap_image = load_report
            .apploader_bootstrap_image()
            .ok_or_else(|| DolrusError::new("wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"))?;

        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();
        let mut main_ram = WiiMainRam::new();
        seed_apploader_bootstrap_surface(&mut main_ram, apploader_bootstrap_surface)?;
        main_ram.write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;

        let mut broadway_boot_state = WiiMachineBroadwayBootState::new(load_report.cpu_model());
        broadway_boot_state.begin_apploader_entry(apploader_bootstrap_surface, apploader_bootstrap_image.entry_point_address());

        Ok(Self {
            apploader_bootstrap_surface,
            broadway_boot_state,
            main_ram,
        })
    }

    #[cfg(test)]
    pub(crate) const fn apploader_bootstrap_surface(&self) -> WiiMachineApploaderBootstrapSurface {
        self.apploader_bootstrap_surface
    }

    #[cfg(test)]
    pub(crate) fn broadway_boot_state(&self) -> &WiiMachineBroadwayBootState {
        &self.broadway_boot_state
    }

    #[cfg(test)]
    pub(crate) fn read_main_dol_launch_state(&self) -> Result<BroadwayLaunchState, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::MainDolReady {
            return Err(DolrusError::new(format!(
                "wii machine broadway launch state requires the main-dol-ready phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self
                .broadway_boot_state
                .general_purpose_register(register_index)?;
        }

        Ok(BroadwayLaunchState::new(
            self.broadway_boot_state.machine_state_register(),
            general_purpose_registers,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }

    #[cfg(test)]
    pub(crate) fn read_main_dol_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        self.read_main_dol_launch_state()
            .map(BroadwayExecutionState::from)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn read_broadway_boot_execution_state(&self) -> Result<BroadwayExecutionState, DolrusError> {
        let mut general_purpose_registers = [0; 32];
        for register_index in 0..general_purpose_registers.len() {
            general_purpose_registers[register_index] = self
                .broadway_boot_state
                .general_purpose_register(register_index)?;
        }

        Ok(BroadwayExecutionState::new(
            self.broadway_boot_state.machine_state_register(),
            general_purpose_registers,
            self.broadway_boot_state.link_register(),
            self.broadway_boot_state.program_counter(),
        ))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn capture_apploader_call_return_value_from_execution_state(
        &mut self,
        execution_state: &BroadwayExecutionState,
    ) -> Result<(), DolrusError> {
        let current_phase = self.broadway_boot_state.apploader_phase();
        if current_phase != WiiMachineApploaderPhase::Main && current_phase != WiiMachineApploaderPhase::Close {
            return Err(DolrusError::new(format!(
                "wii machine can only capture an executed apploader return value during the main or close phase but the current phase is {}",
                current_phase.as_str()
            )));
        }

        self.broadway_boot_state
            .set_call_return_value(execution_state.general_purpose_register(3)?);
        Ok(())
    }

    pub fn begin_apploader_init_call(&mut self) -> Result<(), DolrusError> {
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

    pub fn begin_apploader_main_call(&mut self) -> Result<(), DolrusError> {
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

    pub fn read_apploader_entry_function_table(&self) -> Result<WiiMachineApploaderEntryFunctionTable, DolrusError> {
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

    pub fn write_apploader_entry_function_table(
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

    pub fn read_apploader_transfer_request(&self) -> Result<WiiMachineApploaderTransferRequest, DolrusError> {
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

    pub fn write_apploader_transfer_request(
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

    pub fn read_apploader_main_call_result(&self) -> Result<WiiMachineApploaderMainCallResult, DolrusError> {
        Ok(WiiMachineApploaderMainCallResult::new(
            self.broadway_boot_state.try_call_return_value()? != 0,
            self.read_apploader_transfer_request()?,
        ))
    }

    pub fn write_apploader_main_call_result(
        &mut self,
        main_call_result: WiiMachineApploaderMainCallResult,
    ) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Main {
            return Err(DolrusError::new(format!(
                "wii machine can only write an apploader main call result during the main phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        self.write_apploader_transfer_request(main_call_result.transfer_request())?;
        self.broadway_boot_state
            .set_call_return_value(u32::from(main_call_result.should_continue_loading()));
        Ok(())
    }

    pub fn read_apploader_close_call_result(&self) -> Result<WiiMachineApploaderCloseCallResult, DolrusError> {
        Ok(WiiMachineApploaderCloseCallResult::new(self.broadway_boot_state.try_call_return_value()?))
    }

    pub fn write_apploader_close_call_result(
        &mut self,
        close_call_result: WiiMachineApploaderCloseCallResult,
    ) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Close {
            return Err(DolrusError::new(format!(
                "wii machine can only write an apploader close call result during the close phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        self.broadway_boot_state
            .set_call_return_value(close_call_result.main_dol_entry_point_address());
        Ok(())
    }

    pub fn complete_apploader_main_call_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
    ) -> Result<WiiMachineApploaderMainLoopDisposition, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Main {
            return Err(DolrusError::new(format!(
                "wii machine can only complete an apploader main call from the main phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let main_call_result = self.read_apploader_main_call_result()?;
        if !main_call_result.should_continue_loading() {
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

    pub fn complete_apploader_close_call(&mut self) -> Result<WiiMachineApploaderCloseCallResult, DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::Close {
            return Err(DolrusError::new(format!(
                "wii machine can only complete an apploader close call from the close phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let close_call_result = self.read_apploader_close_call_result()?;
        self.broadway_boot_state
            .begin_main_dol(close_call_result.main_dol_entry_point_address());

        Ok(close_call_result)
    }

    pub fn stage_main_dol_from_load_report(
        &mut self,
        load_report: &WiiProgramLoadReport,
    ) -> Result<(), DolrusError> {
        if self.broadway_boot_state.apploader_phase() != WiiMachineApploaderPhase::BootDol {
            return Err(DolrusError::new(format!(
                "wii machine can only stage the main DOL during the boot-dol phase but the current phase is {}",
                self.broadway_boot_state.apploader_phase().as_str()
            )));
        }

        let main_dol_image = load_report
            .main_dol_image()
            .ok_or_else(|| DolrusError::new("wii machine requires a typed main DOL image in the load report before the boot-dol payload can be staged"))?;
        let staged_entry_point_address = self.broadway_boot_state.program_counter();
        if staged_entry_point_address != main_dol_image.entry_point_address() {
            return Err(DolrusError::new(format!(
                "wii machine boot-dol entry point 0x{staged_entry_point_address:08X} does not match the typed main DOL entry point 0x{:08X}",
                main_dol_image.entry_point_address()
            )));
        }

        for section in main_dol_image.sections() {
            self.main_ram
                .write_bytes(section.load_address(), section.bytes())?;
        }
        if main_dol_image.bss_byte_count() != 0 {
            let bss_byte_count = usize::try_from(main_dol_image.bss_byte_count()).map_err(|_| {
                DolrusError::new(format!(
                    "wii machine could not represent main DOL bss byte count {} as host usize",
                    main_dol_image.bss_byte_count()
                ))
            })?;
            self.main_ram
                .write_bytes(main_dol_image.bss_start_address(), &vec![0; bss_byte_count])?;
        }

        self.broadway_boot_state.complete_main_dol_staging()?;
        Ok(())
    }

    pub fn satisfy_apploader_transfer_request_from_load_report(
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

    #[cfg(test)]
    pub(crate) fn read_main_ram_bytes(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        self.main_ram.read_bytes(start_address, byte_count)
    }

    pub(crate) fn read_main_ram_u32(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.main_ram.read_u32(address)
    }

    pub(crate) fn read_main_ram_u16(
        &self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.main_ram.read_u16(address)
    }

    pub(crate) fn read_main_ram_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.main_ram.read_u8(address)
    }

    pub(crate) fn write_main_ram_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u32(address, value)
    }

    pub(crate) fn write_main_ram_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u16(address, value)
    }

    pub(crate) fn write_main_ram_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.main_ram.write_u8(address, value)
    }
}

impl WiiMachine {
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

fn seed_apploader_bootstrap_surface(
    main_ram: &mut WiiMainRam,
    apploader_bootstrap_surface: WiiMachineApploaderBootstrapSurface,
) -> Result<(), DolrusError> {
    // Seed the fixed callback surfaces that the first apploader entry call will populate later.
    for callback_table_address in [
        apploader_bootstrap_surface.init_function_pointer_address(),
        apploader_bootstrap_surface.main_function_pointer_address(),
        apploader_bootstrap_surface.close_function_pointer_address(),
        apploader_bootstrap_surface.transfer_target_pointer_address(),
        apploader_bootstrap_surface.transfer_length_pointer_address(),
        apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
    ] {
        main_ram.write_u32(callback_table_address, 0)?;
    }
    main_ram.write_u32(
        apploader_bootstrap_surface.report_stub_address(),
        WII_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION,
    )?;

    Ok(())
}
