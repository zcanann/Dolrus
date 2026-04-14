mod machine_bootstrap_helpers;
mod wii_load_report_fixtures;

pub(super) use self::machine_bootstrap_helpers::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, seed_apploader_bootstrap_state, seed_apploader_transfer_request,
    standard_entry_populated_apploader_bootstrap_state, standard_main_loop_apploader_bootstrap_state, standard_seeded_apploader_bootstrap_state,
    transition_machine_to_boot_dol, transition_machine_to_main_dol_ready,
};
pub(super) use self::wii_load_report_fixtures::{
    build_standard_wii_load_report, build_undecrypted_wii_load_report, build_wii_load_report_with_apploader_bootstrap_state,
    build_wii_load_report_with_apploader_close_return_value,
};
