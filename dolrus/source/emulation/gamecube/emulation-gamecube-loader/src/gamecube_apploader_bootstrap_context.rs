use emulation_common_loader::{GcWiiApploaderBootstrapContext, GcWiiApploaderBootstrapState};

use crate::GameCubeBootstrapApploaderSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeApploaderBootstrapContext;

impl GcWiiApploaderBootstrapContext for GameCubeApploaderBootstrapContext {
    type Surface = GameCubeBootstrapApploaderSurface;

    fn machine_label() -> &'static str {
        "gamecube machine"
    }
}

pub type GameCubeApploaderBootstrapState = GcWiiApploaderBootstrapState<GameCubeApploaderBootstrapContext>;
