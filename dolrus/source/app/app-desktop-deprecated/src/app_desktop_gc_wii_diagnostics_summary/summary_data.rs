#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppDesktopGcWiiDiscDiagnosticsSummary {
    console_name: String,
    disc_id: String,
    game_title: String,
    boot_program_counter_hex: String,
    main_dol_stop_reason: String,
}

impl AppDesktopGcWiiDiscDiagnosticsSummary {
    pub(crate) fn new(
        console_name: String,
        disc_id: String,
        game_title: String,
        boot_program_counter_hex: String,
        main_dol_stop_reason: String,
    ) -> Self {
        Self {
            console_name,
            disc_id,
            game_title,
            boot_program_counter_hex,
            main_dol_stop_reason,
        }
    }

    pub fn console_name(&self) -> &str {
        &self.console_name
    }

    pub fn disc_id(&self) -> &str {
        &self.disc_id
    }

    pub fn game_title(&self) -> &str {
        &self.game_title
    }

    pub fn boot_program_counter_hex(&self) -> &str {
        &self.boot_program_counter_hex
    }

    pub fn main_dol_stop_reason(&self) -> &str {
        &self.main_dol_stop_reason
    }
}
