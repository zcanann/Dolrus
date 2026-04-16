use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::VirtualPath;
use emulation_common_disc::{DiscFormat, DiscHeader};
use emulation_gamecube_loader::{GameCubeBootPath, GameCubeProgramLoadRequest, GameCubeProgramLoader};
use emulation_gamecube_machine::GameCubeMachine;
use emulation_powerpc_interpreter::{
    InterpreterStopReason, PowerPcInterpreterExecutionCapture, PowerPcInterpreterRunOutcome, PowerPcMainRamCaptureAddressRange, PowerPcMainRamReadCapture,
    PowerPcMainRamWriteCapture,
};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};
use emulation_wii_machine::WiiMachine;
use serde::Serialize;

const DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT: u64 = 0x100;
const DEFAULT_MAIN_DOL_INSTRUCTION_COUNT: u64 = 1;
const DEFAULT_MAIN_DOL_TRACE_INSTRUCTION_COUNT: u64 = 0;
const DEFAULT_MAIN_DOL_READ_CAPTURE_LIMIT: u64 = 0;
const DEFAULT_MAIN_DOL_WRITE_CAPTURE_LIMIT: u64 = 0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscMainDolStepRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    launch_capture_json_file_path: Option<String>,
    wii_partition_decryption_keys: WiiPartitionDecryptionKeys,
}

impl HeadlessGcWiiDiscMainDolStepRequest {
    pub(crate) fn new(disc_file_path: String) -> Self {
        Self {
            disc_file_path,
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT,
            main_dol_instruction_count: DEFAULT_MAIN_DOL_INSTRUCTION_COUNT,
            main_dol_trace_instruction_count: DEFAULT_MAIN_DOL_TRACE_INSTRUCTION_COUNT,
            main_dol_read_capture_limit: DEFAULT_MAIN_DOL_READ_CAPTURE_LIMIT,
            main_dol_write_capture_limit: DEFAULT_MAIN_DOL_WRITE_CAPTURE_LIMIT,
            main_dol_capture_address_range: None,
            launch_capture_json_file_path: None,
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

    pub(crate) fn with_main_dol_instruction_count(
        mut self,
        main_dol_instruction_count: u64,
    ) -> Self {
        self.main_dol_instruction_count = main_dol_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_trace_instruction_count(
        mut self,
        main_dol_trace_instruction_count: u64,
    ) -> Self {
        self.main_dol_trace_instruction_count = main_dol_trace_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_read_capture_limit(
        mut self,
        main_dol_read_capture_limit: u64,
    ) -> Self {
        self.main_dol_read_capture_limit = main_dol_read_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_write_capture_limit(
        mut self,
        main_dol_write_capture_limit: u64,
    ) -> Self {
        self.main_dol_write_capture_limit = main_dol_write_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_capture_address_range(
        mut self,
        start_address: u32,
        end_address_exclusive: u32,
    ) -> Self {
        self.main_dol_capture_address_range = Some(PowerPcMainRamCaptureAddressRange::new(start_address, end_address_exclusive));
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

    pub(crate) const fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub(crate) const fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub(crate) const fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub(crate) const fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub(crate) const fn main_dol_capture_address_range(&self) -> Option<PowerPcMainRamCaptureAddressRange> {
        self.main_dol_capture_address_range
    }

    pub(crate) fn launch_capture_json_file_path(&self) -> Option<&str> {
        self.launch_capture_json_file_path.as_deref()
    }

    pub(crate) fn wii_partition_decryption_keys(&self) -> &WiiPartitionDecryptionKeys {
        &self.wii_partition_decryption_keys
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HeadlessPowerPcInstructionTraceLine {
    step_index: u64,
    program_counter: u32,
    instruction_word: u32,
    next_program_counter: u32,
    link_register: u32,
}

impl HeadlessPowerPcInstructionTraceLine {
    const fn new(
        step_index: u64,
        program_counter: u32,
        instruction_word: u32,
        next_program_counter: u32,
        link_register: u32,
    ) -> Self {
        Self {
            step_index,
            program_counter,
            instruction_word,
            next_program_counter,
            link_register,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HeadlessPowerPcMainRamReadCaptureLine {
    step_index: u64,
    address: u32,
    byte_width: u8,
    value: u32,
}

impl HeadlessPowerPcMainRamReadCaptureLine {
    const fn new(
        step_index: u64,
        address: u32,
        byte_width: u8,
        value: u32,
    ) -> Self {
        Self {
            step_index,
            address,
            byte_width,
            value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HeadlessPowerPcMainRamWriteCaptureLine {
    step_index: u64,
    address: u32,
    byte_width: u8,
    value: u32,
}

impl HeadlessPowerPcMainRamWriteCaptureLine {
    const fn new(
        step_index: u64,
        address: u32,
        byte_width: u8,
        value: u32,
    ) -> Self {
        Self {
            step_index,
            address,
            byte_width,
            value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HeadlessPowerPcExecutionDiagnosticCapture {
    run_outcome: PowerPcInterpreterRunOutcome,
    trace_lines: Vec<HeadlessPowerPcInstructionTraceLine>,
    main_ram_read_captures: Vec<HeadlessPowerPcMainRamReadCaptureLine>,
    main_ram_write_captures: Vec<HeadlessPowerPcMainRamWriteCaptureLine>,
}

impl HeadlessPowerPcExecutionDiagnosticCapture {
    fn new(
        run_outcome: PowerPcInterpreterRunOutcome,
        trace_lines: Vec<HeadlessPowerPcInstructionTraceLine>,
        main_ram_read_captures: Vec<HeadlessPowerPcMainRamReadCaptureLine>,
        main_ram_write_captures: Vec<HeadlessPowerPcMainRamWriteCaptureLine>,
    ) -> Self {
        Self {
            run_outcome,
            trace_lines,
            main_ram_read_captures,
            main_ram_write_captures,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessGcWiiMainDolLaunchCaptureArtifact {
    capture_format_version: u32,
    console_name: &'static str,
    disc_file_path: String,
    disc_format: &'static str,
    disc_byte_count: usize,
    header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact,
    boot: HeadlessGcWiiMainDolBootLaunchCaptureArtifact,
    launch: HeadlessPowerPcMainDolLaunchCaptureArtifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    gamecube: Option<HeadlessGameCubeMainDolLaunchCaptureArtifact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wii: Option<HeadlessWiiMainDolLaunchCaptureArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
    disc_id: String,
    game_title: String,
    disc_number: u8,
    disc_version: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessGcWiiMainDolBootLaunchCaptureArtifact {
    boot_path: String,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    main_dol_capture_address_range_start_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    main_dol_capture_address_range_end_exclusive_hex: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcMainDolLaunchCaptureArtifact {
    entry_point_address_hex: String,
    launch_program_counter_hex: String,
    run_outcome: HeadlessPowerPcRunOutcomeLaunchCaptureArtifact,
    final_state: HeadlessPowerPcFinalStateLaunchCaptureArtifact,
    instruction_trace_requested_count: u64,
    instruction_trace_captured_count: usize,
    instruction_trace: Vec<HeadlessPowerPcInstructionTraceLaunchCaptureArtifact>,
    main_ram_read_capture_requested_count: u64,
    main_ram_read_capture_captured_count: usize,
    main_ram_read_capture: Vec<HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact>,
    main_ram_write_capture_requested_count: u64,
    main_ram_write_capture_captured_count: usize,
    main_ram_write_capture: Vec<HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcRunOutcomeLaunchCaptureArtifact {
    executed_instruction_count: u64,
    stop_reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcFinalStateLaunchCaptureArtifact {
    program_counter_hex: String,
    link_register_hex: String,
    registers: Vec<HeadlessPowerPcRegisterLaunchCaptureArtifact>,
    machine_state: HeadlessPowerPcMachineStateLaunchCaptureArtifact,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcRegisterLaunchCaptureArtifact {
    name: &'static str,
    value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcMachineStateLaunchCaptureArtifact {
    privilege_level: String,
    instruction_relocation_enabled: bool,
    data_relocation_enabled: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcInstructionTraceLaunchCaptureArtifact {
    step_index: u64,
    program_counter_hex: String,
    instruction_word_hex: String,
    next_program_counter_hex: String,
    link_register_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact {
    step_index: u64,
    address_hex: String,
    byte_width: u8,
    value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact {
    step_index: u64,
    address_hex: String,
    byte_width: u8,
    value_hex: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessGameCubeMainDolLaunchCaptureArtifact {
    ipl_provided: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    ipl_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessWiiMainDolLaunchCaptureArtifact {
    decrypted_data_available: bool,
    common_key_indexes: Vec<u8>,
    data_partition: HeadlessWiiDataPartitionLaunchCaptureArtifact,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HeadlessWiiDataPartitionLaunchCaptureArtifact {
    partition_group_index: usize,
    partition_index_within_group: usize,
    partition_offset_hex: String,
    title_id_hex: String,
    common_key_index: u8,
}

pub(crate) fn step_gc_wii_disc_main_dol_and_format_output(step_request: &HeadlessGcWiiDiscMainDolStepRequest) -> Result<String, DolrusError> {
    let disc_bytes = read_binary_file(step_request.disc_file_path(), "GC/Wii disc file")?;
    let disc_header = DiscHeader::parse(&disc_bytes)?;

    match disc_header.format() {
        DiscFormat::GameCubeOpticalDisc => step_gamecube_disc_main_dol(step_request, &disc_header, &disc_bytes),
        DiscFormat::WiiOpticalDisc => step_wii_disc_main_dol(step_request, &disc_header, &disc_bytes),
    }
}

fn step_gamecube_disc_main_dol(
    step_request: &HeadlessGcWiiDiscMainDolStepRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if !step_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        return Err(DolrusError::new("app-headless --wii-common-key only applies to Wii optical discs"));
    }

    let mut load_request = GameCubeProgramLoadRequest::new(VirtualPath::new(step_request.disc_file_path()), disc_bytes);
    let gamecube_ipl_bytes = step_request
        .gamecube_ipl_file_path()
        .map(|ipl_file_path| read_binary_file(ipl_file_path, "GameCube IPL file"))
        .transpose()?;
    if let (Some(gamecube_ipl_file_path), Some(gamecube_ipl_bytes)) = (step_request.gamecube_ipl_file_path(), gamecube_ipl_bytes.as_deref()) {
        load_request = load_request.with_ipl_bytes(VirtualPath::new(gamecube_ipl_file_path), gamecube_ipl_bytes);
    }

    let load_report = GameCubeProgramLoader::build_load_report(load_request)?;
    let mut machine = GameCubeMachine::from_program_load_report(&load_report)?;
    if load_report.boot_path() == GameCubeBootPath::IplThenOpticalDisc {
        machine.begin_apploader_entry_from_ipl_load_report(&load_report)?;
    }

    let mut execution_state =
        machine.boot_main_dol_execution_state_from_load_report(&load_report, step_request.maximum_apploader_callback_instruction_count())?;
    let launch_program_counter = execution_state.program_counter();
    let diagnostic_capture = capture_powerpc_main_dol_execution_diagnostics(
        &mut machine,
        &mut execution_state,
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        step_request.main_dol_read_capture_limit(),
        step_request.main_dol_write_capture_limit(),
        step_request.main_dol_capture_address_range(),
        GameCubeMachine::read_gekko_instruction_word_from_main_ram,
        GameCubeMachine::execute_gekko_instructions_from_main_ram_with_capture,
        |execution_state| execution_state.program_counter(),
        |execution_state| execution_state.link_register(),
    )?;
    let machine_state_register = execution_state.machine_state_register();
    let main_dol_image = load_report.main_dol_image();
    let instruction_trace_output =
        format_instruction_trace_output("gamecube", step_request.main_dol_trace_instruction_count(), &diagnostic_capture.trace_lines);
    let main_ram_read_capture_output = format_main_ram_read_capture_output(
        "gamecube",
        step_request.main_dol_read_capture_limit(),
        &diagnostic_capture.main_ram_read_captures,
    );
    let main_ram_write_capture_output = format_main_ram_write_capture_output(
        "gamecube",
        step_request.main_dol_write_capture_limit(),
        &diagnostic_capture.main_ram_write_captures,
    );
    let stop_reason = format_stop_reason(diagnostic_capture.run_outcome);
    let launch_capture_artifact = HeadlessGcWiiMainDolLaunchCaptureArtifact {
        capture_format_version: 3,
        console_name: "GameCube",
        disc_file_path: step_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
        },
        boot: HeadlessGcWiiMainDolBootLaunchCaptureArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            maximum_apploader_callback_instruction_count: step_request.maximum_apploader_callback_instruction_count(),
            main_dol_instruction_count: step_request.main_dol_instruction_count(),
            main_dol_trace_instruction_count: step_request.main_dol_trace_instruction_count(),
            main_dol_read_capture_limit: step_request.main_dol_read_capture_limit(),
            main_dol_write_capture_limit: step_request.main_dol_write_capture_limit(),
            main_dol_capture_address_range_start_hex: step_request
                .main_dol_capture_address_range()
                .map(|capture_address_range| format_hex_u32(capture_address_range.start_address())),
            main_dol_capture_address_range_end_exclusive_hex: step_request
                .main_dol_capture_address_range()
                .map(|capture_address_range| format_hex_u32(capture_address_range.end_address_exclusive())),
        },
        launch: build_powerpc_launch_capture_artifact(
            main_dol_image.entry_point_address(),
            launch_program_counter,
            diagnostic_capture.run_outcome,
            &diagnostic_capture.trace_lines,
            step_request.main_dol_trace_instruction_count(),
            &diagnostic_capture.main_ram_read_captures,
            step_request.main_dol_read_capture_limit(),
            &diagnostic_capture.main_ram_write_captures,
            step_request.main_dol_write_capture_limit(),
            execution_state.program_counter(),
            execution_state.link_register(),
            &[
                ("r1", execution_state.general_purpose_register(1)?),
                ("r2", execution_state.general_purpose_register(2)?),
                ("r3", execution_state.general_purpose_register(3)?),
                ("r4", execution_state.general_purpose_register(4)?),
                ("r6", execution_state.general_purpose_register(6)?),
                ("r12", execution_state.general_purpose_register(12)?),
            ],
            format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
            machine_state_register.instruction_relocation_enabled,
            machine_state_register.data_relocation_enabled,
        ),
        gamecube: Some(HeadlessGameCubeMainDolLaunchCaptureArtifact {
            ipl_provided: load_report.ipl_image().is_some(),
            ipl_path: load_report
                .ipl_metadata()
                .map(|ipl_metadata| ipl_metadata.source_path().as_str().to_owned()),
        }),
        wii: None,
    };
    let launch_capture_output = maybe_write_launch_capture_json_artifact(step_request.launch_capture_json_file_path(), &launch_capture_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc main-DOL step completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\ngamecube boot={:?} max-apploader-callback-instructions={} main-dol-instructions={} main-dol-trace-instructions={} main-dol-read-capture-limit={} main-dol-write-capture-limit={} main-dol-capture-address-range={}\ngamecube ipl provided={} path={}\ngamecube main-dol entry={} launch-pc={} executed-instructions={} stop-reason={}{}{}{}\ngamecube final pc={} lr={}\ngamecube registers r1={} r2={} r3={} r4={} r6={} r12={}\ngamecube machine-state privilege={} instruction-relocation={} data-relocation={}{}",
        step_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        load_report.boot_path(),
        step_request.maximum_apploader_callback_instruction_count(),
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        step_request.main_dol_read_capture_limit(),
        step_request.main_dol_write_capture_limit(),
        format_capture_address_range(step_request.main_dol_capture_address_range()),
        format_yes_no(load_report.ipl_image().is_some()),
        load_report
            .ipl_metadata()
            .map_or("none", |ipl_metadata| ipl_metadata.source_path().as_str()),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_program_counter),
        diagnostic_capture.run_outcome.executed_instruction_count(),
        stop_reason,
        instruction_trace_output,
        main_ram_read_capture_output,
        main_ram_write_capture_output,
        format_hex_u32(execution_state.program_counter()),
        format_hex_u32(execution_state.link_register()),
        format_hex_u32(execution_state.general_purpose_register(1)?),
        format_hex_u32(execution_state.general_purpose_register(2)?),
        format_hex_u32(execution_state.general_purpose_register(3)?),
        format_hex_u32(execution_state.general_purpose_register(4)?),
        format_hex_u32(execution_state.general_purpose_register(6)?),
        format_hex_u32(execution_state.general_purpose_register(12)?),
        format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
        format_yes_no(machine_state_register.instruction_relocation_enabled),
        format_yes_no(machine_state_register.data_relocation_enabled),
        launch_capture_output,
    ))
}

fn step_wii_disc_main_dol(
    step_request: &HeadlessGcWiiDiscMainDolStepRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if step_request.gamecube_ipl_file_path().is_some() {
        return Err(DolrusError::new("app-headless --gamecube-ipl-file only applies to GameCube optical discs"));
    }

    let mut load_request = WiiProgramLoadRequest::new(VirtualPath::new(step_request.disc_file_path()), disc_bytes);
    if !step_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        load_request = load_request.with_partition_decryption_keys(step_request.wii_partition_decryption_keys().clone());
    }

    let load_report = WiiProgramLoader::build_load_report(load_request)?;
    let mut machine = WiiMachine::from_program_load_report(&load_report)?;
    let mut execution_state =
        machine.boot_main_dol_execution_state_from_load_report(&load_report, step_request.maximum_apploader_callback_instruction_count())?;
    let launch_program_counter = execution_state.program_counter();
    let diagnostic_capture = capture_powerpc_main_dol_execution_diagnostics(
        &mut machine,
        &mut execution_state,
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        step_request.main_dol_read_capture_limit(),
        step_request.main_dol_write_capture_limit(),
        step_request.main_dol_capture_address_range(),
        WiiMachine::read_broadway_instruction_word_from_main_ram,
        WiiMachine::execute_broadway_instructions_from_main_ram_with_capture,
        |execution_state| execution_state.program_counter(),
        |execution_state| execution_state.link_register(),
    )?;
    let machine_state_register = execution_state.machine_state_register();
    let data_partition_metadata = load_report.data_partition_metadata();
    let title_ticket = data_partition_metadata.partition_ticket();
    let main_dol_image = load_report
        .main_dol_image()
        .ok_or_else(|| DolrusError::new("app-headless expected a typed Wii main DOL image before reporting stepped execution state"))?;
    let instruction_trace_output = format_instruction_trace_output("wii", step_request.main_dol_trace_instruction_count(), &diagnostic_capture.trace_lines);
    let main_ram_read_capture_output =
        format_main_ram_read_capture_output("wii", step_request.main_dol_read_capture_limit(), &diagnostic_capture.main_ram_read_captures);
    let main_ram_write_capture_output =
        format_main_ram_write_capture_output("wii", step_request.main_dol_write_capture_limit(), &diagnostic_capture.main_ram_write_captures);
    let stop_reason = format_stop_reason(diagnostic_capture.run_outcome);
    let launch_capture_artifact = HeadlessGcWiiMainDolLaunchCaptureArtifact {
        capture_format_version: 3,
        console_name: "Wii",
        disc_file_path: step_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderLaunchCaptureArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
        },
        boot: HeadlessGcWiiMainDolBootLaunchCaptureArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            maximum_apploader_callback_instruction_count: step_request.maximum_apploader_callback_instruction_count(),
            main_dol_instruction_count: step_request.main_dol_instruction_count(),
            main_dol_trace_instruction_count: step_request.main_dol_trace_instruction_count(),
            main_dol_read_capture_limit: step_request.main_dol_read_capture_limit(),
            main_dol_write_capture_limit: step_request.main_dol_write_capture_limit(),
            main_dol_capture_address_range_start_hex: step_request
                .main_dol_capture_address_range()
                .map(|capture_address_range| format_hex_u32(capture_address_range.start_address())),
            main_dol_capture_address_range_end_exclusive_hex: step_request
                .main_dol_capture_address_range()
                .map(|capture_address_range| format_hex_u32(capture_address_range.end_address_exclusive())),
        },
        launch: build_powerpc_launch_capture_artifact(
            main_dol_image.entry_point_address(),
            launch_program_counter,
            diagnostic_capture.run_outcome,
            &diagnostic_capture.trace_lines,
            step_request.main_dol_trace_instruction_count(),
            &diagnostic_capture.main_ram_read_captures,
            step_request.main_dol_read_capture_limit(),
            &diagnostic_capture.main_ram_write_captures,
            step_request.main_dol_write_capture_limit(),
            execution_state.program_counter(),
            execution_state.link_register(),
            &[
                ("r1", execution_state.general_purpose_register(1)?),
                ("r3", execution_state.general_purpose_register(3)?),
                ("r4", execution_state.general_purpose_register(4)?),
                ("r6", execution_state.general_purpose_register(6)?),
                ("r12", execution_state.general_purpose_register(12)?),
            ],
            format!("{:?}", machine_state_register.privilege_level).to_ascii_lowercase(),
            machine_state_register.instruction_relocation_enabled,
            machine_state_register.data_relocation_enabled,
        ),
        gamecube: None,
        wii: Some(HeadlessWiiMainDolLaunchCaptureArtifact {
            decrypted_data_available: load_report.decrypted_partition_boot_metadata().is_some(),
            common_key_indexes: step_request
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
    let launch_capture_output = maybe_write_launch_capture_json_artifact(step_request.launch_capture_json_file_path(), &launch_capture_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc main-DOL step completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\nwii boot={:?} max-apploader-callback-instructions={} main-dol-instructions={} main-dol-trace-instructions={} main-dol-read-capture-limit={} main-dol-write-capture-limit={} main-dol-capture-address-range={}\nwii decrypted-data available={} common-key-indexes={}\nwii data-partition group={} index={} partition-offset={} title-id={} common-key-index={}\nwii main-dol entry={} launch-pc={} executed-instructions={} stop-reason={}{}{}{}\nwii final pc={} lr={}\nwii registers r1={} r3={} r4={} r6={} r12={}\nwii machine-state privilege={} instruction-relocation={} data-relocation={}{}",
        step_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        load_report.boot_path(),
        step_request.maximum_apploader_callback_instruction_count(),
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        step_request.main_dol_read_capture_limit(),
        step_request.main_dol_write_capture_limit(),
        format_capture_address_range(step_request.main_dol_capture_address_range()),
        format_yes_no(load_report.decrypted_partition_boot_metadata().is_some()),
        format_common_key_indexes(step_request.wii_partition_decryption_keys()),
        data_partition_metadata.partition_group_index(),
        data_partition_metadata.partition_index_within_group(),
        format_hex_u64(data_partition_metadata.partition_offset_bytes()),
        format_hex_u64(title_ticket.title_id()),
        title_ticket.common_key_index(),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_program_counter),
        diagnostic_capture.run_outcome.executed_instruction_count(),
        stop_reason,
        instruction_trace_output,
        main_ram_read_capture_output,
        main_ram_write_capture_output,
        format_hex_u32(execution_state.program_counter()),
        format_hex_u32(execution_state.link_register()),
        format_hex_u32(execution_state.general_purpose_register(1)?),
        format_hex_u32(execution_state.general_purpose_register(3)?),
        format_hex_u32(execution_state.general_purpose_register(4)?),
        format_hex_u32(execution_state.general_purpose_register(6)?),
        format_hex_u32(execution_state.general_purpose_register(12)?),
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

fn capture_powerpc_main_dol_execution_diagnostics<
    Machine,
    ExecutionState,
    ReadInstructionWord,
    ExecuteInstructionsWithCapture,
    ReadProgramCounter,
    ReadLinkRegister,
>(
    machine: &mut Machine,
    execution_state: &mut ExecutionState,
    maximum_instruction_count: u64,
    trace_instruction_count: u64,
    read_capture_limit: u64,
    write_capture_limit: u64,
    capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    read_instruction_word: ReadInstructionWord,
    execute_instructions_with_capture: ExecuteInstructionsWithCapture,
    read_program_counter: ReadProgramCounter,
    read_link_register: ReadLinkRegister,
) -> Result<HeadlessPowerPcExecutionDiagnosticCapture, DolrusError>
where
    ReadInstructionWord: Fn(&Machine, u32) -> Result<u32, DolrusError>,
    ExecuteInstructionsWithCapture: Fn(
        &mut Machine,
        &mut ExecutionState,
        u64,
        usize,
        usize,
        Option<PowerPcMainRamCaptureAddressRange>,
    ) -> Result<PowerPcInterpreterExecutionCapture, DolrusError>,
    ReadProgramCounter: Fn(&ExecutionState) -> u32,
    ReadLinkRegister: Fn(&ExecutionState) -> u32,
{
    let mut trace_lines = Vec::new();
    let mut main_ram_read_captures = Vec::new();
    let mut main_ram_write_captures = Vec::new();
    let mut executed_instruction_count = 0;
    let mut final_stop_reason = InterpreterStopReason::BudgetExhausted;
    let trace_budget = maximum_instruction_count.min(trace_instruction_count);
    let requested_read_capture_count = usize::try_from(read_capture_limit).map_err(|_| {
        DolrusError::new(format!(
            "app-headless main DOL read capture limit {read_capture_limit} exceeds this host's supported usize range"
        ))
    })?;
    let requested_write_capture_count = usize::try_from(write_capture_limit).map_err(|_| {
        DolrusError::new(format!(
            "app-headless main DOL write capture limit {write_capture_limit} exceeds this host's supported usize range"
        ))
    })?;

    while executed_instruction_count < maximum_instruction_count
        && ((trace_lines.len() as u64) < trace_budget
            || main_ram_read_captures.len() < requested_read_capture_count
            || main_ram_write_captures.len() < requested_write_capture_count)
    {
        let trace_step_index = executed_instruction_count;
        let should_trace_instruction = trace_step_index < trace_budget;
        let program_counter = read_program_counter(execution_state);
        let instruction_word = if should_trace_instruction {
            Some(read_instruction_word(machine, program_counter)?)
        } else {
            None
        };
        let remaining_read_capture_budget = requested_read_capture_count.saturating_sub(main_ram_read_captures.len());
        let remaining_write_capture_budget = requested_write_capture_count.saturating_sub(main_ram_write_captures.len());
        let step_capture = execute_instructions_with_capture(
            machine,
            execution_state,
            1,
            remaining_read_capture_budget,
            remaining_write_capture_budget,
            capture_address_range,
        )?;

        executed_instruction_count += step_capture.run_outcome().executed_instruction_count();
        final_stop_reason = step_capture.run_outcome().stop_reason();
        append_main_ram_read_captures(&mut main_ram_read_captures, trace_step_index, step_capture.main_ram_read_captures());
        append_main_ram_write_captures(&mut main_ram_write_captures, trace_step_index, step_capture.main_ram_write_captures());

        if let Some(instruction_word) = instruction_word {
            trace_lines.push(HeadlessPowerPcInstructionTraceLine::new(
                trace_step_index,
                program_counter,
                instruction_word,
                read_program_counter(execution_state),
                read_link_register(execution_state),
            ));
        }

        if step_capture.run_outcome().executed_instruction_count() == 0 || step_capture.run_outcome().stop_reason() != InterpreterStopReason::BudgetExhausted {
            return Ok(HeadlessPowerPcExecutionDiagnosticCapture::new(
                PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
                trace_lines,
                main_ram_read_captures,
                main_ram_write_captures,
            ));
        }
    }

    let remaining_instruction_count = maximum_instruction_count.saturating_sub(executed_instruction_count);
    if remaining_instruction_count > 0 {
        let remaining_capture = execute_instructions_with_capture(
            machine,
            execution_state,
            remaining_instruction_count,
            requested_read_capture_count.saturating_sub(main_ram_read_captures.len()),
            requested_write_capture_count.saturating_sub(main_ram_write_captures.len()),
            capture_address_range,
        )?;
        append_main_ram_read_captures(
            &mut main_ram_read_captures,
            executed_instruction_count,
            remaining_capture.main_ram_read_captures(),
        );
        append_main_ram_write_captures(
            &mut main_ram_write_captures,
            executed_instruction_count,
            remaining_capture.main_ram_write_captures(),
        );
        executed_instruction_count += remaining_capture.run_outcome().executed_instruction_count();
        final_stop_reason = remaining_capture.run_outcome().stop_reason();
    }

    Ok(HeadlessPowerPcExecutionDiagnosticCapture::new(
        PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
        trace_lines,
        main_ram_read_captures,
        main_ram_write_captures,
    ))
}

fn append_main_ram_read_captures(
    destination: &mut Vec<HeadlessPowerPcMainRamReadCaptureLine>,
    instruction_step_index_offset: u64,
    source: &[PowerPcMainRamReadCapture],
) {
    for source_capture in source {
        destination.push(HeadlessPowerPcMainRamReadCaptureLine::new(
            instruction_step_index_offset + source_capture.instruction_step_index(),
            source_capture.address(),
            source_capture.byte_width(),
            source_capture.value(),
        ));
    }
}

fn append_main_ram_write_captures(
    destination: &mut Vec<HeadlessPowerPcMainRamWriteCaptureLine>,
    instruction_step_index_offset: u64,
    source: &[PowerPcMainRamWriteCapture],
) {
    for source_capture in source {
        destination.push(HeadlessPowerPcMainRamWriteCaptureLine::new(
            instruction_step_index_offset + source_capture.instruction_step_index(),
            source_capture.address(),
            source_capture.byte_width(),
            source_capture.value(),
        ));
    }
}

fn build_powerpc_launch_capture_artifact(
    entry_point_address: u32,
    launch_program_counter: u32,
    run_outcome: PowerPcInterpreterRunOutcome,
    trace_lines: &[HeadlessPowerPcInstructionTraceLine],
    requested_trace_instruction_count: u64,
    main_ram_read_captures: &[HeadlessPowerPcMainRamReadCaptureLine],
    requested_read_capture_count: u64,
    main_ram_write_captures: &[HeadlessPowerPcMainRamWriteCaptureLine],
    requested_write_capture_count: u64,
    final_program_counter: u32,
    final_link_register: u32,
    register_values: &[(&'static str, u32)],
    privilege_level: String,
    instruction_relocation_enabled: bool,
    data_relocation_enabled: bool,
) -> HeadlessPowerPcMainDolLaunchCaptureArtifact {
    HeadlessPowerPcMainDolLaunchCaptureArtifact {
        entry_point_address_hex: format_hex_u32(entry_point_address),
        launch_program_counter_hex: format_hex_u32(launch_program_counter),
        run_outcome: HeadlessPowerPcRunOutcomeLaunchCaptureArtifact {
            executed_instruction_count: run_outcome.executed_instruction_count(),
            stop_reason: format_stop_reason(run_outcome),
        },
        final_state: HeadlessPowerPcFinalStateLaunchCaptureArtifact {
            program_counter_hex: format_hex_u32(final_program_counter),
            link_register_hex: format_hex_u32(final_link_register),
            registers: register_values
                .iter()
                .map(|(register_name, register_value)| HeadlessPowerPcRegisterLaunchCaptureArtifact {
                    name: register_name,
                    value_hex: format_hex_u32(*register_value),
                })
                .collect(),
            machine_state: HeadlessPowerPcMachineStateLaunchCaptureArtifact {
                privilege_level,
                instruction_relocation_enabled,
                data_relocation_enabled,
            },
        },
        instruction_trace_requested_count: requested_trace_instruction_count,
        instruction_trace_captured_count: trace_lines.len(),
        instruction_trace: trace_lines
            .iter()
            .map(|trace_line| HeadlessPowerPcInstructionTraceLaunchCaptureArtifact {
                step_index: trace_line.step_index,
                program_counter_hex: format_hex_u32(trace_line.program_counter),
                instruction_word_hex: format_hex_u32(trace_line.instruction_word),
                next_program_counter_hex: format_hex_u32(trace_line.next_program_counter),
                link_register_hex: format_hex_u32(trace_line.link_register),
            })
            .collect(),
        main_ram_read_capture_requested_count: requested_read_capture_count,
        main_ram_read_capture_captured_count: main_ram_read_captures.len(),
        main_ram_read_capture: main_ram_read_captures
            .iter()
            .map(|read_capture| HeadlessPowerPcMainRamReadCaptureLaunchCaptureArtifact {
                step_index: read_capture.step_index,
                address_hex: format_hex_u32(read_capture.address),
                byte_width: read_capture.byte_width,
                value_hex: format_hex_u32_with_byte_width(read_capture.value, read_capture.byte_width),
            })
            .collect(),
        main_ram_write_capture_requested_count: requested_write_capture_count,
        main_ram_write_capture_captured_count: main_ram_write_captures.len(),
        main_ram_write_capture: main_ram_write_captures
            .iter()
            .map(|write_capture| HeadlessPowerPcMainRamWriteCaptureLaunchCaptureArtifact {
                step_index: write_capture.step_index,
                address_hex: format_hex_u32(write_capture.address),
                byte_width: write_capture.byte_width,
                value_hex: format_hex_u32_with_byte_width(write_capture.value, write_capture.byte_width),
            })
            .collect(),
    }
}

fn maybe_write_launch_capture_json_artifact(
    launch_capture_json_file_path: Option<&str>,
    launch_capture_artifact: &HeadlessGcWiiMainDolLaunchCaptureArtifact,
) -> Result<String, DolrusError> {
    let Some(launch_capture_json_file_path) = launch_capture_json_file_path else {
        return Ok(String::new());
    };

    let launch_capture_output_path = Path::new(launch_capture_json_file_path);
    if let Some(parent_directory) = launch_capture_output_path.parent()
        && !parent_directory.as_os_str().is_empty()
    {
        fs::create_dir_all(parent_directory).map_err(|error| {
            DolrusError::new(format!(
                "app-headless could not create GC/Wii launch capture directory '{}': {error}",
                parent_directory.display()
            ))
        })?;
    }

    let launch_capture_json = serde_json::to_string_pretty(launch_capture_artifact)
        .map_err(|error| DolrusError::new(format!("app-headless could not serialize GC/Wii launch capture JSON: {error}")))?;
    fs::write(launch_capture_output_path, launch_capture_json).map_err(|error| {
        DolrusError::new(format!(
            "app-headless could not write GC/Wii launch capture JSON file '{}': {error}",
            launch_capture_json_file_path
        ))
    })?;

    Ok(format!("\nlaunch-capture-output path={} format=json", launch_capture_output_path.display()))
}

fn format_common_key_indexes(wii_partition_decryption_keys: &WiiPartitionDecryptionKeys) -> String {
    if wii_partition_decryption_keys.common_keys().is_empty() {
        return String::from("none");
    }

    wii_partition_decryption_keys
        .common_keys()
        .iter()
        .map(|common_key| common_key.index().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn format_disc_format(disc_format: DiscFormat) -> &'static str {
    match disc_format {
        DiscFormat::GameCubeOpticalDisc => "GameCubeOpticalDisc",
        DiscFormat::WiiOpticalDisc => "WiiOpticalDisc",
    }
}

fn format_stop_reason(run_outcome: PowerPcInterpreterRunOutcome) -> String {
    match run_outcome.stop_reason() {
        InterpreterStopReason::BudgetExhausted => String::from("budget-exhausted"),
        InterpreterStopReason::WaitingForInterrupt { privilege_level } => {
            format!("waiting-for-interrupt({})", format!("{privilege_level:?}").to_ascii_lowercase())
        }
    }
}

fn format_instruction_trace_output(
    console_name: &str,
    requested_trace_instruction_count: u64,
    trace_lines: &[HeadlessPowerPcInstructionTraceLine],
) -> String {
    if requested_trace_instruction_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} instruction-trace requested={} captured={}",
        requested_trace_instruction_count,
        trace_lines.len()
    );

    for trace_line in trace_lines {
        formatted_output.push_str(&format!(
            "\n{console_name} instruction-trace step={} pc={} instruction={} next-pc={} lr={}",
            trace_line.step_index,
            format_hex_u32(trace_line.program_counter),
            format_hex_u32(trace_line.instruction_word),
            format_hex_u32(trace_line.next_program_counter),
            format_hex_u32(trace_line.link_register),
        ));
    }

    formatted_output
}

fn format_main_ram_read_capture_output(
    console_name: &str,
    requested_read_capture_count: u64,
    main_ram_read_captures: &[HeadlessPowerPcMainRamReadCaptureLine],
) -> String {
    if requested_read_capture_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} main-ram-read-capture requested={} captured={}",
        requested_read_capture_count,
        main_ram_read_captures.len()
    );

    for read_capture in main_ram_read_captures {
        formatted_output.push_str(&format!(
            "\n{console_name} main-ram-read step={} address={} width-bytes={} value={}",
            read_capture.step_index,
            format_hex_u32(read_capture.address),
            read_capture.byte_width,
            format_hex_u32_with_byte_width(read_capture.value, read_capture.byte_width),
        ));
    }

    formatted_output
}

fn format_main_ram_write_capture_output(
    console_name: &str,
    requested_write_capture_count: u64,
    main_ram_write_captures: &[HeadlessPowerPcMainRamWriteCaptureLine],
) -> String {
    if requested_write_capture_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} main-ram-write-capture requested={} captured={}",
        requested_write_capture_count,
        main_ram_write_captures.len()
    );

    for write_capture in main_ram_write_captures {
        formatted_output.push_str(&format!(
            "\n{console_name} main-ram-write step={} address={} width-bytes={} value={}",
            write_capture.step_index,
            format_hex_u32(write_capture.address),
            write_capture.byte_width,
            format_hex_u32_with_byte_width(write_capture.value, write_capture.byte_width),
        ));
    }

    formatted_output
}

fn format_capture_address_range(capture_address_range: Option<PowerPcMainRamCaptureAddressRange>) -> String {
    match capture_address_range {
        Some(capture_address_range) => format!(
            "[{}, {})",
            format_hex_u32(capture_address_range.start_address()),
            format_hex_u32(capture_address_range.end_address_exclusive()),
        ),
        None => String::from("none"),
    }
}

fn format_hex_u32(value: u32) -> String {
    format!("0x{value:08X}")
}

fn format_hex_u32_with_byte_width(
    value: u32,
    byte_width: u8,
) -> String {
    match byte_width {
        1 => format!("0x{value:02X}"),
        2 => format!("0x{value:04X}"),
        _ => format_hex_u32(value),
    }
}

fn format_hex_u64(value: u64) -> String {
    format!("0x{value:08X}")
}

fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests;
