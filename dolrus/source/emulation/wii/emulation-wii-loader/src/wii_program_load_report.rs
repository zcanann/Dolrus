use emulation_common_loader::GcWiiOpticalDiscLoadReport;
use emulation_powerpc_broadway::BroadwayModel;

use crate::{WiiApploaderImage, WiiBootPath, WiiDataPartitionLoadMetadata, WiiDecryptedPartitionBootMetadata, WiiDiscIdentity};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiiProgramLoadReport {
    boot_path: WiiBootPath,
    disc_load_report: GcWiiOpticalDiscLoadReport,
    disc_identity: WiiDiscIdentity,
    data_partition_metadata: WiiDataPartitionLoadMetadata,
    decrypted_partition_boot_metadata: Option<WiiDecryptedPartitionBootMetadata>,
    apploader_image: Option<WiiApploaderImage>,
    cpu_model: BroadwayModel,
}

impl WiiProgramLoadReport {
    pub fn new(
        boot_path: WiiBootPath,
        disc_load_report: GcWiiOpticalDiscLoadReport,
        disc_identity: WiiDiscIdentity,
        data_partition_metadata: WiiDataPartitionLoadMetadata,
        decrypted_partition_boot_metadata: Option<WiiDecryptedPartitionBootMetadata>,
        apploader_image: Option<WiiApploaderImage>,
        cpu_model: BroadwayModel,
    ) -> Self {
        Self {
            boot_path,
            disc_load_report,
            disc_identity,
            data_partition_metadata,
            decrypted_partition_boot_metadata,
            apploader_image,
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

    pub const fn decrypted_partition_boot_metadata(&self) -> Option<WiiDecryptedPartitionBootMetadata> {
        self.decrypted_partition_boot_metadata
    }

    pub fn apploader_image(&self) -> Option<&WiiApploaderImage> {
        self.apploader_image.as_ref()
    }

    pub const fn cpu_model(&self) -> BroadwayModel {
        self.cpu_model
    }
}
