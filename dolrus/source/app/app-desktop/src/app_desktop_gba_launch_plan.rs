use std::path::{Path, PathBuf};

use common_errors::DolrusError;
use serde::{Deserialize, Serialize};

use crate::app_desktop_repository_root::{current_executable_directory, discover_repository_root};

const DEFAULT_BITMAP_OUTPUT_FILE_NAME: &str = "app-desktop-gba-session.bmp";
const DEFAULT_HTML_VIEWER_OUTPUT_FILE_NAME: &str = "app-desktop-gba-session.html";
const DEFAULT_VISIBLE_FRAME_PUBLICATION_COUNT: usize = 5;
const GBA_BIOS_FILE_NAME: &str = "gba_bios.bin";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum AppDesktopGbaRenderOutputKind {
    #[default]
    BitmapCapture,
    HtmlViewer,
    HtmlViewerAndBitmapCapture,
}

impl AppDesktopGbaRenderOutputKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::BitmapCapture => "bitmap",
            Self::HtmlViewer => "html",
            Self::HtmlViewerAndBitmapCapture => "html + bitmap",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppDesktopGbaLaunchPlan {
    pub(crate) console_launch_plans: Vec<AppDesktopGbaConsoleLaunchPlan>,
    #[serde(default)]
    pub(crate) render_output_kind: AppDesktopGbaRenderOutputKind,
    pub(crate) render_output_file_path: PathBuf,
    #[serde(default)]
    pub(crate) bitmap_output_file_path: Option<PathBuf>,
}

impl AppDesktopGbaLaunchPlan {
    pub fn console_launch_plans(&self) -> &[AppDesktopGbaConsoleLaunchPlan] {
        &self.console_launch_plans
    }

    pub const fn render_output_kind(&self) -> AppDesktopGbaRenderOutputKind {
        self.render_output_kind
    }

    pub fn render_output_file_path(&self) -> &Path {
        &self.render_output_file_path
    }

    pub fn bitmap_output_file_path(&self) -> Option<&Path> {
        match self.render_output_kind {
            AppDesktopGbaRenderOutputKind::BitmapCapture => Some(&self.render_output_file_path),
            AppDesktopGbaRenderOutputKind::HtmlViewer => None,
            AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => self.bitmap_output_file_path.as_deref(),
        }
    }

    pub fn html_viewer_output_file_path(&self) -> Option<&Path> {
        match self.render_output_kind {
            AppDesktopGbaRenderOutputKind::BitmapCapture => None,
            AppDesktopGbaRenderOutputKind::HtmlViewer => Some(&self.render_output_file_path),
            AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => Some(&self.render_output_file_path),
        }
    }

    pub fn publishes_bitmap_capture(&self) -> bool {
        self.bitmap_output_file_path().is_some()
    }

    pub fn publishes_html_viewer(&self) -> bool {
        self.html_viewer_output_file_path().is_some()
    }

    pub fn render_output_summary_lines(&self) -> Vec<String> {
        let mut summary_lines = Vec::new();
        if let Some(html_viewer_output_file_path) = self.html_viewer_output_file_path() {
            summary_lines.push(format!("Render output (html): {}", html_viewer_output_file_path.display()));
        }
        if let Some(bitmap_output_file_path) = self.bitmap_output_file_path() {
            summary_lines.push(format!("Render output (bitmap): {}", bitmap_output_file_path.display()));
        }

        summary_lines
    }

    pub fn to_headless_command_arguments(&self) -> Vec<String> {
        let mut command_arguments = vec![
            "gba-linked-run".to_owned(),
            "--gba-count".to_owned(),
            self.console_launch_plans.len().to_string(),
            "--visible-frame-publications".to_owned(),
            DEFAULT_VISIBLE_FRAME_PUBLICATION_COUNT.to_string(),
        ];
        if let Some(html_viewer_output_file_path) = self.html_viewer_output_file_path() {
            command_arguments.push("--render-html-file".to_owned());
            command_arguments.push(html_viewer_output_file_path.display().to_string());
        }
        if let Some(bitmap_output_file_path) = self.bitmap_output_file_path() {
            command_arguments.push("--render-bitmap-file".to_owned());
            command_arguments.push(bitmap_output_file_path.display().to_string());
        }

        for console_launch_plan in &self.console_launch_plans {
            if let Some(bios_file_path) = &console_launch_plan.bios_file_path {
                command_arguments.push("--bios-file".to_owned());
                command_arguments.push(format!("{}={}", console_launch_plan.console_index, bios_file_path.display()));
            }
            command_arguments.push("--cartridge-rom-file".to_owned());
            command_arguments.push(format!(
                "{}={}",
                console_launch_plan.console_index,
                console_launch_plan.cartridge_rom_file_path.display()
            ));
            if let Some(cartridge_save_file_path) = &console_launch_plan.cartridge_save_file_path {
                command_arguments.push("--cartridge-save-file".to_owned());
                command_arguments.push(format!("{}={}", console_launch_plan.console_index, cartridge_save_file_path.display()));
            }
            command_arguments.push("--cartridge-save-output-file".to_owned());
            command_arguments.push(format!(
                "{}={}",
                console_launch_plan.console_index,
                console_launch_plan.cartridge_save_output_file_path.display()
            ));
        }

        command_arguments
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppDesktopGbaConsoleLaunchPlan {
    pub(crate) console_index: usize,
    pub(crate) bios_file_path: Option<PathBuf>,
    pub(crate) cartridge_rom_file_path: PathBuf,
    pub(crate) cartridge_save_file_path: Option<PathBuf>,
    pub(crate) cartridge_save_output_file_path: PathBuf,
}

impl AppDesktopGbaConsoleLaunchPlan {
    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub fn bios_file_path(&self) -> Option<&Path> {
        self.bios_file_path.as_deref()
    }

    pub fn cartridge_rom_file_path(&self) -> &Path {
        &self.cartridge_rom_file_path
    }

    pub fn cartridge_save_file_path(&self) -> Option<&Path> {
        self.cartridge_save_file_path.as_deref()
    }

    pub fn cartridge_save_output_file_path(&self) -> &Path {
        &self.cartridge_save_output_file_path
    }
}

pub fn build_gba_open_launch_plan(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_launch_plan_with_search_root(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        html_viewer_output_file_path,
        current_executable_directory().as_deref(),
    )
}

pub(crate) fn build_gba_open_launch_plan_with_search_root(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_launch_plan_with_render_output(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        AppDesktopGbaRenderOutputKind::HtmlViewer,
        html_viewer_output_file_path,
        additional_search_root,
    )
}

pub fn build_gba_open_bitmap_launch_plan(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    bitmap_output_file_path: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_bitmap_launch_plan_with_search_root(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        bitmap_output_file_path,
        current_executable_directory().as_deref(),
    )
}

pub(crate) fn build_gba_open_bitmap_launch_plan_with_search_root(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    bitmap_output_file_path: Option<&Path>,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_launch_plan_with_render_output(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        AppDesktopGbaRenderOutputKind::BitmapCapture,
        bitmap_output_file_path,
        additional_search_root,
    )
}

pub fn build_gba_open_html_and_bitmap_launch_plan(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_html_and_bitmap_launch_plan_with_search_root(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        html_viewer_output_file_path,
        bitmap_output_file_path,
        current_executable_directory().as_deref(),
    )
}

pub(crate) fn build_gba_open_html_and_bitmap_launch_plan_with_search_root(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    html_viewer_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_launch_plan_with_optional_bitmap_output(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture,
        html_viewer_output_file_path,
        bitmap_output_file_path,
        additional_search_root,
    )
}

fn build_gba_open_launch_plan_with_render_output(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    render_output_kind: AppDesktopGbaRenderOutputKind,
    render_output_file_path: Option<&Path>,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    build_gba_open_launch_plan_with_optional_bitmap_output(
        working_directory,
        selected_cartridge_rom_file_paths,
        use_repo_gba_bios,
        render_output_kind,
        render_output_file_path,
        None,
        additional_search_root,
    )
}

fn build_gba_open_launch_plan_with_optional_bitmap_output(
    working_directory: &Path,
    selected_cartridge_rom_file_paths: &[PathBuf],
    use_repo_gba_bios: bool,
    render_output_kind: AppDesktopGbaRenderOutputKind,
    render_output_file_path: Option<&Path>,
    bitmap_output_file_path: Option<&Path>,
    additional_search_root: Option<&Path>,
) -> Result<AppDesktopGbaLaunchPlan, DolrusError> {
    if selected_cartridge_rom_file_paths.is_empty() {
        return Err(DolrusError::new(
            "app-desktop expected at least one selected GBA ROM before building a launch plan",
        ));
    }

    let console_launch_plans = selected_cartridge_rom_file_paths
        .iter()
        .enumerate()
        .map(|(console_index, cartridge_rom_file_path)| {
            let bios_file_path = resolve_optional_repo_gba_bios_file_path(working_directory, additional_search_root, use_repo_gba_bios);
            let cartridge_save_output_file_path = derive_gba_save_output_file_path_from_rom_path(cartridge_rom_file_path)?;
            let cartridge_save_file_path = cartridge_save_output_file_path
                .is_file()
                .then(|| cartridge_save_output_file_path.clone());

            Ok(AppDesktopGbaConsoleLaunchPlan {
                console_index,
                bios_file_path,
                cartridge_rom_file_path: cartridge_rom_file_path.clone(),
                cartridge_save_file_path,
                cartridge_save_output_file_path,
            })
        })
        .collect::<Result<Vec<_>, DolrusError>>()?;

    let render_output_file_path = render_output_file_path
        .map(PathBuf::from)
        .unwrap_or_else(|| default_render_output_file_path_with_search_root(working_directory, render_output_kind, additional_search_root));
    let bitmap_output_file_path = match render_output_kind {
        AppDesktopGbaRenderOutputKind::BitmapCapture => None,
        AppDesktopGbaRenderOutputKind::HtmlViewer => None,
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => Some(bitmap_output_file_path.map(PathBuf::from).unwrap_or_else(|| {
            default_render_output_file_path_with_search_root(working_directory, AppDesktopGbaRenderOutputKind::BitmapCapture, additional_search_root)
        })),
    };

    Ok(AppDesktopGbaLaunchPlan {
        console_launch_plans,
        render_output_kind,
        render_output_file_path,
        bitmap_output_file_path,
    })
}

fn derive_gba_save_output_file_path_from_rom_path(cartridge_rom_file_path: &Path) -> Result<PathBuf, DolrusError> {
    let cartridge_rom_parent_directory = cartridge_rom_file_path.parent().ok_or_else(|| {
        DolrusError::new(format!(
            "app-desktop could not derive a GBA save output path from ROM path '{}' because it has no parent directory",
            cartridge_rom_file_path.display()
        ))
    })?;
    let cartridge_rom_file_stem = cartridge_rom_file_path
        .file_stem()
        .and_then(|file_stem| file_stem.to_str())
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-desktop could not derive a GBA save output path from ROM path '{}' because it has no valid file stem",
                cartridge_rom_file_path.display()
            ))
        })?;

    Ok(cartridge_rom_parent_directory.join(format!("{cartridge_rom_file_stem}.sav")))
}

fn resolve_optional_repo_gba_bios_file_path(
    working_directory: &Path,
    additional_search_root: Option<&Path>,
    use_repo_gba_bios: bool,
) -> Option<PathBuf> {
    if !use_repo_gba_bios {
        return None;
    }

    discover_repository_root(working_directory, additional_search_root)
        .map(|repository_root| repository_root.join("game_library").join(GBA_BIOS_FILE_NAME))
        .filter(|bios_file_path| bios_file_path.is_file())
}

fn default_render_output_file_path_with_search_root(
    working_directory: &Path,
    render_output_kind: AppDesktopGbaRenderOutputKind,
    additional_search_root: Option<&Path>,
) -> PathBuf {
    let default_file_name = match render_output_kind {
        AppDesktopGbaRenderOutputKind::BitmapCapture => DEFAULT_BITMAP_OUTPUT_FILE_NAME,
        AppDesktopGbaRenderOutputKind::HtmlViewer => DEFAULT_HTML_VIEWER_OUTPUT_FILE_NAME,
        AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture => DEFAULT_HTML_VIEWER_OUTPUT_FILE_NAME,
    };

    if let Some(repository_root) = discover_repository_root(working_directory, additional_search_root) {
        return repository_root.join("captures").join(default_file_name);
    }

    working_directory.join("captures").join(default_file_name)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        AppDesktopGbaRenderOutputKind, build_gba_open_bitmap_launch_plan, build_gba_open_html_and_bitmap_launch_plan, build_gba_open_launch_plan,
        default_render_output_file_path_with_search_root,
    };

    #[test]
    fn build_gba_open_launch_plan_builds_a_multi_console_headless_launch_plan() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let first_rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let second_rom_file_path = gba_game_library_directory.join("Metroid Fusion.gba");
        let first_save_file_path = gba_game_library_directory.join("Golden Sun.sav");
        let second_save_file_path = gba_game_library_directory.join("Metroid Fusion.sav");

        fs::write(&first_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&second_rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&first_save_file_path, [0x5A; 16]).unwrap();
        fs::write(&second_save_file_path, [0xA5; 16]).unwrap();

        let launch_plan = build_gba_open_launch_plan(
            &nested_working_directory,
            &[first_rom_file_path.clone(), second_rom_file_path.clone()],
            false,
            None,
        )
        .unwrap();

        assert_eq!(launch_plan.console_launch_plans().len(), 2);
        assert_eq!(launch_plan.console_launch_plans()[0].console_index(), 0);
        assert_eq!(launch_plan.console_launch_plans()[0].bios_file_path(), None);
        assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), first_rom_file_path.as_path());
        assert_eq!(
            launch_plan.console_launch_plans()[0].cartridge_save_output_file_path(),
            gba_game_library_directory.join("Golden Sun.sav").as_path()
        );
        assert_eq!(
            launch_plan.console_launch_plans()[0].cartridge_save_file_path(),
            Some(first_save_file_path.as_path())
        );
        assert_eq!(launch_plan.console_launch_plans()[1].console_index(), 1);
        assert_eq!(launch_plan.console_launch_plans()[1].cartridge_rom_file_path(), second_rom_file_path.as_path());
        assert_eq!(
            launch_plan.console_launch_plans()[1].cartridge_save_file_path(),
            Some(second_save_file_path.as_path())
        );
        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewer);
        assert_eq!(
            launch_plan.render_output_file_path(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.html")
                .as_path()
        );
        assert_eq!(launch_plan.bitmap_output_file_path(), None);
        assert_eq!(
            launch_plan.to_headless_command_arguments(),
            vec![
                "gba-linked-run".to_owned(),
                "--gba-count".to_owned(),
                "2".to_owned(),
                "--visible-frame-publications".to_owned(),
                "5".to_owned(),
                "--render-html-file".to_owned(),
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html")
                    .display()
                    .to_string(),
                "--cartridge-rom-file".to_owned(),
                format!("0={}", first_rom_file_path.display()),
                "--cartridge-save-file".to_owned(),
                format!("0={}", first_save_file_path.display()),
                "--cartridge-save-output-file".to_owned(),
                format!("0={}", gba_game_library_directory.join("Golden Sun.sav").display()),
                "--cartridge-rom-file".to_owned(),
                format!("1={}", second_rom_file_path.display()),
                "--cartridge-save-file".to_owned(),
                format!("1={}", second_save_file_path.display()),
                "--cartridge-save-output-file".to_owned(),
                format!("1={}", gba_game_library_directory.join("Metroid Fusion.sav").display()),
            ]
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn default_render_output_file_path_falls_back_to_the_executable_repo_root() {
        let temporary_repository_root = create_temporary_repository_layout("render-output-fallback");
        let isolated_working_directory = temporary_repository_root
            .parent()
            .unwrap()
            .join("dolrus-app-desktop-launch-plan-outside-repo");

        fs::create_dir_all(&isolated_working_directory).unwrap();

        let render_output_file_path = default_render_output_file_path_with_search_root(
            &isolated_working_directory,
            AppDesktopGbaRenderOutputKind::BitmapCapture,
            Some(
                temporary_repository_root
                    .join("dolrus")
                    .join("target")
                    .join("debug")
                    .as_path(),
            ),
        );

        assert_eq!(
            render_output_file_path,
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.bmp")
        );

        if isolated_working_directory.exists() {
            fs::remove_dir_all(&isolated_working_directory).unwrap();
        }
        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_launch_plan_honors_custom_html_output_paths() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-custom-output");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let custom_output_file_path = temporary_repository_root.join("captures").join("custom.html");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let launch_plan = build_gba_open_launch_plan(
            &nested_working_directory,
            &[rom_file_path.clone()],
            false,
            Some(custom_output_file_path.as_path()),
        )
        .unwrap();

        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewer);
        assert_eq!(launch_plan.render_output_file_path(), custom_output_file_path.as_path());
        assert_eq!(launch_plan.bitmap_output_file_path(), None);

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_bitmap_launch_plan_honors_custom_bitmap_output_paths() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-custom-bitmap-output");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let custom_output_file_path = temporary_repository_root.join("captures").join("custom.bmp");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let launch_plan = build_gba_open_bitmap_launch_plan(
            &nested_working_directory,
            &[rom_file_path.clone()],
            false,
            Some(custom_output_file_path.as_path()),
        )
        .unwrap();

        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::BitmapCapture);
        assert_eq!(launch_plan.bitmap_output_file_path(), Some(custom_output_file_path.as_path()));

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_html_and_bitmap_launch_plan_honors_custom_artifact_output_paths() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-custom-html-bitmap-output");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let custom_html_output_file_path = temporary_repository_root.join("captures").join("custom.html");
        let custom_bitmap_output_file_path = temporary_repository_root.join("captures").join("custom.bmp");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let launch_plan = build_gba_open_html_and_bitmap_launch_plan(
            &nested_working_directory,
            &[rom_file_path.clone()],
            false,
            Some(custom_html_output_file_path.as_path()),
            Some(custom_bitmap_output_file_path.as_path()),
        )
        .unwrap();

        assert_eq!(launch_plan.render_output_kind(), AppDesktopGbaRenderOutputKind::HtmlViewerAndBitmapCapture);
        assert_eq!(launch_plan.html_viewer_output_file_path(), Some(custom_html_output_file_path.as_path()));
        assert_eq!(launch_plan.bitmap_output_file_path(), Some(custom_bitmap_output_file_path.as_path()));
        assert_eq!(
            launch_plan.to_headless_command_arguments(),
            vec![
                "gba-linked-run".to_owned(),
                "--gba-count".to_owned(),
                "1".to_owned(),
                "--visible-frame-publications".to_owned(),
                "5".to_owned(),
                "--render-html-file".to_owned(),
                custom_html_output_file_path.display().to_string(),
                "--render-bitmap-file".to_owned(),
                custom_bitmap_output_file_path.display().to_string(),
                "--cartridge-rom-file".to_owned(),
                format!("0={}", rom_file_path.display()),
                "--cartridge-save-output-file".to_owned(),
                format!("0={}", gba_game_library_directory.join("Golden Sun.sav").display()),
            ]
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_launch_plan_uses_direct_rom_parent_directory_for_save_output_paths() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-direct-rom");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let external_rom_directory = temporary_repository_root.join("external-roms");
        let rom_file_path = external_rom_directory.join("Golden Sun.gba");

        fs::create_dir_all(&external_rom_directory).unwrap();
        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let launch_plan = build_gba_open_launch_plan(&nested_working_directory, &[rom_file_path.clone()], false, None).unwrap();

        assert_eq!(launch_plan.console_launch_plans()[0].cartridge_rom_file_path(), rom_file_path.as_path());
        assert_eq!(launch_plan.console_launch_plans()[0].cartridge_save_file_path(), None);
        assert_eq!(
            launch_plan.console_launch_plans()[0].cartridge_save_output_file_path(),
            external_rom_directory.join("Golden Sun.sav").as_path()
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_launch_plan_can_opt_into_the_repo_bios() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-with-bios");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let bios_file_path = temporary_repository_root
            .join("game_library")
            .join("gba_bios.bin");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();

        let launch_plan = build_gba_open_launch_plan(&nested_working_directory, &[rom_file_path], true, None).unwrap();

        assert_eq!(launch_plan.console_launch_plans()[0].bios_file_path(), Some(bios_file_path.as_path()));
        assert!(
            launch_plan
                .to_headless_command_arguments()
                .contains(&format!("0={}", bios_file_path.display()))
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_launch_plan_omits_bios_media_when_the_repo_bios_is_missing() {
        let temporary_repository_root = create_temporary_repository_layout("launch-plan-without-bios");
        let nested_working_directory = temporary_repository_root.join("dolrus");
        let gba_game_library_directory = temporary_repository_root.join("game_library").join("gba");
        let rom_file_path = gba_game_library_directory.join("Golden Sun.gba");
        let save_file_path = gba_game_library_directory.join("Golden Sun.sav");

        fs::write(&rom_file_path, [0xEA, 0x00, 0x00, 0x00]).unwrap();
        fs::write(&save_file_path, [0x5A; 16]).unwrap();
        fs::remove_file(
            temporary_repository_root
                .join("game_library")
                .join("gba_bios.bin"),
        )
        .unwrap();

        let launch_plan = build_gba_open_launch_plan(&nested_working_directory, &[rom_file_path.clone()], true, None).unwrap();

        assert_eq!(launch_plan.console_launch_plans()[0].bios_file_path(), None);
        assert_eq!(launch_plan.console_launch_plans()[0].cartridge_save_file_path(), Some(save_file_path.as_path()));
        assert_eq!(
            launch_plan.render_output_file_path(),
            temporary_repository_root
                .join("captures")
                .join("app-desktop-gba-session.html")
                .as_path()
        );
        assert_eq!(launch_plan.bitmap_output_file_path(), None);
        assert_eq!(
            launch_plan.to_headless_command_arguments(),
            vec![
                "gba-linked-run".to_owned(),
                "--gba-count".to_owned(),
                "1".to_owned(),
                "--visible-frame-publications".to_owned(),
                "5".to_owned(),
                "--render-html-file".to_owned(),
                temporary_repository_root
                    .join("captures")
                    .join("app-desktop-gba-session.html")
                    .display()
                    .to_string(),
                "--cartridge-rom-file".to_owned(),
                format!("0={}", rom_file_path.display()),
                "--cartridge-save-file".to_owned(),
                format!("0={}", save_file_path.display()),
                "--cartridge-save-output-file".to_owned(),
                format!("0={}", gba_game_library_directory.join("Golden Sun.sav").display()),
            ]
        );

        fs::remove_dir_all(&temporary_repository_root).unwrap();
    }

    #[test]
    fn build_gba_open_launch_plan_rejects_empty_rom_selections() {
        let error = build_gba_open_launch_plan(Path::new("C:/Projects/Dolrus/dolrus"), &[], false, None).unwrap_err();

        assert_eq!(
            error.message(),
            "app-desktop expected at least one selected GBA ROM before building a launch plan"
        );
    }

    fn create_temporary_repository_layout(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_repository_root = std::env::temp_dir().join(format!("dolrus-app-desktop-{test_name}-{}-{unique_suffix}", std::process::id()));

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
        fs::create_dir_all(temporary_repository_root.join("captures")).unwrap();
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
}
