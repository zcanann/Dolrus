mod gamecube_machine;
mod gamecube_machine_apploader_bootstrap_surface;
mod gamecube_machine_gekko_boot_phase;
mod gamecube_machine_gekko_boot_state;
mod gamecube_machine_gekko_main_ram_execution;
mod gamecube_main_ram;

#[cfg(test)]
mod gamecube_machine_tests;

pub use gamecube_machine::GameCubeMachine;
pub(crate) use gamecube_machine_apploader_bootstrap_surface::GameCubeMachineApploaderBootstrapSurface;
pub(crate) use gamecube_machine_gekko_boot_phase::GameCubeMachineGekkoBootPhase;
pub(crate) use gamecube_machine_gekko_boot_state::GameCubeMachineGekkoBootState;
