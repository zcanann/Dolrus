use std::path::Path;

use app_gba_game_library::{derive_game_library_gba_save_output_file_path_from_rom_path, resolve_game_library_gba_save_file_path_from_rom_path};
use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;
use crate::headless_gba_linked_session_program_update_files::HeadlessGbaLinkedSessionProgramUpdateFiles;

pub(super) fn resolve_pending_game_library_gba_save_flags(
    working_directory: &Path,
    mut program_load_files: HeadlessGbaLinkedSessionProgramLoadFiles,
    pending_game_library_gba_save_console_indices: &[usize],
) -> Result<HeadlessGbaLinkedSessionProgramLoadFiles, DolrusError> {
    for console_index in pending_game_library_gba_save_console_indices {
        let cartridge_rom_file_path = program_load_files
            .cartridge_rom_file_path_for_console(*console_index)
            .map(str::to_owned)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before --game-library-gba-save could derive the repo game-library cartridge save path"
                ))
            })?;
        let cartridge_save_file_path =
            resolve_game_library_gba_save_file_path_from_rom_path(working_directory, *console_index, &cartridge_rom_file_path, "--game-library-gba-save")?;
        program_load_files = program_load_files.with_cartridge_save_file_path(*console_index, cartridge_save_file_path)?;
    }

    Ok(program_load_files)
}

pub(super) fn resolve_pending_game_library_gba_save_output_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    mut cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    pending_game_library_gba_save_output_console_indices: &[usize],
) -> Result<HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles, DolrusError> {
    for console_index in pending_game_library_gba_save_output_console_indices {
        let final_cartridge_rom_file_path = program_update_files
            .final_cartridge_rom_file_path_for_console(*console_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before --game-library-gba-save-output could derive the repo game-library cartridge save output path"
                ))
            })?;
        let cartridge_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            working_directory,
            *console_index,
            &final_cartridge_rom_file_path,
            "--game-library-gba-save-output",
        )?;
        cartridge_save_writeback_files =
            cartridge_save_writeback_files.with_cartridge_save_output_file_path(*console_index, cartridge_save_output_file_path)?;
    }

    Ok(cartridge_save_writeback_files)
}

pub(super) fn resolve_default_game_library_gba_save_writeback_files(
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    mut cartridge_save_writeback_files: HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    pending_game_library_gba_save_console_indices: &[usize],
) -> Result<HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles, DolrusError> {
    for console_index in pending_game_library_gba_save_console_indices {
        if cartridge_save_writeback_files
            .output_file_path_for_console(*console_index)
            .is_some()
        {
            continue;
        }
        if cartridge_save_writeback_script.has_writeback_step_for_console(*console_index) {
            continue;
        }

        let Some(initial_cartridge_rom_file_path) = program_load_files.cartridge_rom_file_path_for_console(*console_index) else {
            return Err(DolrusError::new(format!(
                "app-headless expected a cartridge ROM file for GBA console {console_index} before --game-library-gba-save could default the cartridge save writeback path"
            )));
        };
        let final_cartridge_rom_file_path = program_update_files.final_cartridge_rom_file_path_for_console(*console_index, program_load_files);
        if final_cartridge_rom_file_path.as_deref() != Some(initial_cartridge_rom_file_path) {
            continue;
        }

        let cartridge_save_file_path = program_load_files
            .cartridge_save_file_path_for_console(*console_index)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge save file for GBA console {console_index} after --game-library-gba-save resolved the repo game-library cartridge save path before defaulting the cartridge save writeback path"
                ))
            })?;
        cartridge_save_writeback_files = cartridge_save_writeback_files.with_cartridge_save_output_file_path(*console_index, cartridge_save_file_path)?;
    }

    Ok(cartridge_save_writeback_files)
}

pub(super) fn resolve_pending_game_library_gba_save_step_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    mut program_update_files: HeadlessGbaLinkedSessionProgramUpdateFiles,
    pending_game_library_gba_save_steps: &[(usize, usize)],
) -> Result<HeadlessGbaLinkedSessionProgramUpdateFiles, DolrusError> {
    for (console_index, session_step_index) in pending_game_library_gba_save_steps {
        let cartridge_rom_file_path = program_update_files
            .cartridge_rom_file_path_for_console_at_session_step(*console_index, *session_step_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before or at session step {session_step_index} before --game-library-gba-save-step could derive the repo game-library cartridge save path"
                ))
            })?;
        let cartridge_save_file_path =
            resolve_game_library_gba_save_file_path_from_rom_path(working_directory, *console_index, &cartridge_rom_file_path, "--game-library-gba-save-step")?;
        program_update_files = program_update_files.with_cartridge_save_file_path_step(*console_index, *session_step_index, cartridge_save_file_path)?;
    }

    Ok(program_update_files)
}

pub(super) fn resolve_pending_game_library_gba_save_output_step_flags(
    working_directory: &Path,
    program_load_files: &HeadlessGbaLinkedSessionProgramLoadFiles,
    program_update_files: &HeadlessGbaLinkedSessionProgramUpdateFiles,
    mut cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    pending_game_library_gba_save_output_steps: &[(usize, usize)],
) -> Result<HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, DolrusError> {
    for (console_index, session_step_index) in pending_game_library_gba_save_output_steps {
        let cartridge_rom_file_path = program_update_files
            .cartridge_rom_file_path_for_console_before_session_step(*console_index, *session_step_index, program_load_files)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected a cartridge ROM file for GBA console {console_index} before session step {session_step_index} before --game-library-gba-save-output-step could derive the repo game-library cartridge save output path"
                ))
            })?;
        let cartridge_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            working_directory,
            *console_index,
            &cartridge_rom_file_path,
            "--game-library-gba-save-output-step",
        )?;
        cartridge_save_writeback_script = cartridge_save_writeback_script.with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(
            *console_index,
            *session_step_index,
            cartridge_save_output_file_path,
        ))?;
    }

    Ok(cartridge_save_writeback_script)
}
