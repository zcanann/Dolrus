use emulation_common_loader::{GcWiiExecutableDolImage, GcWiiOpticalDiscLoadReport};
use emulation_powerpc_gekko::GekkoModel;

use crate::{
    GameCubeApploaderBootstrapImage, GameCubeApploaderImage, GameCubeBootPath, GameCubeDiscBootMetadata, GameCubeDiscIdentity,
    GameCubeIplApploaderHandoffState, GameCubeIplBootstrapImage, GameCubeIplImage, GameCubeOpticalDiscImage,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GameCubeProgramLoadReport {
    boot_path: GameCubeBootPath,
    disc_load_report: GcWiiOpticalDiscLoadReport,
    optical_disc_image: GameCubeOpticalDiscImage,
    disc_identity: GameCubeDiscIdentity,
    disc_boot_metadata: GameCubeDiscBootMetadata,
    apploader_image: GameCubeApploaderImage,
    apploader_bootstrap_image: GameCubeApploaderBootstrapImage,
    main_dol_image: GcWiiExecutableDolImage,
    ipl_image: Option<GameCubeIplImage>,
    ipl_bootstrap_image: Option<GameCubeIplBootstrapImage>,
    ipl_apploader_handoff_state: Option<GameCubeIplApploaderHandoffState>,
    cpu_model: GekkoModel,
}

impl GameCubeProgramLoadReport {
    pub fn new(
        boot_path: GameCubeBootPath,
        disc_load_report: GcWiiOpticalDiscLoadReport,
        optical_disc_image: GameCubeOpticalDiscImage,
        disc_identity: GameCubeDiscIdentity,
        disc_boot_metadata: GameCubeDiscBootMetadata,
        apploader_image: GameCubeApploaderImage,
        apploader_bootstrap_image: GameCubeApploaderBootstrapImage,
        main_dol_image: GcWiiExecutableDolImage,
        ipl_image: Option<GameCubeIplImage>,
        ipl_bootstrap_image: Option<GameCubeIplBootstrapImage>,
        ipl_apploader_handoff_state: Option<GameCubeIplApploaderHandoffState>,
        cpu_model: GekkoModel,
    ) -> Self {
        Self {
            boot_path,
            disc_load_report,
            optical_disc_image,
            disc_identity,
            disc_boot_metadata,
            apploader_image,
            apploader_bootstrap_image,
            main_dol_image,
            ipl_image,
            ipl_bootstrap_image,
            ipl_apploader_handoff_state,
            cpu_model,
        }
    }

    pub const fn boot_path(&self) -> GameCubeBootPath {
        self.boot_path
    }

    pub const fn disc_load_report(&self) -> &GcWiiOpticalDiscLoadReport {
        &self.disc_load_report
    }

    pub const fn optical_disc_image(&self) -> &GameCubeOpticalDiscImage {
        &self.optical_disc_image
    }

    pub const fn disc_identity(&self) -> &GameCubeDiscIdentity {
        &self.disc_identity
    }

    pub const fn disc_boot_metadata(&self) -> GameCubeDiscBootMetadata {
        self.disc_boot_metadata
    }

    pub const fn apploader_image(&self) -> &GameCubeApploaderImage {
        &self.apploader_image
    }

    pub const fn apploader_bootstrap_image(&self) -> &GameCubeApploaderBootstrapImage {
        &self.apploader_bootstrap_image
    }

    pub fn main_dol_image(&self) -> &GcWiiExecutableDolImage {
        &self.main_dol_image
    }

    pub fn ipl_image(&self) -> Option<&GameCubeIplImage> {
        self.ipl_image.as_ref()
    }

    pub fn ipl_bootstrap_image(&self) -> Option<&GameCubeIplBootstrapImage> {
        self.ipl_bootstrap_image.as_ref()
    }

    pub fn ipl_apploader_handoff_state(&self) -> Option<&GameCubeIplApploaderHandoffState> {
        self.ipl_apploader_handoff_state.as_ref()
    }

    pub fn ipl_metadata(&self) -> Option<&crate::GameCubeIplLoadMetadata> {
        match self.ipl_image.as_ref() {
            Some(ipl_image) => Some(ipl_image.load_metadata()),
            None => None,
        }
    }

    pub const fn cpu_model(&self) -> GekkoModel {
        self.cpu_model
    }
}
