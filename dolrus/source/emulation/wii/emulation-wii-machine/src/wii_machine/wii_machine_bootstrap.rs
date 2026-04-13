use common_errors::DolrusError;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use super::wii_machine_bootstrap_file_system_table::{WiiMachineBootstrapFileSystemTableLayout, stage_bootstrap_file_system_table_image};
use crate::{
    WiiMachineApploaderBootstrapSurface, WiiMachineBootstrapDiscPartitionHandoff, WiiMachineBootstrapSystemConfiguration, WiiMachineBroadwayBootState,
    wii_main_ram::WiiMainRam,
};

const WII_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION: u32 = 0x4E80_0020;

use super::wii_machine_bootstrap_low_memory::seed_bootstrap_low_memory_state;

impl WiiMachine {
    /// Builds the first Wii machine bootstrap state from a load report with decrypted apploader bytes.
    pub fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Self, DolrusError> {
        let apploader_bootstrap_image = load_report
            .apploader_bootstrap_image()
            .ok_or_else(|| DolrusError::new("wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"))?;
        let fst_layout = WiiMachineBootstrapFileSystemTableLayout::from_program_load_report(load_report)?;
        let retained_bootstrap_disc_partition_handoff = WiiMachineBootstrapDiscPartitionHandoff::from_program_load_report(load_report)?;
        let retained_bootstrap_system_configuration = WiiMachineBootstrapSystemConfiguration::from_program_load_report(load_report);

        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();
        let mut main_ram = WiiMainRam::new();
        seed_bootstrap_low_memory_state(&mut main_ram, load_report, fst_layout)?;
        seed_apploader_bootstrap_surface(&mut main_ram, apploader_bootstrap_surface)?;
        stage_bootstrap_file_system_table_image(&mut main_ram, load_report, fst_layout)?;
        main_ram.write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;

        let mut broadway_boot_state = WiiMachineBroadwayBootState::new(load_report.cpu_model());
        broadway_boot_state.begin_apploader_entry(apploader_bootstrap_surface, apploader_bootstrap_image.entry_point_address());

        Ok(Self {
            apploader_bootstrap_surface,
            broadway_boot_state,
            main_dol_image: load_report.main_dol_image().cloned(),
            main_ram,
            retained_bootstrap_disc_partition_handoff,
            retained_bootstrap_system_configuration,
        })
    }

    #[cfg(test)]
    pub(crate) const fn apploader_bootstrap_surface(&self) -> WiiMachineApploaderBootstrapSurface {
        self.apploader_bootstrap_surface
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
