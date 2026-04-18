use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS,
};
use super::super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_shared_startup_loop_callback_arm_target_bytes,
    copy_owner_rom_shared_startup_loop_callback_entry_bytes, copy_owner_rom_shared_startup_loop_prepare_bytes,
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes, copy_owner_rom_shared_startup_loop_prepare_producer_bytes,
    copy_owner_rom_startup_follow_on_bytes, copy_owner_rom_startup_hardware_setup_bytes, copy_owner_rom_startup_loop_flag_service_bytes,
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes, copy_owner_rom_startup_loop_front_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_mode_branch_bytes, copy_owner_rom_startup_prologue_continuation_bytes, copy_owner_rom_startup_prologue_function_bytes,
    write_allocator_return_stub_to_rom, write_allocator_return_stub_to_rom_address, write_owner_rom_common_startup_scaffolding,
    write_owner_rom_entry_branch_to_startup_prologue, write_owner_rom_follow_on_return_stubs, write_owner_rom_hardware_setup_return_stubs,
    write_owner_rom_mode_branch_return_stubs, write_owner_rom_mode_query_stub_to_rom, write_owner_rom_non_mode_two_startup_descriptor_bytes,
    write_owner_rom_return_stub_to_rom,
};

#[derive(Clone, Copy)]
struct OwnerRomStartupPathRomBuildOptions {
    include_real_shared_loop_prepare_producer_helper: bool,
    include_real_flag_service_bytes: bool,
    include_entry_branch_to_startup_prologue: bool,
    include_eeprom_signature: bool,
    restore_live_loop_front_bytes_after_scaffolding: bool,
}

pub(super) fn build_initialized_owner_rom_startup_entry_rom_bytes(
    include_real_shared_loop_prepare_producer_helper: bool,
    include_real_flag_service_bytes: bool,
) -> Vec<u8> {
    build_owner_rom_startup_path_rom_bytes(OwnerRomStartupPathRomBuildOptions {
        include_real_shared_loop_prepare_producer_helper,
        include_real_flag_service_bytes,
        include_entry_branch_to_startup_prologue: false,
        include_eeprom_signature: false,
        restore_live_loop_front_bytes_after_scaffolding: false,
    })
}

pub(super) fn build_loaded_program_entry_owner_rom_rom_bytes(include_eeprom_media: bool) -> Vec<u8> {
    build_owner_rom_startup_path_rom_bytes(OwnerRomStartupPathRomBuildOptions {
        include_real_shared_loop_prepare_producer_helper: false,
        include_real_flag_service_bytes: false,
        include_entry_branch_to_startup_prologue: true,
        include_eeprom_signature: include_eeprom_media,
        restore_live_loop_front_bytes_after_scaffolding: false,
    })
}

pub(super) fn build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_and_live_loop_front() -> Vec<u8> {
    build_owner_rom_startup_path_rom_bytes(OwnerRomStartupPathRomBuildOptions {
        include_real_shared_loop_prepare_producer_helper: false,
        include_real_flag_service_bytes: true,
        include_entry_branch_to_startup_prologue: false,
        include_eeprom_signature: false,
        restore_live_loop_front_bytes_after_scaffolding: true,
    })
}

pub(super) fn build_owner_rom_startup_entry_reload_rom_bytes_with_real_flag_service_live_loop_front_and_eeprom_signature() -> Vec<u8> {
    build_owner_rom_startup_path_rom_bytes(OwnerRomStartupPathRomBuildOptions {
        include_real_shared_loop_prepare_producer_helper: false,
        include_real_flag_service_bytes: true,
        include_entry_branch_to_startup_prologue: false,
        include_eeprom_signature: true,
        restore_live_loop_front_bytes_after_scaffolding: true,
    })
}

fn build_owner_rom_startup_path_rom_bytes(build_options: OwnerRomStartupPathRomBuildOptions) -> Vec<u8> {
    const EEPROM_SIGNATURE: &[u8; 8] = b"EEPROM_V";

    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    if build_options.include_real_shared_loop_prepare_producer_helper {
        copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
    }
    copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    if build_options.include_real_flag_service_bytes {
        copy_owner_rom_startup_loop_flag_service_bytes(&mut rom_bytes);
        copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes(&mut rom_bytes);
    }
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);

    write_owner_rom_startup_path_return_stubs(&mut rom_bytes, build_options.include_real_flag_service_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if build_options.include_real_shared_loop_prepare_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    if build_options.include_entry_branch_to_startup_prologue {
        write_owner_rom_entry_branch_to_startup_prologue(&mut rom_bytes);
    }
    if build_options.restore_live_loop_front_bytes_after_scaffolding {
        copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    }
    if build_options.include_eeprom_signature {
        rom_bytes[0x0100..0x0108].copy_from_slice(EEPROM_SIGNATURE);
    }

    rom_bytes
}

fn write_owner_rom_startup_path_return_stubs(
    rom_bytes: &mut [u8],
    include_real_flag_service_bytes: bool,
) {
    write_allocator_return_stub_to_rom(rom_bytes);
    write_allocator_return_stub_to_rom_address(rom_bytes, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS);
    write_owner_rom_follow_on_return_stubs(rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(rom_bytes);
    write_owner_rom_mode_branch_return_stubs(rom_bytes);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    if !include_real_flag_service_bytes {
        write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    }
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
}
