mod gamecube_machine_apploader;
#[cfg(test)]
mod gamecube_machine_apploader_callback_completion_state;
#[cfg(test)]
mod gamecube_machine_apploader_callback_state;
mod gamecube_machine_apploader_state_views;
mod gamecube_machine_boot_flow;
mod gamecube_machine_bootstrap;
mod gamecube_machine_gekko_boot_execution_state_views;
mod gamecube_machine_ipl_bootstrap_validation;
mod gamecube_machine_main_dol;
mod gamecube_machine_main_dol_handoff_state;
mod gamecube_machine_main_dol_state_views;
mod gamecube_machine_main_ram_access;

use emulation_common_loader::GcWiiExecutableDolImage;
use emulation_gamecube_loader::GameCubeIplApploaderHandoffState;
use emulation_powerpc_core::MachineStateRegister;

#[cfg(test)]
pub(crate) use self::gamecube_machine_apploader_callback_completion_state::GameCubeMachineApploaderCallbackCompletionState;
#[cfg(test)]
pub(crate) use self::gamecube_machine_apploader_callback_state::GameCubeMachineApploaderCallbackState;
pub(crate) use self::gamecube_machine_main_dol_handoff_state::GameCubeMachineMainDolHandoffState;

use crate::{
    GameCubeMachineApploaderBootstrapState, GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootState, gamecube_main_ram::GameCubeMainRam,
};

#[derive(Debug)]
pub struct GameCubeMachine {
    apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
    apploader_bootstrap_state: Option<GameCubeMachineApploaderBootstrapState>,
    expected_machine_state_register: MachineStateRegister,
    expected_stack_pointer_register_value: u32,
    expected_small_data_area2_base_register_value: u32,
    expected_small_data_area_base_register_value: u32,
    gekko_boot_state: GameCubeMachineGekkoBootState,
    retained_ipl_apploader_handoff_state: Option<GameCubeIplApploaderHandoffState>,
    main_dol_image: GcWiiExecutableDolImage,
    main_ram: GameCubeMainRam,
}
