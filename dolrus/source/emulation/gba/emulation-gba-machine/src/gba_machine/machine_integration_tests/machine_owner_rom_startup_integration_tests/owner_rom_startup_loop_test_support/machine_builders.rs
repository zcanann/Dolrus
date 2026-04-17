use super::super::super::super::GbaMachine;
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::{
    initialize_owner_rom_shared_startup_loop_entry_state, seed_owner_rom_shared_startup_loop_entry_waitstate_surface,
};
use super::super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_mode_two_entry_bytes, copy_owner_rom_shared_startup_loop_callback_arm_target_bytes,
    copy_owner_rom_shared_startup_loop_callback_entry_bytes, copy_owner_rom_shared_startup_loop_prepare_bytes,
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes, copy_owner_rom_shared_startup_loop_prepare_producer_bytes,
    copy_owner_rom_startup_loop_first_service_bytes, copy_owner_rom_startup_loop_flag_service_bytes,
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes, copy_owner_rom_startup_loop_front_bytes,
    copy_owner_rom_startup_loop_optional_service_bytes, copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_loop_tail_final_service_bytes, copy_owner_rom_startup_loop_tail_prepare_bytes, copy_owner_rom_startup_mode_branch_bytes,
    write_owner_rom_common_startup_scaffolding, write_owner_rom_non_mode_two_startup_descriptor_bytes, write_owner_rom_return_stub_to_rom,
};

pub(in super::super) fn build_initialized_owner_rom_startup_loop_front_machine(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        false,
        false,
        false,
    )
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        true,
        false,
        false,
    )
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        true,
        false,
        true,
    )
}

fn build_initialized_owner_rom_startup_loop_front_machine_internal(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
    use_real_shared_loop_helpers: bool,
    include_real_shared_loop_prepare_producer_helper: bool,
    include_startup_waitstate_surface: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    if use_real_shared_loop_helpers {
        if include_real_shared_loop_prepare_producer_helper {
            copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
        }
        copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    if include_first_service_bytes {
        copy_owner_rom_startup_loop_first_service_bytes(&mut rom_bytes);
    }
    if include_second_service_bytes {
        copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    }
    if include_optional_service_bytes {
        copy_owner_rom_startup_loop_optional_service_bytes(&mut rom_bytes);
    }
    if include_flag_service_bytes {
        copy_owner_rom_startup_loop_flag_service_bytes(&mut rom_bytes);
        copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_shared_loop_prepare_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    if include_startup_waitstate_surface {
        seed_owner_rom_shared_startup_loop_entry_waitstate_surface(&mut machine);
    }
    machine
}

pub(in super::super) fn build_initialized_owner_rom_shared_loop_prepare_machine() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(false, false)
}

pub(in super::super) fn build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_helper() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(true, false)
}

pub(in super::super) fn build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_and_callback_helpers() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(true, true)
}

pub(in super::super) fn build_initialized_owner_rom_shared_loop_callback_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

fn build_initialized_owner_rom_shared_loop_prepare_machine_internal(
    include_real_producer_helper: bool,
    include_real_callback_helper: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    if include_real_producer_helper {
        copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
    }
    copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
    if include_real_callback_helper {
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_tail_machine(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        false,
        false,
    )
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        true,
        false,
    )
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_producer_and_callback_helpers(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        true,
        true,
    )
}

fn build_initialized_owner_rom_startup_loop_tail_machine_internal(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
    use_real_shared_loop_helpers: bool,
    include_real_shared_loop_prepare_producer_helper: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    if use_real_shared_loop_helpers {
        if include_real_shared_loop_prepare_producer_helper {
            copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
        }
        copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
    if include_tail_prepare_bytes {
        copy_owner_rom_startup_loop_tail_prepare_bytes(&mut rom_bytes);
    }
    if include_mode_two_entry_bytes {
        copy_owner_rom_mode_two_entry_bytes(&mut rom_bytes);
    }
    if include_tail_final_service_bytes {
        copy_owner_rom_startup_loop_tail_final_service_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_shared_loop_prepare_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

pub(in super::super) fn build_initialized_owner_rom_startup_loop_flag_service_to_tail_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_flag_service_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}
