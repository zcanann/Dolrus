use std::fs;
use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use emulation_gba_loader::{GbaCartridgeHardwareFeature, GbaProgramLoadRequest, GbaProgramLoader};

const CALLER_LABEL_HEADLESS: &str = "app-headless";
const CALLER_LABEL_GAME_LIBRARY: &str = "app-gba-game-library";
const GAME_LIBRARY_DIRECTORY_NAME: &str = "game_library";
const GBA_GAME_LIBRARY_DIRECTORY_NAME: &str = "gba";
const GBA_BIOS_FILE_NAME: &str = "gba_bios.bin";
const GBA_CARTRIDGE_SAVE_FILE_EXTENSION: &str = "sav";
const GBA_ROM_FILE_EXTENSIONS: [&str; 3] = ["gba", "agb", "bin"];
const MAX_AMBIGUOUS_MATCH_NAMES: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaGameLibraryRomEntry {
    pub cartridge_rom_file_name: String,
    pub cartridge_rom_query: String,
    pub cartridge_rom_file_path: PathBuf,
    pub cartridge_save_file_path: PathBuf,
    pub cartridge_save_file_exists: bool,
    pub inspection: Option<GbaGameLibraryRomInspection>,
    pub inspection_error_message: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaGameLibraryRomInspection {
    header_title: String,
    game_code: String,
    maker_code: String,
    header_checksum_valid: bool,
    detected_save_type: Option<String>,
    provisioned_save_type: Option<String>,
    detected_rtc_backed_gpio: bool,
    provisioned_rtc_backed_gpio: bool,
    provisioned_e_reader: bool,
    provisioned_light_sensor: bool,
    provisioned_gyro_sensor: bool,
    provisioned_rumble: bool,
    provisioned_tilt_sensor: bool,
    required_hardware_features: Vec<String>,
    pristine_rom_byte_count: usize,
    visible_rom_byte_count: usize,
}

impl GbaGameLibraryRomInspection {
    pub fn header_title(&self) -> &str {
        &self.header_title
    }

    pub fn game_code(&self) -> &str {
        &self.game_code
    }

    pub fn maker_code(&self) -> &str {
        &self.maker_code
    }

    pub const fn header_checksum_valid(&self) -> bool {
        self.header_checksum_valid
    }

    pub fn detected_save_type(&self) -> Option<&str> {
        self.detected_save_type.as_deref()
    }

    pub fn provisioned_save_type(&self) -> Option<&str> {
        self.provisioned_save_type.as_deref()
    }

    pub const fn detected_rtc_backed_gpio(&self) -> bool {
        self.detected_rtc_backed_gpio
    }

    pub const fn provisioned_rtc_backed_gpio(&self) -> bool {
        self.provisioned_rtc_backed_gpio
    }

    pub const fn provisioned_e_reader(&self) -> bool {
        self.provisioned_e_reader
    }

    pub const fn provisioned_light_sensor(&self) -> bool {
        self.provisioned_light_sensor
    }

    pub const fn provisioned_gyro_sensor(&self) -> bool {
        self.provisioned_gyro_sensor
    }

    pub const fn provisioned_rumble(&self) -> bool {
        self.provisioned_rumble
    }

    pub const fn provisioned_tilt_sensor(&self) -> bool {
        self.provisioned_tilt_sensor
    }

    pub fn required_hardware_features(&self) -> &[String] {
        &self.required_hardware_features
    }

    pub const fn pristine_rom_byte_count(&self) -> usize {
        self.pristine_rom_byte_count
    }

    pub const fn visible_rom_byte_count(&self) -> usize {
        self.visible_rom_byte_count
    }
}

pub fn resolve_game_library_gba_bios_file_path(
    working_directory: &Path,
    console_index: usize,
    flag: &str,
) -> Result<String, DolrusError> {
    let repository_root = discover_repository_root(working_directory, CALLER_LABEL_HEADLESS, flag)?;
    let bios_file_path = repository_root
        .join(GAME_LIBRARY_DIRECTORY_NAME)
        .join(GBA_BIOS_FILE_NAME);

    if !bios_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_HEADLESS} could not find the repo game-library GBA BIOS for GBA console {console_index} at '{}'",
            bios_file_path.display()
        )));
    }

    Ok(bios_file_path.display().to_string())
}

pub fn resolve_game_library_gba_rom_query(
    working_directory: &Path,
    console_index: usize,
    rom_query: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    resolve_game_library_gba_rom_query_with_context(working_directory, rom_query, flag, &format!("for GBA console {console_index}"))
}

pub fn resolve_game_library_gba_rom_query_without_console(
    working_directory: &Path,
    rom_query: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    resolve_game_library_gba_rom_query_with_context(working_directory, rom_query, flag, "for cartridge inspection")
}

fn resolve_game_library_gba_rom_query_with_context(
    working_directory: &Path,
    rom_query: &str,
    flag: &str,
    query_context: &str,
) -> Result<String, DolrusError> {
    let gba_game_library_directory = resolve_gba_game_library_directory(working_directory, CALLER_LABEL_HEADLESS, flag)?;
    let rom_query = rom_query.trim();
    if rom_query.is_empty() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_HEADLESS} expected a ROM query after {flag} {query_context}"
        )));
    }

    let available_rom_paths = list_game_library_gba_rom_paths(&gba_game_library_directory, CALLER_LABEL_HEADLESS)?;
    let exact_matches = collect_matching_rom_paths(&gba_game_library_directory, &available_rom_paths, rom_query, |candidate, query| {
        candidate == query
    });
    if exact_matches.len() == 1 {
        return Ok(exact_matches[0].display().to_string());
    }
    if exact_matches.len() > 1 {
        return Err(build_ambiguous_game_library_rom_error(
            &gba_game_library_directory,
            rom_query,
            &exact_matches,
            query_context,
        ));
    }

    let substring_matches = collect_matching_rom_paths(&gba_game_library_directory, &available_rom_paths, rom_query, |candidate, query| {
        candidate.contains(query)
    });
    if substring_matches.len() == 1 {
        return Ok(substring_matches[0].display().to_string());
    }
    if substring_matches.is_empty() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_HEADLESS} could not resolve a repo game-library GBA cartridge ROM {query_context} from query '{rom_query}' under '{}'",
            gba_game_library_directory.display(),
        )));
    }

    Err(build_ambiguous_game_library_rom_error(
        &gba_game_library_directory,
        rom_query,
        &substring_matches,
        query_context,
    ))
}

pub fn resolve_game_library_gba_save_file_path_from_rom_path(
    working_directory: &Path,
    console_index: usize,
    cartridge_rom_file_path: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    resolve_game_library_gba_save_file_path_from_rom_path_with_context(
        working_directory,
        cartridge_rom_file_path,
        flag,
        &format!("for GBA console {console_index}"),
    )
}

pub fn resolve_game_library_gba_save_file_path_from_rom_path_without_console(
    working_directory: &Path,
    cartridge_rom_file_path: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    resolve_game_library_gba_save_file_path_from_rom_path_with_context(working_directory, cartridge_rom_file_path, flag, "for cartridge inspection")
}

fn resolve_game_library_gba_save_file_path_from_rom_path_with_context(
    working_directory: &Path,
    cartridge_rom_file_path: &str,
    flag: &str,
    save_context: &str,
) -> Result<String, DolrusError> {
    let save_file_path = derive_game_library_gba_save_file_path_from_rom_path(working_directory, CALLER_LABEL_HEADLESS, 0, cartridge_rom_file_path, flag)?;

    if !save_file_path.is_file() {
        return Err(DolrusError::new(format!(
            "{CALLER_LABEL_HEADLESS} could not find the repo game-library GBA cartridge save {save_context} at '{}' while resolving {flag}",
            save_file_path.display(),
        )));
    }

    Ok(save_file_path.display().to_string())
}

pub fn derive_game_library_gba_save_output_file_path_from_rom_path(
    working_directory: &Path,
    console_index: usize,
    cartridge_rom_file_path: &str,
    flag: &str,
) -> Result<String, DolrusError> {
    Ok(
        derive_game_library_gba_save_file_path_from_rom_path(working_directory, CALLER_LABEL_HEADLESS, console_index, cartridge_rom_file_path, flag)?
            .display()
            .to_string(),
    )
}

pub fn list_game_library_gba_rom_entries(working_directory: &Path) -> Result<Vec<GbaGameLibraryRomEntry>, DolrusError> {
    let gba_game_library_directory =
        resolve_gba_game_library_directory(working_directory, CALLER_LABEL_GAME_LIBRARY, "while listing repo game-library GBA ROMs")?;
    let rom_paths = list_game_library_gba_rom_paths(&gba_game_library_directory, CALLER_LABEL_GAME_LIBRARY)?;

    rom_paths
        .into_iter()
        .map(|cartridge_rom_file_path| {
            let cartridge_rom_file_name = cartridge_rom_file_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "{CALLER_LABEL_GAME_LIBRARY} could not derive a ROM file name from '{}'",
                        cartridge_rom_file_path.display()
                    ))
                })?
                .to_owned();
            let cartridge_rom_query = build_game_library_gba_rom_query(&gba_game_library_directory, &cartridge_rom_file_path)?;
            let cartridge_save_file_path = derive_game_library_gba_save_file_path_from_rom_path(
                working_directory,
                CALLER_LABEL_GAME_LIBRARY,
                0,
                &cartridge_rom_file_path.display().to_string(),
                "while listing repo game-library GBA ROMs",
            )?;
            let cartridge_save_file_exists = cartridge_save_file_path.is_file();
            let (inspection, inspection_error_message) = match inspect_game_library_gba_rom_entry(&cartridge_rom_file_path) {
                Ok(inspection) => (Some(inspection), None),
                Err(error) => (None, Some(error.message().to_owned())),
            };

            Ok(GbaGameLibraryRomEntry {
                cartridge_rom_file_name,
                cartridge_rom_query,
                cartridge_rom_file_path,
                cartridge_save_file_path,
                cartridge_save_file_exists,
                inspection,
                inspection_error_message,
            })
        })
        .collect()
}

pub fn list_game_library_gba_rom_entries_without_inspection(working_directory: &Path) -> Result<Vec<GbaGameLibraryRomEntry>, DolrusError> {
    let gba_game_library_directory =
        resolve_gba_game_library_directory(working_directory, CALLER_LABEL_GAME_LIBRARY, "while listing repo game-library GBA ROMs")?;
    let rom_paths = list_game_library_gba_rom_paths(&gba_game_library_directory, CALLER_LABEL_GAME_LIBRARY)?;

    rom_paths
        .into_iter()
        .map(|cartridge_rom_file_path| {
            let cartridge_rom_file_name = cartridge_rom_file_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "{CALLER_LABEL_GAME_LIBRARY} could not derive a ROM file name from '{}'",
                        cartridge_rom_file_path.display()
                    ))
                })?
                .to_owned();
            let cartridge_rom_query = build_game_library_gba_rom_query(&gba_game_library_directory, &cartridge_rom_file_path)?;
            let cartridge_save_file_path = derive_game_library_gba_save_file_path_from_rom_path(
                working_directory,
                CALLER_LABEL_GAME_LIBRARY,
                0,
                &cartridge_rom_file_path.display().to_string(),
                "while listing repo game-library GBA ROMs",
            )?;

            Ok(GbaGameLibraryRomEntry {
                cartridge_rom_file_name,
                cartridge_rom_query,
                cartridge_rom_file_path,
                cartridge_save_file_exists: cartridge_save_file_path.is_file(),
                cartridge_save_file_path,
                inspection: None,
                inspection_error_message: None,
            })
        })
        .collect()
}

fn inspect_game_library_gba_rom_entry(cartridge_rom_file_path: &Path) -> Result<GbaGameLibraryRomInspection, DolrusError> {
    let cartridge_rom_bytes = fs::read(cartridge_rom_file_path).map_err(|error| {
        DolrusError::new(format!(
            "{CALLER_LABEL_GAME_LIBRARY} could not read GBA ROM '{}' while inspecting repo browse metadata: {error}",
            cartridge_rom_file_path.display()
        ))
    })?;
    let cartridge_metadata = GbaProgramLoader::inspect_cartridge_media(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))?;
    let header = cartridge_metadata.header();

    Ok(GbaGameLibraryRomInspection {
        header_title: header.game_title_text(),
        game_code: header.game_code_text(),
        maker_code: header.maker_code_text(),
        header_checksum_valid: header.has_valid_complement_check(),
        detected_save_type: cartridge_metadata.detected_save_type().map(format_save_type),
        provisioned_save_type: cartridge_metadata.provisioned_save_type().map(format_save_type),
        detected_rtc_backed_gpio: cartridge_metadata.detected_rtc_backed_gpio(),
        provisioned_rtc_backed_gpio: cartridge_metadata.provisioned_rtc_backed_gpio(),
        provisioned_e_reader: cartridge_metadata.provisioned_e_reader(),
        provisioned_light_sensor: cartridge_metadata.provisioned_light_sensor(),
        provisioned_gyro_sensor: cartridge_metadata.provisioned_gyro_sensor(),
        provisioned_rumble: cartridge_metadata.provisioned_rumble(),
        provisioned_tilt_sensor: cartridge_metadata.provisioned_tilt_sensor(),
        required_hardware_features: cartridge_metadata
            .required_hardware_features()
            .iter()
            .copied()
            .map(format_hardware_feature)
            .collect(),
        pristine_rom_byte_count: cartridge_metadata.pristine_rom_byte_count(),
        visible_rom_byte_count: cartridge_metadata.visible_rom_byte_count(),
    })
}

fn format_save_type<T: std::fmt::Debug>(save_type: T) -> String {
    format!("{save_type:?}")
}

fn format_hardware_feature(hardware_feature: GbaCartridgeHardwareFeature) -> String {
    match hardware_feature {
        GbaCartridgeHardwareFeature::EReader => "e-Reader",
        GbaCartridgeHardwareFeature::GyroSensor => "Gyro sensor",
        GbaCartridgeHardwareFeature::LightSensor => "Light sensor",
        GbaCartridgeHardwareFeature::RtcBackedGpio => "RTC-backed GPIO",
        GbaCartridgeHardwareFeature::Rumble => "Rumble",
        GbaCartridgeHardwareFeature::TiltSensor => "Tilt sensor",
    }
    .to_owned()
}

fn discover_repository_root(
    working_directory: &Path,
    caller_label: &str,
    flag: &str,
) -> Result<PathBuf, DolrusError> {
    if let Some(repository_root) =
        discover_repository_root_from_search_roots(std::iter::once(working_directory).chain(current_executable_directory().as_deref()))
    {
        return Ok(repository_root);
    }

    Err(DolrusError::new(format!(
        "{caller_label} could not find the repo root while resolving {flag} from '{}'",
        working_directory.display()
    )))
}

fn current_executable_directory() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|current_executable_path| current_executable_path.parent().map(Path::to_path_buf))
}

fn discover_repository_root_from_search_roots<'path>(search_roots: impl IntoIterator<Item = &'path Path>) -> Option<PathBuf> {
    for search_root in search_roots {
        for candidate_directory in search_root.ancestors() {
            let agents_file_path = candidate_directory.join("AGENTS.md");
            let game_library_directory = candidate_directory.join(GAME_LIBRARY_DIRECTORY_NAME);
            if agents_file_path.is_file() && game_library_directory.is_dir() {
                return Some(candidate_directory.to_path_buf());
            }
        }
    }

    None
}

fn resolve_gba_game_library_directory(
    working_directory: &Path,
    caller_label: &str,
    flag: &str,
) -> Result<PathBuf, DolrusError> {
    let gba_game_library_directory = discover_repository_root(working_directory, caller_label, flag)?
        .join(GAME_LIBRARY_DIRECTORY_NAME)
        .join(GBA_GAME_LIBRARY_DIRECTORY_NAME);

    if !gba_game_library_directory.is_dir() {
        return Err(DolrusError::new(format!(
            "{caller_label} could not find the repo game-library GBA directory at '{}' while resolving {flag}",
            gba_game_library_directory.display()
        )));
    }

    Ok(gba_game_library_directory)
}

fn derive_game_library_gba_save_file_path_from_rom_path(
    working_directory: &Path,
    caller_label: &str,
    console_index: usize,
    cartridge_rom_file_path: &str,
    flag: &str,
) -> Result<PathBuf, DolrusError> {
    let gba_game_library_directory = resolve_gba_game_library_directory(working_directory, caller_label, flag)?;

    let Some(cartridge_rom_file_stem) = Path::new(cartridge_rom_file_path)
        .file_stem()
        .and_then(|file_stem| file_stem.to_str())
    else {
        return Err(DolrusError::new(format!(
            "{caller_label} could not derive the repo game-library GBA cartridge save path for GBA console {console_index} from ROM path '{}' while resolving {flag}",
            cartridge_rom_file_path
        )));
    };

    let cartridge_rom_path = Path::new(cartridge_rom_file_path);
    let save_directory = if cartridge_rom_path.is_absolute() {
        cartridge_rom_path
            .parent()
            .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| gba_game_library_directory.clone())
    } else {
        cartridge_rom_path
            .parent()
            .filter(|parent_directory| !parent_directory.as_os_str().is_empty())
            .map(|parent_directory| gba_game_library_directory.join(parent_directory))
            .unwrap_or_else(|| gba_game_library_directory.clone())
    };

    Ok(save_directory.join(format!("{cartridge_rom_file_stem}.{GBA_CARTRIDGE_SAVE_FILE_EXTENSION}")))
}

fn list_game_library_gba_rom_paths(
    gba_game_library_directory: &Path,
    caller_label: &str,
) -> Result<Vec<PathBuf>, DolrusError> {
    let mut rom_paths = Vec::new();
    collect_game_library_gba_rom_paths(gba_game_library_directory, caller_label, &mut rom_paths)?;
    rom_paths.sort();
    Ok(rom_paths)
}

fn collect_game_library_gba_rom_paths(
    directory_path: &Path,
    caller_label: &str,
    rom_paths: &mut Vec<PathBuf>,
) -> Result<(), DolrusError> {
    let mut directory_entries = fs::read_dir(directory_path)
        .map_err(|error| {
            DolrusError::new(format!(
                "{caller_label} could not read the repo game-library GBA directory '{}': {error}",
                directory_path.display()
            ))
        })?
        .filter_map(|directory_entry_result| directory_entry_result.ok())
        .collect::<Vec<_>>();

    directory_entries.sort_by_key(|directory_entry| directory_entry.file_name());

    for directory_entry in directory_entries {
        let entry_path = directory_entry.path();
        if entry_path.is_dir() {
            collect_game_library_gba_rom_paths(&entry_path, caller_label, rom_paths)?;
            continue;
        }

        if has_supported_gba_rom_file_extension(&entry_path) {
            rom_paths.push(entry_path);
        }
    }

    Ok(())
}

fn has_supported_gba_rom_file_extension(file_path: &Path) -> bool {
    file_path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            GBA_ROM_FILE_EXTENSIONS
                .iter()
                .any(|supported_extension| extension.eq_ignore_ascii_case(supported_extension))
        })
}

fn collect_matching_rom_paths<Matcher>(
    gba_game_library_directory: &Path,
    available_rom_paths: &[PathBuf],
    query: &str,
    matcher: Matcher,
) -> Vec<PathBuf>
where
    Matcher: Fn(&str, &str) -> bool,
{
    let normalized_query = normalize_game_library_rom_query_for_matching(query);

    available_rom_paths
        .iter()
        .filter_map(|rom_path| {
            let rom_file_name = normalize_game_library_rom_query_for_matching(rom_path.file_name()?.to_str()?);
            let relative_rom_query =
                normalize_game_library_rom_query_for_matching(&build_game_library_gba_rom_query(gba_game_library_directory, rom_path).ok()?);
            (matcher(&rom_file_name, &normalized_query) || matcher(&relative_rom_query, &normalized_query)).then_some(rom_path.clone())
        })
        .collect()
}

fn build_game_library_gba_rom_query(
    gba_game_library_directory: &Path,
    cartridge_rom_file_path: &Path,
) -> Result<String, DolrusError> {
    let relative_rom_path = cartridge_rom_file_path
        .strip_prefix(gba_game_library_directory)
        .map_err(|_| {
            DolrusError::new(format!(
                "{CALLER_LABEL_GAME_LIBRARY} could not derive a repo-relative GBA ROM query for '{}'",
                cartridge_rom_file_path.display()
            ))
        })?;

    Ok(relative_rom_path.to_string_lossy().replace('\\', "/"))
}

fn normalize_game_library_rom_query_for_matching(query: &str) -> String {
    query.trim().replace('\\', "/").to_ascii_lowercase()
}

fn build_ambiguous_game_library_rom_error(
    gba_game_library_directory: &Path,
    rom_query: &str,
    matching_rom_paths: &[PathBuf],
    query_context: &str,
) -> DolrusError {
    let matching_names = matching_rom_paths
        .iter()
        .take(MAX_AMBIGUOUS_MATCH_NAMES)
        .map(|rom_path| format_matching_rom_path_for_error(gba_game_library_directory, rom_path))
        .collect::<Vec<_>>();
    let remaining_match_count = matching_rom_paths
        .len()
        .saturating_sub(MAX_AMBIGUOUS_MATCH_NAMES);
    let remaining_match_suffix = if remaining_match_count == 0 {
        String::new()
    } else {
        format!(" and {remaining_match_count} more")
    };

    DolrusError::new(format!(
        "{CALLER_LABEL_HEADLESS} found multiple repo game-library GBA cartridge ROM matches {query_context} from query '{rom_query}': {}{}",
        matching_names.join(", "),
        remaining_match_suffix
    ))
}

fn format_matching_rom_path_for_error(
    gba_game_library_directory: &Path,
    rom_path: &Path,
) -> String {
    let relative_rom_path = rom_path
        .strip_prefix(gba_game_library_directory)
        .unwrap_or(rom_path);

    format!("'{}'", relative_rom_path.display())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        derive_game_library_gba_save_output_file_path_from_rom_path, discover_repository_root_from_search_roots, list_game_library_gba_rom_entries,
        list_game_library_gba_rom_entries_without_inspection, resolve_game_library_gba_bios_file_path, resolve_game_library_gba_rom_query,
        resolve_game_library_gba_rom_query_without_console, resolve_game_library_gba_save_file_path_from_rom_path,
        resolve_game_library_gba_save_file_path_from_rom_path_without_console,
    };

    #[test]
    fn resolves_repo_game_library_gba_bios_from_a_nested_working_directory() {
        let temporary_repository_root = create_temporary_repository_layout("bios-resolution");
        let nested_working_directory = temporary_repository_root.join("dolrus").join("source");

        let bios_file_path = resolve_game_library_gba_bios_file_path(&nested_working_directory, 0, "--game-library-gba-bios").unwrap();

        assert_eq!(
            bios_file_path,
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin")
                .display()
                .to_string()
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_unique_repo_game_library_gba_rom_queries_from_a_nested_working_directory() {
        let temporary_repository_root = create_temporary_repository_layout("rom-resolution");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let unique_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let other_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");

        fs::write(&unique_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&other_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let rom_file_path = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "golden", "--game-library-gba-rom").unwrap();

        assert_eq!(rom_file_path, unique_rom_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn rejects_ambiguous_repo_game_library_gba_rom_queries() {
        let temporary_repository_root = create_temporary_repository_layout("rom-ambiguous");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");

        fs::write(
            gba_game_library_directory.join("Boktai - The Sun is in Your Hand (U).gba"),
            [0xEA, 0x00, 0x00, 0x00],
        )
        .unwrap();
        fs::write(gba_game_library_directory.join("Boktai 2 - Solar Boy Django (U).gba"), [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let resolution_error = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "boktai", "--game-library-gba-rom").unwrap_err();

        assert_eq!(
            resolution_error.message(),
            "app-headless found multiple repo game-library GBA cartridge ROM matches for GBA console 0 from query 'boktai': 'Boktai - The Sun is in Your Hand (U).gba', 'Boktai 2 - Solar Boy Django (U).gba'"
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_nested_repo_game_library_gba_rom_queries_from_a_nested_working_directory() {
        let temporary_repository_root = create_temporary_repository_layout("rom-resolution-nested");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let nested_rom_directory = gba_game_library_directory.join("RPG").join("Camelot");
        let nested_rom_file_path = nested_rom_directory.join("Golden Sun.gba");

        fs::create_dir_all(&nested_rom_directory).unwrap();
        fs::write(&nested_rom_file_path, build_test_gba_rom_bytes()).unwrap();

        let rom_file_path = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "golden", "--game-library-gba-rom").unwrap();

        assert_eq!(rom_file_path, nested_rom_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_repo_game_library_gba_rom_queries_for_supported_non_gba_extensions() {
        let temporary_repository_root = create_temporary_repository_layout("rom-resolution-supported-extensions");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let agb_rom_file_path = gba_game_library_directory.join("Golden Sun.agb");
        let bin_rom_file_path = gba_game_library_directory.join("Metroid Fusion.bin");

        fs::write(&agb_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&bin_rom_file_path, build_test_gba_rom_bytes()).unwrap();

        let resolved_agb_rom_file_path = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "golden", "--game-library-gba-rom").unwrap();
        let resolved_bin_rom_file_path =
            resolve_game_library_gba_rom_query(&nested_working_directory, 1, "metroid fusion.bin", "--game-library-gba-rom").unwrap();

        assert_eq!(resolved_agb_rom_file_path, agb_rom_file_path.display().to_string());
        assert_eq!(resolved_bin_rom_file_path, bin_rom_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_repo_relative_nested_gba_rom_queries_with_forward_slashes() {
        let temporary_repository_root = create_temporary_repository_layout("rom-resolution-nested-relative-query");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let nested_rom_directory = gba_game_library_directory.join("RPG").join("Camelot");
        let nested_rom_file_path = nested_rom_directory.join("Golden Sun.gba");

        fs::create_dir_all(&nested_rom_directory).unwrap();
        fs::write(&nested_rom_file_path, build_test_gba_rom_bytes()).unwrap();

        let rom_file_path = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "RPG/Camelot/Golden Sun.gba", "--game-library-gba-rom").unwrap();

        assert_eq!(rom_file_path, nested_rom_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn rejects_ambiguous_nested_repo_game_library_gba_rom_queries_with_relative_paths() {
        let temporary_repository_root = create_temporary_repository_layout("rom-ambiguous-nested");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_nested_directory = gba_game_library_directory.join("USA");
        let second_nested_directory = gba_game_library_directory.join("Japan");

        fs::create_dir_all(&first_nested_directory).unwrap();
        fs::create_dir_all(&second_nested_directory).unwrap();
        fs::write(first_nested_directory.join("Pokemon Emerald.gba"), build_test_gba_rom_bytes()).unwrap();
        fs::write(second_nested_directory.join("Pokemon Emerald.gba"), build_test_gba_rom_bytes()).unwrap();

        let resolution_error = resolve_game_library_gba_rom_query(&nested_working_directory, 0, "Pokemon Emerald.gba", "--game-library-gba-rom").unwrap_err();
        let first_relative_path = PathBuf::from("Japan").join("Pokemon Emerald.gba");
        let second_relative_path = PathBuf::from("USA").join("Pokemon Emerald.gba");

        assert_eq!(
            resolution_error.message(),
            format!(
                "app-headless found multiple repo game-library GBA cartridge ROM matches for GBA console 0 from query 'Pokemon Emerald.gba': '{}', '{}'",
                first_relative_path.display(),
                second_relative_path.display()
            )
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_repo_game_library_gba_save_paths_from_rom_paths() {
        let temporary_repository_root = create_temporary_repository_layout("save-resolution");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let cartridge_rom_file_path = gba_game_library_directory.join("Mario & Luigi - Superstar Saga (USA).gba");
        let cartridge_save_file_path = gba_game_library_directory.join("Mario & Luigi - Superstar Saga (USA).sav");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

        let resolved_save_file_path = resolve_game_library_gba_save_file_path_from_rom_path(
            &nested_working_directory,
            0,
            &cartridge_rom_file_path.display().to_string(),
            "--game-library-gba-save",
        )
        .unwrap();

        assert_eq!(resolved_save_file_path, cartridge_save_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_repo_game_library_gba_save_paths_from_nested_rom_paths() {
        let temporary_repository_root = create_temporary_repository_layout("save-resolution-nested");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let nested_rom_directory = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Mario");
        let cartridge_rom_file_path = nested_rom_directory.join("Mario & Luigi - Superstar Saga (USA).gba");
        let cartridge_save_file_path = nested_rom_directory.join("Mario & Luigi - Superstar Saga (USA).sav");

        fs::create_dir_all(&nested_rom_directory).unwrap();
        fs::write(&cartridge_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&cartridge_save_file_path, [0xA5; 32]).unwrap();

        let resolved_save_file_path = resolve_game_library_gba_save_file_path_from_rom_path(
            &nested_working_directory,
            0,
            &cartridge_rom_file_path.display().to_string(),
            "--game-library-gba-save",
        )
        .unwrap();

        assert_eq!(resolved_save_file_path, cartridge_save_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_unique_repo_game_library_gba_rom_queries_without_console_context() {
        let temporary_repository_root = create_temporary_repository_layout("rom-resolution-no-console");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Pokemon Emerald.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let resolved_rom_file_path =
            resolve_game_library_gba_rom_query_without_console(&nested_working_directory, "emerald", "--game-library-gba-rom").unwrap();

        assert_eq!(resolved_rom_file_path, rom_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn resolves_repo_game_library_gba_save_paths_without_console_context() {
        let temporary_repository_root = create_temporary_repository_layout("save-resolution-no-console");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let cartridge_rom_file_path = gba_game_library_directory.join("Pokemon Emerald.gba");
        let cartridge_save_file_path = gba_game_library_directory.join("Pokemon Emerald.sav");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&cartridge_save_file_path, [0x5A; 32]).unwrap();

        let resolved_save_file_path = resolve_game_library_gba_save_file_path_from_rom_path_without_console(
            &nested_working_directory,
            &cartridge_rom_file_path.display().to_string(),
            "--game-library-gba-save",
        )
        .unwrap();

        assert_eq!(resolved_save_file_path, cartridge_save_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn derives_repo_game_library_gba_save_output_paths_from_rom_paths_even_before_the_save_exists() {
        let temporary_repository_root = create_temporary_repository_layout("save-output-derivation");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let cartridge_rom_file_path = gba_game_library_directory.join("Mario & Luigi - Superstar Saga (USA).gba");
        let cartridge_save_file_path = gba_game_library_directory.join("Mario & Luigi - Superstar Saga (USA).sav");

        fs::write(&cartridge_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let derived_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            &nested_working_directory,
            0,
            &cartridge_rom_file_path.display().to_string(),
            "--game-library-gba-save-output",
        )
        .unwrap();

        assert_eq!(derived_save_output_file_path, cartridge_save_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn derives_repo_game_library_gba_save_output_paths_from_nested_rom_paths_even_before_the_save_exists() {
        let temporary_repository_root = create_temporary_repository_layout("save-output-derivation-nested");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let nested_rom_directory = temporary_repository_root
            .join("game_library")
            .join("gba")
            .join("Mario");
        let cartridge_rom_file_path = nested_rom_directory.join("Mario & Luigi - Superstar Saga (USA).gba");
        let cartridge_save_file_path = nested_rom_directory.join("Mario & Luigi - Superstar Saga (USA).sav");

        fs::create_dir_all(&nested_rom_directory).unwrap();
        fs::write(&cartridge_rom_file_path, build_test_gba_rom_bytes()).unwrap();

        let derived_save_output_file_path = derive_game_library_gba_save_output_file_path_from_rom_path(
            &nested_working_directory,
            0,
            &cartridge_rom_file_path.display().to_string(),
            "--game-library-gba-save-output",
        )
        .unwrap();

        assert_eq!(derived_save_output_file_path, cartridge_save_file_path.display().to_string());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gba_rom_entries_with_derived_save_metadata() {
        let temporary_repository_root = create_temporary_repository_layout("rom-listing");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");
        let second_save_file_path = gba_game_library_directory.join("Metroid Fusion.sav");

        fs::write(&first_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&second_rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();
        fs::write(&second_save_file_path, [0x5A; 16]).unwrap();

        let rom_entries = list_game_library_gba_rom_entries(&nested_working_directory).unwrap();

        assert_eq!(rom_entries.len(), 2);
        assert_eq!(rom_entries[0].cartridge_rom_file_name, "Golden Sun.gba");
        assert_eq!(rom_entries[0].cartridge_rom_query, "Golden Sun.gba");
        assert_eq!(rom_entries[0].cartridge_rom_file_path, first_rom_file_path);
        assert_eq!(rom_entries[0].cartridge_save_file_path, gba_game_library_directory.join("Golden Sun.sav"));
        assert!(!rom_entries[0].cartridge_save_file_exists);
        assert_eq!(rom_entries[0].inspection.as_ref().unwrap().header_title(), "TEST GAME");
        assert_eq!(rom_entries[0].inspection.as_ref().unwrap().game_code(), "ABCE");
        assert_eq!(
            rom_entries[0]
                .inspection
                .as_ref()
                .unwrap()
                .provisioned_save_type(),
            None
        );
        assert!(rom_entries[0].inspection_error_message.is_none());
        assert_eq!(rom_entries[1].cartridge_rom_file_name, "Metroid Fusion.gba");
        assert_eq!(rom_entries[1].cartridge_rom_query, "Metroid Fusion.gba");
        assert_eq!(rom_entries[1].cartridge_rom_file_path, second_rom_file_path);
        assert_eq!(rom_entries[1].cartridge_save_file_path, second_save_file_path);
        assert!(rom_entries[1].cartridge_save_file_exists);
        assert_eq!(
            rom_entries[1]
                .inspection
                .as_ref()
                .unwrap()
                .provisioned_save_type(),
            Some("Flash1M")
        );
        assert!(rom_entries[1].inspection_error_message.is_none());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gba_rom_entries_from_nested_directories_with_nested_save_metadata() {
        let temporary_repository_root = create_temporary_repository_layout("rom-listing-nested");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_nested_directory = gba_game_library_directory.join("Mario");
        let second_nested_directory = gba_game_library_directory.join("Metroid");
        let first_rom_file_path = first_nested_directory.join("Golden Sun.gba");
        let second_rom_file_path = second_nested_directory.join("Metroid Fusion.gba");
        let second_save_file_path = second_nested_directory.join("Metroid Fusion.sav");

        fs::create_dir_all(&first_nested_directory).unwrap();
        fs::create_dir_all(&second_nested_directory).unwrap();
        fs::write(&first_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&second_rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();
        fs::write(&second_save_file_path, [0x5A; 16]).unwrap();

        let rom_entries = list_game_library_gba_rom_entries(&nested_working_directory).unwrap();

        assert_eq!(rom_entries.len(), 2);
        assert_eq!(rom_entries[0].cartridge_rom_query, "Mario/Golden Sun.gba");
        assert_eq!(rom_entries[0].cartridge_rom_file_path, first_rom_file_path);
        assert_eq!(rom_entries[0].cartridge_save_file_path, first_nested_directory.join("Golden Sun.sav"));
        assert!(!rom_entries[0].cartridge_save_file_exists);
        assert_eq!(rom_entries[1].cartridge_rom_query, "Metroid/Metroid Fusion.gba");
        assert_eq!(rom_entries[1].cartridge_rom_file_path, second_rom_file_path);
        assert_eq!(rom_entries[1].cartridge_save_file_path, second_save_file_path);
        assert!(rom_entries[1].cartridge_save_file_exists);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gba_rom_entries_for_supported_non_gba_extensions() {
        let temporary_repository_root = create_temporary_repository_layout("rom-listing-supported-extensions");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let agb_rom_file_path = gba_game_library_directory.join("Boktai.agb");
        let agb_save_file_path = gba_game_library_directory.join("Boktai.sav");
        let bin_rom_file_path = gba_game_library_directory.join("WarioWare.bin");

        fs::write(&agb_rom_file_path, build_test_gba_rom_bytes()).unwrap();
        fs::write(&agb_save_file_path, [0xA5; 16]).unwrap();
        fs::write(&bin_rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();

        let rom_entries = list_game_library_gba_rom_entries(&nested_working_directory).unwrap();

        assert_eq!(rom_entries.len(), 2);
        assert_eq!(rom_entries[0].cartridge_rom_file_name, "Boktai.agb");
        assert_eq!(rom_entries[0].cartridge_rom_query, "Boktai.agb");
        assert_eq!(rom_entries[0].cartridge_rom_file_path, agb_rom_file_path);
        assert_eq!(rom_entries[0].cartridge_save_file_path, agb_save_file_path);
        assert!(rom_entries[0].cartridge_save_file_exists);
        assert_eq!(rom_entries[1].cartridge_rom_file_name, "WarioWare.bin");
        assert_eq!(rom_entries[1].cartridge_rom_query, "WarioWare.bin");
        assert_eq!(rom_entries[1].cartridge_save_file_path, gba_game_library_directory.join("WarioWare.sav"));
        assert!(!rom_entries[1].cartridge_save_file_exists);
        assert_eq!(
            rom_entries[1]
                .inspection
                .as_ref()
                .unwrap()
                .provisioned_save_type(),
            Some("Flash1M")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gba_rom_entries_even_when_inspection_fails() {
        let temporary_repository_root = create_temporary_repository_layout("rom-listing-inspection-failure");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Broken.gba");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let rom_entries = list_game_library_gba_rom_entries(&nested_working_directory).unwrap();

        assert_eq!(rom_entries.len(), 1);
        assert!(rom_entries[0].inspection.is_none());
        assert!(
            rom_entries[0]
                .inspection_error_message
                .as_ref()
                .unwrap()
                .contains("gba cartridge header requires at least")
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn lists_repo_game_library_gba_rom_entries_without_inspection_for_fast_startup() {
        let temporary_repository_root = create_temporary_repository_layout("rom-listing-without-inspection");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let save_file_path = gba_game_library_directory.join("Golden Sun.sav");

        fs::write(&rom_file_path, build_test_gba_rom_bytes_with_save_signature(b"FLASH1M_V")).unwrap();
        fs::write(&save_file_path, [0xA5; 16]).unwrap();

        let rom_entries = list_game_library_gba_rom_entries_without_inspection(&nested_working_directory).unwrap();

        assert_eq!(rom_entries.len(), 1);
        assert_eq!(rom_entries[0].cartridge_rom_file_name, "Golden Sun.gba");
        assert_eq!(rom_entries[0].cartridge_rom_query, "Golden Sun.gba");
        assert_eq!(rom_entries[0].cartridge_rom_file_path, rom_file_path);
        assert_eq!(rom_entries[0].cartridge_save_file_path, save_file_path);
        assert!(rom_entries[0].cartridge_save_file_exists);
        assert!(rom_entries[0].inspection.is_none());
        assert!(rom_entries[0].inspection_error_message.is_none());

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn discovers_the_repository_root_from_an_additional_executable_search_root() {
        let temporary_repository_root = create_temporary_repository_layout("repo-root-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-gba-game-library-outside-repo");
        let executable_directory = temporary_repository_root
            .join("dolrus")
            .join("target")
            .join("debug");

        fs::create_dir_all(&isolated_working_directory).unwrap();
        fs::create_dir_all(&executable_directory).unwrap();

        let repository_root = discover_repository_root_from_search_roots([
            isolated_working_directory.as_path(),
            executable_directory.as_path(),
        ])
        .unwrap();

        assert_eq!(repository_root, temporary_repository_root);

        fs::remove_dir_all(&isolated_working_directory).unwrap();
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-gba-game-library-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_repository_root.exists() {
            fs::remove_dir_all(&temporary_repository_root).unwrap();
        }

        fs::create_dir_all(temporary_repository_root.join("game_library").join("gba")).unwrap();
        fs::create_dir_all(temporary_repository_root.join("dolrus").join("source")).unwrap();
        fs::create_dir_all(
            temporary_repository_root
                .join("dolrus")
                .join("target")
                .join("debug"),
        )
        .unwrap();
        fs::write(temporary_repository_root.join("AGENTS.md"), "# test").unwrap();
        fs::write(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
            [0u8; 16],
        )
        .unwrap();

        temporary_repository_root
    }

    fn build_test_gba_rom_bytes() -> Vec<u8> {
        build_test_gba_rom_bytes_with_save_signature(b"")
    }

    fn build_test_gba_rom_bytes_with_save_signature(save_signature: &[u8]) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; 0x0002_0000];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);
        if !save_signature.is_empty() {
            rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);
        }

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}
