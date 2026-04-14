use common_filesystem::VirtualPath;
use emulation_wii_loader::wii_synthetic_disc_fixture::{
    STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS, WiiEncryptedPartitionBootMetadataFixture, WiiSyntheticApploaderProgramDescriptor, build_wii_disc_bytes,
};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadReport, WiiProgramLoadRequest, WiiProgramLoader};

use crate::WiiMachineApploaderBootstrapState;

use super::machine_bootstrap_helpers::standard_entry_populated_apploader_bootstrap_state;

const COMMON_KEY_BYTES: [u8; 16] = [0x42; 16];
const TITLE_KEY_BYTES: [u8; 16] = [0x24; 16];
const TITLE_ID: u64 = 0x0001_0000_524D_4745;

pub(crate) fn build_standard_wii_load_report() -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_close_return_value(STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

pub(crate) fn build_wii_load_report_with_apploader_close_return_value(apploader_close_return_value: u32) -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(
        standard_entry_populated_apploader_bootstrap_state(),
        apploader_close_return_value,
    )
}

pub(crate) fn build_wii_load_report_with_apploader_bootstrap_state(apploader_bootstrap_state: WiiMachineApploaderBootstrapState) -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(apploader_bootstrap_state, STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

fn build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(
    apploader_bootstrap_state: WiiMachineApploaderBootstrapState,
    apploader_close_return_value: u32,
) -> WiiProgramLoadReport {
    let synthetic_apploader_program_descriptor =
        WiiSyntheticApploaderProgramDescriptor::from_bootstrap_state(apploader_bootstrap_state).with_close_return_value(apploader_close_return_value);
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(
            WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1)
                .with_synthetic_apploader_program_descriptor(synthetic_apploader_program_descriptor),
        ),
    );

    WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES)),
    )
    .unwrap()
}

pub(crate) fn build_undecrypted_wii_load_report() -> WiiProgramLoadReport {
    let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], None);

    WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap()
}
