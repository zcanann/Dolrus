mod launch_capture_artifact;
mod output_formatting;

use std::fs;
use std::path::Path;

use self::launch_capture_artifact::{
    HeadlessGameCubeBootStateLaunchCaptureArtifact, HeadlessGcWiiBootStateBootLaunchCaptureArtifact, HeadlessGcWiiBootStateLaunchCaptureArtifact,
    HeadlessGcWiiDiscHeaderLaunchCaptureArtifact, HeadlessWiiBootStateLaunchCaptureArtifact, HeadlessWiiDataPartitionLaunchCaptureArtifact,
    build_powerpc_boot_state_launch_capture_artifact, maybe_write_launch_capture_json_artifact,
};
use self::output_formatting::{format_common_key_indexes, format_disc_format, format_hex_u32, format_hex_u64, format_yes_no};
use common_errors::DolrusError;
use common_filesystem::VirtualPath;
use emulation_common_disc::{DiscFormat, DiscHeader};
use emulation_gamecube_loader::{GameCubeBootPath, GameCubeProgramLoadRequest, GameCubeProgramLoader};
use emulation_gamecube_machine::GameCubeMachine;
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};
use emulation_wii_machine::WiiMachine;

const DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT: u64 = 0x100;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscBootStateRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    launch_capture_json_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    wii_partition_decryption_keys: WiiPartitionDecryptionKeys,
}

impl HeadlessGcWiiDiscBootStateRequest {
    pub(crate) fn new(disc_file_path: String) -> Self {
        Self {
            disc_file_path,
            gamecube_ipl_file_path: None,
            launch_capture_json_file_path: None,
            maximum_apploader_callback_instruction_count: DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT,
            wii_partition_decryption_keys: WiiPartitionDecryptionKeys::new(),
        }
    }

    pub(crate) fn with_gamecube_ipl_file_path(
        mut self,
        gamecube_ipl_file_path: String,
    ) -> Self {
        self.gamecube_ipl_file_path = Some(gamecube_ipl_file_path);
        self
    }

    pub(crate) fn with_maximum_apploader_callback_instruction_count(
        mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) -> Self {
        self.maximum_apploader_callback_instruction_count = maximum_apploader_callback_instruction_count;
        self
    }

    pub(crate) fn with_launch_capture_json_file_path(
        mut self,
        launch_capture_json_file_path: String,
    ) -> Self {
        self.launch_capture_json_file_path = Some(launch_capture_json_file_path);
        self
    }

    pub(crate) fn with_wii_common_key(
        mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> Self {
        self.wii_partition_decryption_keys = self
            .wii_partition_decryption_keys
            .clone()
            .with_common_key(common_key_index, common_key_bytes);
        self
    }

    pub(crate) fn disc_file_path(&self) -> &str {
        &self.disc_file_path
    }

    pub(crate) fn gamecube_ipl_file_path(&self) -> Option<&str> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub(crate) const fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub(crate) fn launch_capture_json_file_path(&self) -> Option<&str> {
        self.launch_capture_json_file_path.as_deref()
    }

    pub(crate) fn wii_partition_decryption_keys(&self) -> &WiiPartitionDecryptionKeys {
        &self.wii_partition_decryption_keys
    }
}

pub(crate) fn boot_gc_wii_disc_to_launch_state_and_format_output(boot_state_request: &HeadlessGcWiiDiscBootStateRequest) -> Result<String, DolrusError> {
    let disc_bytes = read_binary_file(boot_state_request.disc_file_path(), "GC/Wii disc file")?;
    let disc_header = DiscHeader::parse(&disc_bytes)?;

    match disc_header.format() {
        DiscFormat::GameCubeOpticalDisc => boot_gamecube_disc_to_launch_state(boot_state_request, &disc_header, &disc_bytes),
        DiscFormat::WiiOpticalDisc => boot_wii_disc_to_launch_state(boot_state_request, &disc_header, &disc_bytes),
    }
}

fn boot_gamecube_disc_to_launch_state(
    boot_state_request: &HeadlessGcWiiDiscBootStateRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if !boot_state_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        return Err(DolrusError::new("app-headless --wii-common-key only applies to Wii optical discs"));
    }

    let mut load_request = GameCubeProgramLoadRequest::new(VirtualPath::new(boot_state_request.disc_file_path()), disc_bytes);
    let gamecube_ipl_bytes = boot_state_request
        .gamecube_ipl_file_path()
        .map(|ipl_file_path| read_binary_file(ipl_file_path, "GameCube IPL file"))
        .transpose()?;
    if let (Some(gamecube_ipl_file_path), Some(gamecube_ipl_bytes)) = (boot_state_request.gamecube_ipl_file_path(), gamecube_ipl_bytes.as_deref()) {
        load_request = load_request.with_ipl_bytes(VirtualPath::new(gamecube_ipl_file_path), gamecube_ipl_bytes);
    }

    let load_report = GameCubeProgramLoader::build_load_report(load_request)?;
    let mut machine = GameCubeMachine::from_program_load_report(&load_report)?;
    if load_report.boot_path() == GameCubeBootPath::IplThenOpticalDisc {
        machine.begin_apploader_entry_from_ipl_load_report(&load_report)?;
    }
    let launch_state = machine.boot_main_dol_launch_state_from_load_report(&load_report, boot_state_request.maximum_apploader_callback_instruction_count())?;
    let machine_state_register = launch_state.machine_state_register();
    let main_dol_image = load_report.main_dol_image();
    let launch_capture_artifact = HeadlessGcWiiBootStateLaunchCaptureArtifact {
        capture_format_version: 1,
        console_name: "GameCube",
        disc_file_path: boot_state_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
        },
        boot: HeadlessGcWiiBootStateBootLaunchCaptureArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            maximum_apploader_callback_instruction_count: boot_state_request.maximum_apploader_callback_instruction_count(),
        },
        launch: build_powerpc_boot_state_launch_capture_artifact(
            main_dol_image.entry_point_address(),
            launch_state.program_counter(),
            launch_state.link_register(),
            &[
                ("r1", launch_state.general_purpose_register(1)?),
                ("r2", launch_state.general_purpose_register(2)?),
                ("r3", launch_state.general_purpose_register(3)?),
                ("r13", launch_state.general_purpose_register(13)?),
            ],
            format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
            machine_state_register.instruction_relocation_enabled,
            machine_state_register.data_relocation_enabled,
        ),
        gamecube: Some(HeadlessGameCubeBootStateLaunchCaptureArtifact {
            ipl_provided: load_report.ipl_image().is_some(),
            ipl_path: load_report
                .ipl_metadata()
                .map(|ipl_metadata| ipl_metadata.source_path().as_str().to_owned()),
        }),
        wii: None,
    };
    let launch_capture_output = maybe_write_launch_capture_json_artifact(boot_state_request.launch_capture_json_file_path(), &launch_capture_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc boot-state capture completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\ngamecube boot={:?} max-apploader-callback-instructions={}\ngamecube ipl provided={} path={}\ngamecube main-dol entry={} pc={} lr={}\ngamecube registers r1={} r2={} r3={} r13={}\ngamecube machine-state privilege={} instruction-relocation={} data-relocation={}{}",
        boot_state_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        load_report.boot_path(),
        boot_state_request.maximum_apploader_callback_instruction_count(),
        format_yes_no(load_report.ipl_image().is_some()),
        load_report
            .ipl_metadata()
            .map_or("none", |ipl_metadata| ipl_metadata.source_path().as_str()),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_state.program_counter()),
        format_hex_u32(launch_state.link_register()),
        format_hex_u32(launch_state.general_purpose_register(1)?),
        format_hex_u32(launch_state.general_purpose_register(2)?),
        format_hex_u32(launch_state.general_purpose_register(3)?),
        format_hex_u32(launch_state.general_purpose_register(13)?),
        format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
        format_yes_no(machine_state_register.instruction_relocation_enabled),
        format_yes_no(machine_state_register.data_relocation_enabled),
        launch_capture_output,
    ))
}

fn boot_wii_disc_to_launch_state(
    boot_state_request: &HeadlessGcWiiDiscBootStateRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if boot_state_request.gamecube_ipl_file_path().is_some() {
        return Err(DolrusError::new("app-headless --gamecube-ipl-file only applies to GameCube optical discs"));
    }

    let mut load_request = WiiProgramLoadRequest::new(VirtualPath::new(boot_state_request.disc_file_path()), disc_bytes);
    if !boot_state_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        load_request = load_request.with_partition_decryption_keys(boot_state_request.wii_partition_decryption_keys().clone());
    }

    let load_report = WiiProgramLoader::build_load_report(load_request)?;
    let mut machine = WiiMachine::from_program_load_report(&load_report)?;
    let launch_state = machine.boot_main_dol_launch_state_from_load_report(&load_report, boot_state_request.maximum_apploader_callback_instruction_count())?;
    let machine_state_register = launch_state.machine_state_register();
    let data_partition_metadata = load_report.data_partition_metadata();
    let title_ticket = data_partition_metadata.partition_ticket();
    let main_dol_image = load_report
        .main_dol_image()
        .ok_or_else(|| DolrusError::new("app-headless expected a typed Wii main DOL image before reporting boot-state launch registers"))?;
    let launch_capture_artifact = HeadlessGcWiiBootStateLaunchCaptureArtifact {
        capture_format_version: 1,
        console_name: "Wii",
        disc_file_path: boot_state_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
        },
        boot: HeadlessGcWiiBootStateBootLaunchCaptureArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            maximum_apploader_callback_instruction_count: boot_state_request.maximum_apploader_callback_instruction_count(),
        },
        launch: build_powerpc_boot_state_launch_capture_artifact(
            main_dol_image.entry_point_address(),
            launch_state.program_counter(),
            launch_state.link_register(),
            &[
                ("r1", launch_state.general_purpose_register(1)?),
                ("r3", launch_state.general_purpose_register(3)?),
            ],
            format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
            machine_state_register.instruction_relocation_enabled,
            machine_state_register.data_relocation_enabled,
        ),
        gamecube: None,
        wii: Some(HeadlessWiiBootStateLaunchCaptureArtifact {
            decrypted_data_available: load_report.decrypted_partition_boot_metadata().is_some(),
            common_key_indexes: boot_state_request
                .wii_partition_decryption_keys()
                .common_keys()
                .iter()
                .map(|common_key| common_key.index())
                .collect(),
            data_partition: HeadlessWiiDataPartitionLaunchCaptureArtifact {
                partition_group_index: data_partition_metadata.partition_group_index(),
                partition_index_within_group: data_partition_metadata.partition_index_within_group(),
                partition_offset_hex: format_hex_u64(data_partition_metadata.partition_offset_bytes()),
                title_id_hex: format_hex_u64(title_ticket.title_id()),
                common_key_index: title_ticket.common_key_index(),
            },
        }),
    };
    let launch_capture_output = maybe_write_launch_capture_json_artifact(boot_state_request.launch_capture_json_file_path(), &launch_capture_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc boot-state capture completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\nwii boot={:?} max-apploader-callback-instructions={}\nwii decrypted-data available={} common-key-indexes={}\nwii data-partition group={} index={} partition-offset={} title-id={} common-key-index={}\nwii main-dol entry={} pc={} lr={}\nwii registers r1={} r3={}\nwii machine-state privilege={} instruction-relocation={} data-relocation={}{}",
        boot_state_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        load_report.boot_path(),
        boot_state_request.maximum_apploader_callback_instruction_count(),
        format_yes_no(load_report.decrypted_partition_boot_metadata().is_some()),
        format_common_key_indexes(boot_state_request.wii_partition_decryption_keys()),
        data_partition_metadata.partition_group_index(),
        data_partition_metadata.partition_index_within_group(),
        format_hex_u64(data_partition_metadata.partition_offset_bytes()),
        format_hex_u64(title_ticket.title_id()),
        title_ticket.common_key_index(),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_state.program_counter()),
        format_hex_u32(launch_state.link_register()),
        format_hex_u32(launch_state.general_purpose_register(1)?),
        format_hex_u32(launch_state.general_purpose_register(3)?),
        format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
        format_yes_no(machine_state_register.instruction_relocation_enabled),
        format_yes_no(machine_state_register.data_relocation_enabled),
        launch_capture_output,
    ))
}

fn read_binary_file(
    file_path: &str,
    file_description: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(Path::new(file_path)).map_err(|error| DolrusError::new(format!("app-headless could not read {file_description} '{file_path}': {error}")))
}

#[cfg(test)]
mod tests;
