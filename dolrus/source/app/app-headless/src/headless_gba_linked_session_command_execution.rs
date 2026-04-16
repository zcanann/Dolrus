use common_errors::DolrusError;
use std::path::{Path, PathBuf};

use crate::headless_app_command::HeadlessAppOutputDetail;
use crate::headless_gba_linked_session_bitmap_capture::write_gba_linked_session_frame_grid_bitmap;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_html_viewer::write_gba_linked_session_html_viewer;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_media_timeline_validation::validate_configured_media_timeline;
use crate::headless_gba_linked_session_output_formatter::format_gba_linked_session_run_output;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionRunConfiguration, run_gba_linked_session_on_emulation_thread_with_execution_diagnostics_enabled,
    run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled,
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_execution_diagnostics_enabled,
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled,
};

pub(crate) fn run_gba_linked_session_command<HtmlViewerOpener>(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    working_directory: &Path,
    html_viewer_opener: HtmlViewerOpener,
    html_viewer_output_file_path: Option<&str>,
    open_html_viewer_after_render: bool,
    bitmap_output_file_path: Option<&str>,
) -> Result<Option<String>, DolrusError>
where
    HtmlViewerOpener: Fn(&Path, &Path) -> Result<PathBuf, DolrusError> + Copy,
{
    let run_mode = configuration.run_mode();
    let execution_diagnostics_enabled = output_detail.includes_detail_lines();
    let program_update_script = program_update_files.load_program_update_script(configuration.machine_count())?;
    let owned_program_load_requests = program_load_files.load_program_request_slots(configuration.machine_count())?;
    validate_configured_media_timeline(
        configuration.elapsed_cycles_per_step(),
        configuration.machine_count(),
        &owned_program_load_requests,
        &program_update_script,
        cartridge_save_writeback_files,
        cartridge_save_writeback_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )?;
    let has_input_or_joybus_scripts = input_script.has_pressed_keys_steps()
        || joybus_mode_script.has_joybus_mode_steps()
        || joybus_host_transfer_script.has_joybus_host_transfer_steps()
        || joybus_packet_script.has_joybus_packet_steps();
    let has_program_update_steps = program_update_script.has_program_update_steps();
    let has_step_writeback_steps = cartridge_save_writeback_script.has_writeback_steps();
    let run_outcome = if program_load_files.has_program_load_files() {
        if joybus_bootstrap.has_bootstrap_targets() || has_input_or_joybus_scripts || has_program_update_steps || has_step_writeback_steps {
            run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
                configuration,
                owned_program_load_requests.clone(),
                program_update_script.clone(),
                cartridge_save_writeback_script.clone(),
                input_script.clone(),
                joybus_bootstrap.clone(),
                joybus_mode_script.clone(),
                joybus_host_transfer_script.clone(),
                joybus_packet_script.clone(),
                execution_diagnostics_enabled,
            )?
        } else {
            run_gba_linked_session_program_load_requests_on_emulation_thread_with_execution_diagnostics_enabled(
                configuration,
                owned_program_load_requests.clone(),
                execution_diagnostics_enabled,
            )?
        }
    } else if joybus_bootstrap.has_bootstrap_targets() {
        run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
            configuration,
            owned_program_load_requests,
            program_update_script.clone(),
            cartridge_save_writeback_script.clone(),
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_mode_script.clone(),
            joybus_host_transfer_script.clone(),
            joybus_packet_script.clone(),
            execution_diagnostics_enabled,
        )?
    } else if has_input_or_joybus_scripts || has_program_update_steps || has_step_writeback_steps {
        run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
            configuration,
            program_update_script,
            cartridge_save_writeback_script.clone(),
            input_script.clone(),
            joybus_bootstrap.clone(),
            joybus_mode_script.clone(),
            joybus_host_transfer_script.clone(),
            joybus_packet_script.clone(),
            execution_diagnostics_enabled,
        )?
    } else {
        run_gba_linked_session_on_emulation_thread_with_execution_diagnostics_enabled(configuration, execution_diagnostics_enabled)?
    };

    let mut writeback_reports = cartridge_save_writeback_script.write_reports_from_run_outcome(&run_outcome)?;
    writeback_reports.extend(cartridge_save_writeback_files.write_reports_from_run_outcome(&run_outcome)?);
    if open_html_viewer_after_render && html_viewer_output_file_path.is_none() {
        return Err(DolrusError::new(
            "app-headless expected --render-html-file PATH when --open-html-viewer was configured",
        ));
    }

    let mut opened_html_viewer_file_path = None;
    if let Some(html_viewer_output_file_path) = html_viewer_output_file_path {
        let html_viewer_output_path = Path::new(html_viewer_output_file_path);
        write_gba_linked_session_html_viewer(html_viewer_output_path, &run_outcome, &writeback_reports)?;
        if open_html_viewer_after_render {
            opened_html_viewer_file_path = Some(html_viewer_opener(working_directory, html_viewer_output_path)?);
        }
    }
    if let Some(bitmap_output_file_path) = bitmap_output_file_path {
        write_gba_linked_session_frame_grid_bitmap(Path::new(bitmap_output_file_path), &run_outcome)?;
    }

    let mut formatted_output = format_gba_linked_session_run_output(run_mode, output_detail, &run_outcome, &writeback_reports);

    if let Some(html_viewer_output_file_path) = html_viewer_output_file_path {
        formatted_output.push('\n');
        formatted_output.push_str(&format!("html-viewer-output path={html_viewer_output_file_path}"));
    }
    if let Some(opened_html_viewer_file_path) = opened_html_viewer_file_path {
        formatted_output.push('\n');
        formatted_output.push_str(&format!("html-viewer-opened path={}", opened_html_viewer_file_path.display()));
    }
    if let Some(bitmap_output_file_path) = bitmap_output_file_path {
        formatted_output.push('\n');
        formatted_output.push_str(&format!("bitmap-output path={bitmap_output_file_path}"));
    }

    Ok(Some(formatted_output))
}
