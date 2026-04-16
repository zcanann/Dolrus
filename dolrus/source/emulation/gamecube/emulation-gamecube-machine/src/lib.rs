mod gamecube_machine;
#[cfg(test)]
mod gamecube_machine_apploader_callback_kind;
mod gamecube_machine_apploader_main_loop_disposition;
mod gamecube_machine_gekko_boot_phase;
mod gamecube_machine_gekko_boot_state;
mod gamecube_machine_gekko_main_ram_execution;
mod gamecube_main_ram;

#[cfg(test)]
mod gamecube_machine_tests;

#[cfg(test)]
pub(crate) use emulation_common_loader::GcWiiApploaderEntryFunctionTable as GameCubeMachineApploaderEntryFunctionTable;
#[cfg(test)]
pub(crate) use emulation_common_loader::GcWiiApploaderTransferRequest as GameCubeMachineApploaderTransferRequest;
pub(crate) use emulation_gamecube_loader::GameCubeApploaderBootstrapState as GameCubeMachineApploaderBootstrapState;
pub(crate) use emulation_gamecube_loader::GameCubeBootstrapApploaderSurface as GameCubeMachineApploaderBootstrapSurface;
pub use gamecube_machine::GameCubeMachine;
#[cfg(test)]
pub(crate) use gamecube_machine::GameCubeMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use gamecube_machine::GameCubeMachineApploaderCallbackState;
pub(crate) use gamecube_machine::GameCubeMachineMainDolHandoffState;
#[cfg(test)]
pub(crate) use gamecube_machine_apploader_callback_kind::GameCubeMachineApploaderCallbackKind;
pub(crate) use gamecube_machine_apploader_main_loop_disposition::GameCubeMachineApploaderMainLoopDisposition;
pub(crate) use gamecube_machine_gekko_boot_phase::GameCubeMachineGekkoBootPhase;
pub(crate) use gamecube_machine_gekko_boot_state::GameCubeMachineGekkoBootState;
