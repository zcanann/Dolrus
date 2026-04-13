mod wii_machine_apploader;
mod wii_machine_apploader_bootstrap_state;
#[cfg(test)]
mod wii_machine_apploader_callback_completion_state;
#[cfg(test)]
mod wii_machine_apploader_callback_state;
mod wii_machine_apploader_state_views;
mod wii_machine_boot_flow;
mod wii_machine_bootstrap;
mod wii_machine_bootstrap_disc_partition_handoff;
mod wii_machine_bootstrap_file_system_table;
mod wii_machine_bootstrap_low_memory;
mod wii_machine_bootstrap_low_memory_state_views;
mod wii_machine_bootstrap_system_configuration;
mod wii_machine_broadway_state_views;
mod wii_machine_main_dol;
mod wii_machine_main_dol_handoff_state;
mod wii_machine_main_ram_access;

use emulation_common_loader::GcWiiExecutableDolImage;

pub(crate) use self::wii_machine_apploader_bootstrap_state::WiiMachineApploaderBootstrapState;
#[cfg(test)]
pub(crate) use self::wii_machine_apploader_callback_completion_state::WiiMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use self::wii_machine_apploader_callback_state::WiiMachineApploaderCallbackState;
pub(crate) use self::wii_machine_bootstrap_disc_partition_handoff::WiiMachineBootstrapDiscPartitionHandoff;
pub(crate) use self::wii_machine_bootstrap_file_system_table::WiiMachineBootstrapFileSystemTableLayout;
pub(crate) use self::wii_machine_bootstrap_system_configuration::WiiMachineBootstrapSystemConfiguration;
pub(crate) use self::wii_machine_main_dol_handoff_state::WiiMachineMainDolHandoffState;

use crate::{WiiMachineApploaderBootstrapSurface, WiiMachineBroadwayBootState, wii_main_ram::WiiMainRam};

#[derive(Debug)]
pub struct WiiMachine {
    apploader_bootstrap_surface: WiiMachineApploaderBootstrapSurface,
    broadway_boot_state: WiiMachineBroadwayBootState,
    main_dol_image: Option<GcWiiExecutableDolImage>,
    main_ram: WiiMainRam,
    retained_bootstrap_disc_partition_handoff: WiiMachineBootstrapDiscPartitionHandoff,
    retained_bootstrap_system_configuration: WiiMachineBootstrapSystemConfiguration,
}
