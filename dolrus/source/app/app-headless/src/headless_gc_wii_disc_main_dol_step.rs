use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::VirtualPath;
use emulation_common_disc::{DiscFormat, DiscHeader};
use emulation_gamecube_loader::{GameCubeBootPath, GameCubeProgramLoadRequest, GameCubeProgramLoader};
use emulation_gamecube_machine::GameCubeMachine;
use emulation_powerpc_interpreter::{InterpreterStopReason, PowerPcInterpreterRunOutcome};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};
use emulation_wii_machine::WiiMachine;

const DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT: u64 = 0x100;
const DEFAULT_MAIN_DOL_INSTRUCTION_COUNT: u64 = 1;
const DEFAULT_MAIN_DOL_TRACE_INSTRUCTION_COUNT: u64 = 0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscMainDolStepRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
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
struct HeadlessPowerPcExecutionTraceCapture {
    run_outcome: PowerPcInterpreterRunOutcome,
    trace_lines: Vec<HeadlessPowerPcInstructionTraceLine>,
}

impl HeadlessPowerPcExecutionTraceCapture {
    fn new(
        run_outcome: PowerPcInterpreterRunOutcome,
        trace_lines: Vec<HeadlessPowerPcInstructionTraceLine>,
    ) -> Self {
        Self { run_outcome, trace_lines }
    }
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
    let trace_capture = trace_powerpc_main_dol_execution(
        &mut machine,
        &mut execution_state,
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        GameCubeMachine::read_gekko_instruction_word_from_main_ram,
        GameCubeMachine::execute_gekko_instructions_from_main_ram,
        |execution_state| execution_state.program_counter(),
        |execution_state| execution_state.link_register(),
    )?;
    let machine_state_register = execution_state.machine_state_register();
    let main_dol_image = load_report.main_dol_image();
    let instruction_trace_output = format_instruction_trace_output("gamecube", step_request.main_dol_trace_instruction_count(), &trace_capture.trace_lines);

    Ok(format!(
        "Dolrus headless GC/Wii disc main-DOL step completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\ngamecube boot={:?} max-apploader-callback-instructions={} main-dol-instructions={} main-dol-trace-instructions={}\ngamecube ipl provided={} path={}\ngamecube main-dol entry={} launch-pc={} executed-instructions={} stop-reason={}{}\ngamecube final pc={} lr={}\ngamecube registers r1={} r2={} r3={} r4={} r6={} r12={}\ngamecube machine-state privilege={} instruction-relocation={} data-relocation={}",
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
        format_yes_no(load_report.ipl_image().is_some()),
        load_report
            .ipl_metadata()
            .map_or("none", |ipl_metadata| ipl_metadata.source_path().as_str()),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_program_counter),
        trace_capture.run_outcome.executed_instruction_count(),
        format_stop_reason(trace_capture.run_outcome),
        instruction_trace_output,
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
    let trace_capture = trace_powerpc_main_dol_execution(
        &mut machine,
        &mut execution_state,
        step_request.main_dol_instruction_count(),
        step_request.main_dol_trace_instruction_count(),
        WiiMachine::read_broadway_instruction_word_from_main_ram,
        WiiMachine::execute_broadway_instructions_from_main_ram,
        |execution_state| execution_state.program_counter(),
        |execution_state| execution_state.link_register(),
    )?;
    let machine_state_register = execution_state.machine_state_register();
    let data_partition_metadata = load_report.data_partition_metadata();
    let title_ticket = data_partition_metadata.partition_ticket();
    let main_dol_image = load_report
        .main_dol_image()
        .ok_or_else(|| DolrusError::new("app-headless expected a typed Wii main DOL image before reporting stepped execution state"))?;
    let instruction_trace_output = format_instruction_trace_output("wii", step_request.main_dol_trace_instruction_count(), &trace_capture.trace_lines);

    Ok(format!(
        "Dolrus headless GC/Wii disc main-DOL step completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={}\nwii boot={:?} max-apploader-callback-instructions={} main-dol-instructions={} main-dol-trace-instructions={}\nwii decrypted-data available={} common-key-indexes={}\nwii data-partition group={} index={} partition-offset={} title-id={} common-key-index={}\nwii main-dol entry={} launch-pc={} executed-instructions={} stop-reason={}{}\nwii final pc={} lr={}\nwii registers r1={} r3={} r4={} r6={} r12={}\nwii machine-state privilege={} instruction-relocation={} data-relocation={}",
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
        format_yes_no(load_report.decrypted_partition_boot_metadata().is_some()),
        format_common_key_indexes(step_request.wii_partition_decryption_keys()),
        data_partition_metadata.partition_group_index(),
        data_partition_metadata.partition_index_within_group(),
        format_hex_u64(data_partition_metadata.partition_offset_bytes()),
        format_hex_u64(title_ticket.title_id()),
        title_ticket.common_key_index(),
        format_hex_u32(main_dol_image.entry_point_address()),
        format_hex_u32(launch_program_counter),
        trace_capture.run_outcome.executed_instruction_count(),
        format_stop_reason(trace_capture.run_outcome),
        instruction_trace_output,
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
    ))
}

fn read_binary_file(
    file_path: &str,
    file_description: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(Path::new(file_path)).map_err(|error| DolrusError::new(format!("app-headless could not read {file_description} '{file_path}': {error}")))
}

fn trace_powerpc_main_dol_execution<Machine, ExecutionState, ReadInstructionWord, ExecuteInstructions, ReadProgramCounter, ReadLinkRegister>(
    machine: &mut Machine,
    execution_state: &mut ExecutionState,
    maximum_instruction_count: u64,
    trace_instruction_count: u64,
    read_instruction_word: ReadInstructionWord,
    execute_instructions: ExecuteInstructions,
    read_program_counter: ReadProgramCounter,
    read_link_register: ReadLinkRegister,
) -> Result<HeadlessPowerPcExecutionTraceCapture, DolrusError>
where
    ReadInstructionWord: Fn(&Machine, u32) -> Result<u32, DolrusError>,
    ExecuteInstructions: Fn(&mut Machine, &mut ExecutionState, u64) -> Result<PowerPcInterpreterRunOutcome, DolrusError>,
    ReadProgramCounter: Fn(&ExecutionState) -> u32,
    ReadLinkRegister: Fn(&ExecutionState) -> u32,
{
    let mut trace_lines = Vec::new();
    let mut executed_instruction_count = 0;
    let mut final_stop_reason = InterpreterStopReason::BudgetExhausted;
    let trace_budget = maximum_instruction_count.min(trace_instruction_count);

    for trace_step_index in 0..trace_budget {
        let program_counter = read_program_counter(execution_state);
        let instruction_word = read_instruction_word(machine, program_counter)?;
        let step_outcome = execute_instructions(machine, execution_state, 1)?;

        executed_instruction_count += step_outcome.executed_instruction_count();
        final_stop_reason = step_outcome.stop_reason();
        trace_lines.push(HeadlessPowerPcInstructionTraceLine::new(
            trace_step_index,
            program_counter,
            instruction_word,
            read_program_counter(execution_state),
            read_link_register(execution_state),
        ));

        if step_outcome.executed_instruction_count() == 0 || step_outcome.stop_reason() != InterpreterStopReason::BudgetExhausted {
            return Ok(HeadlessPowerPcExecutionTraceCapture::new(
                PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
                trace_lines,
            ));
        }
    }

    let remaining_instruction_count = maximum_instruction_count.saturating_sub(executed_instruction_count);
    if remaining_instruction_count > 0 {
        let remaining_outcome = execute_instructions(machine, execution_state, remaining_instruction_count)?;
        executed_instruction_count += remaining_outcome.executed_instruction_count();
        final_stop_reason = remaining_outcome.stop_reason();
    }

    Ok(HeadlessPowerPcExecutionTraceCapture::new(
        PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
        trace_lines,
    ))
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

fn format_hex_u32(value: u32) -> String {
    format!("0x{value:08X}")
}

fn format_hex_u64(value: u64) -> String {
    format!("0x{value:08X}")
}

fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests;
