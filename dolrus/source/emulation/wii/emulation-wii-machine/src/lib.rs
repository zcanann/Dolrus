mod wii_machine;
mod wii_machine_apploader_bootstrap_surface;
mod wii_machine_apploader_entry_function_table;
mod wii_machine_apploader_main_loop_disposition;
mod wii_machine_apploader_phase;
mod wii_machine_apploader_transfer_request;
mod wii_machine_broadway_boot_state;
mod wii_machine_broadway_main_ram_execution;
mod wii_main_ram;

#[cfg(test)]
mod wii_machine_tests;

pub use wii_machine::WiiMachine;
pub(crate) use wii_machine::WiiMachineApploaderBootstrapState;
#[cfg(test)]
pub(crate) use wii_machine::WiiMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use wii_machine::WiiMachineApploaderCallbackState;
pub(crate) use wii_machine::WiiMachineBootstrapDiscPartitionHandoff;
pub(crate) use wii_machine::WiiMachineBootstrapFileSystemTableLayout;
pub(crate) use wii_machine::WiiMachineBootstrapSystemConfiguration;
pub(crate) use wii_machine::WiiMachineMainDolHandoffState;
pub(crate) use wii_machine_apploader_bootstrap_surface::WiiMachineApploaderBootstrapSurface;
pub(crate) use wii_machine_apploader_entry_function_table::WiiMachineApploaderEntryFunctionTable;
pub(crate) use wii_machine_apploader_main_loop_disposition::WiiMachineApploaderMainLoopDisposition;
pub(crate) use wii_machine_apploader_phase::WiiMachineApploaderPhase;
pub(crate) use wii_machine_apploader_transfer_request::WiiMachineApploaderTransferRequest;
pub(crate) use wii_machine_broadway_boot_state::WiiMachineBroadwayBootState;
