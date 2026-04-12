mod wii_machine;
mod wii_machine_apploader_bootstrap_surface;
mod wii_machine_broadway_boot_state;
mod wii_main_ram;

#[cfg(test)]
mod wii_machine_tests;

pub use wii_machine::WiiMachine;
pub use wii_machine_apploader_bootstrap_surface::WiiMachineApploaderBootstrapSurface;
pub use wii_machine_broadway_boot_state::WiiMachineBroadwayBootState;
