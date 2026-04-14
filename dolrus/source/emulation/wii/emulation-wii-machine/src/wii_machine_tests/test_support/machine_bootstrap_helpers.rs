use crate::{WiiMachine, WiiMachineApploaderBootstrapState, WiiMachineApploaderTransferRequest};
use emulation_wii_loader::WiiProgramLoadReport;

pub(crate) const STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT: u64 = 0x100;

pub(crate) const fn standard_entry_populated_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0, 0, 0)
}

pub(crate) const fn standard_seeded_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x1C00)
}

pub(crate) const fn standard_main_loop_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x30, 0x0C00)
}

pub(crate) fn seed_apploader_bootstrap_state(
    machine: &mut WiiMachine,
    apploader_bootstrap_state: WiiMachineApploaderBootstrapState,
) {
    let function_table = apploader_bootstrap_state.entry_function_table();
    let transfer_request = apploader_bootstrap_state.transfer_request();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.init_function_pointer_address(),
            function_table.init_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.main_function_pointer_address(),
            function_table.main_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.close_function_pointer_address(),
            function_table.close_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address(), transfer_request.target_address())
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address(), transfer_request.byte_count())
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
            transfer_request.disc_offset_word_units(),
        )
        .unwrap();
}

pub(crate) fn seed_apploader_transfer_request(
    machine: &mut WiiMachine,
    transfer_request: WiiMachineApploaderTransferRequest,
) {
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address(), transfer_request.target_address())
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address(), transfer_request.byte_count())
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
            transfer_request.disc_offset_word_units(),
        )
        .unwrap();
}

pub(crate) fn transition_machine_to_boot_dol(
    machine: &mut WiiMachine,
    load_report: &WiiProgramLoadReport,
) -> u32 {
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(load_report)
        .unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(load_report)
        .unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    machine.complete_apploader_close_call().unwrap()
}

pub(crate) fn transition_machine_to_main_dol_ready(
    machine: &mut WiiMachine,
    load_report: &WiiProgramLoadReport,
) {
    machine
        .boot_main_dol_from_load_report(load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
}
