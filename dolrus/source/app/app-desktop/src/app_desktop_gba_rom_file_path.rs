use std::path::{Path, PathBuf};

use common_errors::DolrusError;

pub fn resolve_direct_gba_rom_file_path(
    working_directory: &Path,
    rom_file_path: &Path,
    missing_file_error_context: &str,
) -> Result<PathBuf, DolrusError> {
    let resolved_rom_file_path = if rom_file_path.is_absolute() {
        rom_file_path.to_path_buf()
    } else {
        working_directory.join(rom_file_path)
    };

    if !resolved_rom_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "app-desktop could not open the direct GBA ROM file '{}'{} because it does not exist",
            resolved_rom_file_path.display(),
            missing_file_error_context,
        )));
    }

    Ok(resolved_rom_file_path)
}
