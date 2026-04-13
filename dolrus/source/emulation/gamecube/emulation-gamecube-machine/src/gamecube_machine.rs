mod gamecube_machine_apploader;
mod gamecube_machine_boot_flow;
mod gamecube_machine_bootstrap;
mod gamecube_machine_main_dol;
mod gamecube_machine_main_ram_access;
mod gamecube_machine_state_views;

use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootState, gamecube_main_ram::GameCubeMainRam};

#[derive(Debug)]
pub struct GameCubeMachine {
    #[cfg_attr(not(test), allow(dead_code))]
    apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
    gekko_boot_state: GameCubeMachineGekkoBootState,
    main_ram: GameCubeMainRam,
}
