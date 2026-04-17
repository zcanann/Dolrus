use common_errors::DolrusError;

use super::{
    HeadlessAppCommand, HeadlessAppOutputDetail, build_gba_linked_session_artifact_command, build_gba_linked_session_bitmap_command,
    build_gba_linked_session_command, build_gba_linked_session_html_command,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

#[derive(Default)]
pub(super) struct GbaLinkedRenderOutputs {
    pub(super) html_viewer_output_file_path: Option<String>,
    pub(super) open_html_viewer_after_render: bool,
    pub(super) bitmap_output_file_path: Option<String>,
}

pub(super) fn build_gba_linked_command_with_outputs(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    render_outputs: GbaLinkedRenderOutputs,
) -> Result<HeadlessAppCommand, DolrusError> {
    reject_missing_html_viewer_render_request(
        render_outputs.html_viewer_output_file_path.as_deref(),
        render_outputs.open_html_viewer_after_render,
    )?;

    Ok(match (render_outputs.html_viewer_output_file_path, render_outputs.bitmap_output_file_path) {
        (Some(html_viewer_output_file_path), Some(bitmap_output_file_path)) => build_gba_linked_session_artifact_command(
            configuration,
            output_detail,
            program_load_files,
            program_update_files,
            cartridge_save_writeback_files,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
            html_viewer_output_file_path,
            render_outputs.open_html_viewer_after_render,
            bitmap_output_file_path,
        ),
        (Some(html_viewer_output_file_path), None) => build_gba_linked_session_html_command(
            configuration,
            output_detail,
            program_load_files,
            program_update_files,
            cartridge_save_writeback_files,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
            html_viewer_output_file_path,
            render_outputs.open_html_viewer_after_render,
        ),
        (None, Some(bitmap_output_file_path)) => build_gba_linked_session_bitmap_command(
            configuration,
            output_detail,
            program_load_files,
            program_update_files,
            cartridge_save_writeback_files,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
            bitmap_output_file_path,
        ),
        (None, None) => build_gba_linked_session_command(
            configuration,
            output_detail,
            program_load_files,
            program_update_files,
            cartridge_save_writeback_files,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        ),
    })
}

pub(super) fn build_gba_linked_command_with_default_scripts(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    output_detail: HeadlessAppOutputDetail,
    program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    render_outputs: GbaLinkedRenderOutputs,
) -> Result<HeadlessAppCommand, DolrusError> {
    build_gba_linked_command_with_outputs(
        configuration,
        output_detail,
        program_load_files,
        HeadlessGbaLinkedSessionProgramUpdateFiles::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        HeadlessGbaLinkedSessionInputScript::default(),
        joybus_bootstrap,
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        render_outputs,
    )
}

pub(super) fn parse_step_enabled_state(
    enabled_numeric: u8,
    flag: &str,
) -> Result<bool, DolrusError> {
    match enabled_numeric {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(DolrusError::new(format!(
            "app-headless expected {flag} to use 0 or 1 for the enabled state, but received {enabled_numeric}"
        ))),
    }
}

pub(super) fn reject_conflicting_frame_target_flag(
    existing_flag: Option<&str>,
    new_flag: &str,
) -> Result<(), DolrusError> {
    match existing_flag {
        Some(existing_flag) if existing_flag != new_flag => Err(DolrusError::new(
            "app-headless expected at most one of --completed-frame-publications or --visible-frame-publications for the same run",
        )),
        _ => Ok(()),
    }
}

pub(super) fn reject_conflicting_output_detail_flag(
    existing_flag: Option<&str>,
    new_flag: &str,
) -> Result<(), DolrusError> {
    match existing_flag {
        Some(existing_flag) if existing_flag != new_flag => Err(DolrusError::new(
            "app-headless expected at most one of --diagnostic-report or --detailed-report for the same run",
        )),
        _ => Ok(()),
    }
}

fn reject_missing_html_viewer_render_request(
    html_viewer_output_file_path: Option<&str>,
    open_html_viewer_after_render: bool,
) -> Result<(), DolrusError> {
    if open_html_viewer_after_render && html_viewer_output_file_path.is_none() {
        return Err(DolrusError::new(
            "app-headless expected --render-html-file PATH when --open-html-viewer was configured",
        ));
    }

    Ok(())
}
