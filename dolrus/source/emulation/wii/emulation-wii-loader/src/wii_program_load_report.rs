use common_errors::DolrusError;
use emulation_common_loader::{GcWiiExecutableDolImage, GcWiiFileSystemTableImage, GcWiiOpticalDiscLoadReport};
use emulation_powerpc_broadway::BroadwayModel;

use crate::{
    WiiApploaderBootstrapImage, WiiApploaderImage, WiiBootPath, WiiBootstrapApploaderSurface, WiiBootstrapDiscPartitionHandoff,
    WiiBootstrapSystemConfiguration, WiiDataPartitionLoadMetadata, WiiDecryptedPartitionBootMetadata, WiiDiscIdentity, WiiPartitionDataImage,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiProgramLoadReport {
    boot_path: WiiBootPath,
    disc_load_report: GcWiiOpticalDiscLoadReport,
    disc_identity: WiiDiscIdentity,
    data_partition_metadata: WiiDataPartitionLoadMetadata,
    data_partition_image: Option<WiiPartitionDataImage>,
    decrypted_partition_boot_metadata: Option<WiiDecryptedPartitionBootMetadata>,
    fst_image: Option<GcWiiFileSystemTableImage>,
    apploader_image: Option<WiiApploaderImage>,
    apploader_bootstrap_image: Option<WiiApploaderBootstrapImage>,
    main_dol_image: Option<GcWiiExecutableDolImage>,
    cpu_model: BroadwayModel,
}

impl WiiProgramLoadReport {
    pub(crate) fn new(
        boot_path: WiiBootPath,
        disc_load_report: GcWiiOpticalDiscLoadReport,
        disc_identity: WiiDiscIdentity,
        data_partition_metadata: WiiDataPartitionLoadMetadata,
        data_partition_image: Option<WiiPartitionDataImage>,
        decrypted_partition_boot_metadata: Option<WiiDecryptedPartitionBootMetadata>,
        fst_image: Option<GcWiiFileSystemTableImage>,
        apploader_image: Option<WiiApploaderImage>,
        apploader_bootstrap_image: Option<WiiApploaderBootstrapImage>,
        main_dol_image: Option<GcWiiExecutableDolImage>,
        cpu_model: BroadwayModel,
    ) -> Self {
        Self {
            boot_path,
            disc_load_report,
            disc_identity,
            data_partition_metadata,
            data_partition_image,
            decrypted_partition_boot_metadata,
            fst_image,
            apploader_image,
            apploader_bootstrap_image,
            main_dol_image,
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

    pub const fn data_partition_metadata(&self) -> WiiDataPartitionLoadMetadata {
        self.data_partition_metadata
    }

    pub fn bootstrap_disc_partition_handoff(&self) -> Result<WiiBootstrapDiscPartitionHandoff, DolrusError> {
        WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_offset_bytes(
            *self.disc_load_report.disc_header().disc_id_bytes(),
            self.data_partition_metadata.partition_offset_bytes(),
        )
    }

    pub fn bootstrap_system_configuration(&self) -> WiiBootstrapSystemConfiguration {
        WiiBootstrapSystemConfiguration::from_disc_region_code(self.disc_identity.region_code())
    }

    pub fn bootstrap_apploader_surface(&self) -> WiiBootstrapApploaderSurface {
        WiiBootstrapApploaderSurface::new()
    }

    pub fn data_partition_image(&self) -> Option<&WiiPartitionDataImage> {
        self.data_partition_image.as_ref()
    }

    pub const fn decrypted_partition_boot_metadata(&self) -> Option<WiiDecryptedPartitionBootMetadata> {
        self.decrypted_partition_boot_metadata
    }

    pub fn fst_image(&self) -> Option<&GcWiiFileSystemTableImage> {
        self.fst_image.as_ref()
    }

    pub fn apploader_image(&self) -> Option<&WiiApploaderImage> {
        self.apploader_image.as_ref()
    }

    pub fn apploader_bootstrap_image(&self) -> Option<&WiiApploaderBootstrapImage> {
        self.apploader_bootstrap_image.as_ref()
    }

    pub fn main_dol_image(&self) -> Option<&GcWiiExecutableDolImage> {
        self.main_dol_image.as_ref()
    }

    pub const fn cpu_model(&self) -> BroadwayModel {
        self.cpu_model
    }
}
