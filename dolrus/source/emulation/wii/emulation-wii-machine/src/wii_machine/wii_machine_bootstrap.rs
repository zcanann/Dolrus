use common_errors::DolrusError;
use emulation_common_loader::seed_gc_wii_apploader_bootstrap_surface_words;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use super::wii_machine_bootstrap_file_system_table::stage_bootstrap_file_system_table_image;
use crate::{WiiMachineApploaderBootstrapSurface, WiiMachineBroadwayBootState, wii_main_ram::WiiMainRam};

use super::wii_machine_bootstrap_low_memory::seed_bootstrap_low_memory_state;

impl WiiMachine {
    /// Builds the first Wii machine bootstrap state from a load report with decrypted apploader bytes.
    pub fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Self, DolrusError> {
        let apploader_bootstrap_image = load_report
            .apploader_bootstrap_image()
            .ok_or_else(|| DolrusError::new("wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"))?;
        let retained_bootstrap_file_system_table_layout = load_report.bootstrap_file_system_table_layout()?;
        let retained_bootstrap_disc_partition_handoff = load_report.bootstrap_disc_partition_handoff()?;
        let retained_bootstrap_system_configuration = load_report.bootstrap_system_configuration();

        let apploader_bootstrap_surface = load_report.bootstrap_apploader_surface();
        let mut main_ram = WiiMainRam::new();
        seed_bootstrap_low_memory_state(&mut main_ram, load_report, retained_bootstrap_file_system_table_layout)?;
        seed_apploader_bootstrap_surface(&mut main_ram, apploader_bootstrap_surface)?;
        stage_bootstrap_file_system_table_image(&mut main_ram, load_report, retained_bootstrap_file_system_table_layout)?;
        main_ram.write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;

        let mut broadway_boot_state = WiiMachineBroadwayBootState::new(load_report.cpu_model());
        broadway_boot_state.begin_apploader_entry(apploader_bootstrap_surface, apploader_bootstrap_image.entry_point_address());

        Ok(Self {
            apploader_bootstrap_state: None,
            apploader_bootstrap_surface,
            broadway_boot_state,
            main_dol_image: load_report.main_dol_image().cloned(),
            main_ram,
            retained_bootstrap_file_system_table_layout,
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
    seed_gc_wii_apploader_bootstrap_surface_words(&apploader_bootstrap_surface, |address, word_value| main_ram.write_u32(address, word_value))
}
