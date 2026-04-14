mod wii_machine;
mod wii_machine_apploader_main_loop_disposition;
mod wii_machine_apploader_phase;
mod wii_machine_broadway_boot_state;
mod wii_machine_broadway_main_ram_execution;
mod wii_main_ram;

#[cfg(test)]
mod wii_machine_tests;

#[cfg(test)]
pub(crate) use emulation_wii_loader::WiiApploaderEntryFunctionTable as WiiMachineApploaderEntryFunctionTable;
pub(crate) use emulation_wii_loader::{
    WiiApploaderBootstrapState as WiiMachineApploaderBootstrapState, WiiApploaderTransferRequest as WiiMachineApploaderTransferRequest,
    WiiBootstrapApploaderSurface as WiiMachineApploaderBootstrapSurface, WiiBootstrapFileSystemTableLayout,
};
pub use wii_machine::WiiMachine;
pub(crate) use wii_machine::WiiMachineMainDolHandoffState;
pub(crate) use wii_machine_apploader_main_loop_disposition::WiiMachineApploaderMainLoopDisposition;
pub(crate) use wii_machine_apploader_phase::WiiMachineApploaderPhase;
pub(crate) use wii_machine_broadway_boot_state::WiiMachineBroadwayBootState;
#[cfg(test)]
pub(crate) use wii_machine_tests::WiiMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use wii_machine_tests::WiiMachineApploaderCallbackState;
