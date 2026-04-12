use emulation_common_loader::GcWiiOpticalDiscLoadReport;
use emulation_powerpc_broadway::BroadwayModel;

use crate::{WiiBootPath, WiiDiscIdentity};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiProgramLoadReport {
    boot_path: WiiBootPath,
    disc_load_report: GcWiiOpticalDiscLoadReport,
    disc_identity: WiiDiscIdentity,
    cpu_model: BroadwayModel,
}

impl WiiProgramLoadReport {
    pub fn new(
        boot_path: WiiBootPath,
        disc_load_report: GcWiiOpticalDiscLoadReport,
        disc_identity: WiiDiscIdentity,
        cpu_model: BroadwayModel,
    ) -> Self {
        Self {
            boot_path,
            disc_load_report,
            disc_identity,
            cpu_model,
        }
    }

    pub const fn boot_path(&self) -> WiiBootPath {
        self.boot_path
    }

    pub const fn disc_load_report(&self) -> &GcWiiOpticalDiscLoadReport {
        &self.disc_load_report
    }

    pub const fn disc_identity(&self) -> &WiiDiscIdentity {
        &self.disc_identity
    }

    pub const fn cpu_model(&self) -> BroadwayModel {
        self.cpu_model
    }
}
