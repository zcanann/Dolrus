use common_errors::DolrusError;
use emulation_gamecube_loader::{GameCubeBootPath, GameCubeProgramLoadReport};

use super::GameCubeMachine;
use crate::{GameCubeMachineGekkoBootState, gamecube_main_ram::GameCubeMainRam};

impl GameCubeMachine {
    /// Builds the first direct-disc GameCube machine bootstrap state from a typed load report.
    pub fn from_program_load_report(load_report: &GameCubeProgramLoadReport) -> Result<Self, DolrusError> {
        if load_report.boot_path() != GameCubeBootPath::OpticalDisc {
            return Err(DolrusError::new(
                "gamecube machine bootstrap currently supports only optical-disc direct boot and not IPL-then-optical-disc reports",
            ));
        }

        let mut gekko_boot_state = GameCubeMachineGekkoBootState::new(load_report.cpu_model());
        gekko_boot_state.begin_direct_main_dol(load_report.main_dol_image().entry_point_address());

        Ok(Self {
            gekko_boot_state,
            main_ram: GameCubeMainRam::new(),
        })
    }

    #[cfg(test)]
    pub(crate) const fn gekko_boot_state(&self) -> &GameCubeMachineGekkoBootState {
        &self.gekko_boot_state
    }
}
