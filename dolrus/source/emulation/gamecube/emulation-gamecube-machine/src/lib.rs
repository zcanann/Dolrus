mod gamecube_machine;
mod gamecube_machine_apploader_bootstrap_surface;
#[cfg(test)]
mod gamecube_machine_apploader_callback_kind;
mod gamecube_machine_apploader_entry_function_table;
mod gamecube_machine_apploader_main_loop_disposition;
mod gamecube_machine_apploader_transfer_request;
mod gamecube_machine_gekko_boot_phase;
mod gamecube_machine_gekko_boot_state;
mod gamecube_machine_gekko_main_ram_execution;
mod gamecube_main_ram;

#[cfg(test)]
mod gamecube_machine_tests;

pub use gamecube_machine::GameCubeMachine;
pub(crate) use gamecube_machine::GameCubeMachineApploaderBootstrapState;
#[cfg(test)]
pub(crate) use gamecube_machine::GameCubeMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use gamecube_machine::GameCubeMachineApploaderCallbackState;
pub(crate) use gamecube_machine::GameCubeMachineMainDolHandoffState;
pub(crate) use gamecube_machine_apploader_bootstrap_surface::GameCubeMachineApploaderBootstrapSurface;
#[cfg(test)]
pub(crate) use gamecube_machine_apploader_callback_kind::GameCubeMachineApploaderCallbackKind;
pub(crate) use gamecube_machine_apploader_entry_function_table::GameCubeMachineApploaderEntryFunctionTable;
pub(crate) use gamecube_machine_apploader_main_loop_disposition::GameCubeMachineApploaderMainLoopDisposition;
pub(crate) use gamecube_machine_apploader_transfer_request::GameCubeMachineApploaderTransferRequest;
pub(crate) use gamecube_machine_gekko_boot_phase::GameCubeMachineGekkoBootPhase;
pub(crate) use gamecube_machine_gekko_boot_state::GameCubeMachineGekkoBootState;
