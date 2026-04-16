use emulation_common_loader::{GcWiiApploaderBootstrapContext, GcWiiApploaderBootstrapState};

use crate::WiiBootstrapApploaderSurface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiApploaderBootstrapContext;

impl GcWiiApploaderBootstrapContext for WiiApploaderBootstrapContext {
    type Surface = WiiBootstrapApploaderSurface;

    fn machine_label() -> &'static str {
        "wii machine"
    }
}

pub type WiiApploaderBootstrapState = GcWiiApploaderBootstrapState<WiiApploaderBootstrapContext>;
