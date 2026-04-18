use super::super::machine_test_support::{build_test_cartridge_rom, copy_bytes_to_rom, write_halfword_bytes_to_rom, write_word_bytes_to_rom};
pub(super) use super::owner_rom_startup_addresses::{
    OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS, OWNER_ROM_ALLOCATOR_POINTER_STRIDE, OWNER_ROM_ALLOCATOR_STUB_ADDRESS, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS,
    OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS,
    OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_FREE_TAG_ADDRESS,
    OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS, OWNER_ROM_MODE_QUERY_STUB_ADDRESS,
    OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS, OWNER_ROM_MODE_TWO_REPEAT_GROUP_TABLE_END_ADDRESS,
    OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS,
    OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS,
    OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, OWNER_ROM_RETURN_SENTINEL_ADDRESS, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS,
    OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_CALLBACK_DISPATCH_STUB_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS,
    OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_SOUND_BIAS_ZERO_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS,
    OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS, OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS,
};

#[path = "rom_bytes.rs"]
mod owner_rom_startup_rom_bytes;

pub(super) use owner_rom_startup_rom_bytes::{
    copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_mode_two_entry_bytes, copy_owner_rom_shared_startup_loop_callback_arm_target_bytes,
    copy_owner_rom_shared_startup_loop_callback_entry_bytes, copy_owner_rom_shared_startup_loop_prepare_bytes,
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes, copy_owner_rom_shared_startup_loop_prepare_producer_bytes,
    copy_owner_rom_startup_follow_on_bytes, copy_owner_rom_startup_hardware_setup_bytes, copy_owner_rom_startup_loop_first_service_bytes,
    copy_owner_rom_startup_loop_flag_service_bytes, copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes, copy_owner_rom_startup_loop_front_bytes,
    copy_owner_rom_startup_loop_optional_service_bytes, copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_loop_tail_final_service_bytes, copy_owner_rom_startup_loop_tail_prepare_bytes, copy_owner_rom_startup_mode_branch_bytes,
    copy_owner_rom_startup_prologue_continuation_bytes, copy_owner_rom_startup_prologue_function_bytes,
};

pub(super) fn build_owner_rom_test_cartridge() -> Vec<u8> {
    let rom_byte_count = ((OWNER_ROM_RETURN_SENTINEL_ADDRESS + 4)
        .max(OWNER_ROM_MODE_TWO_REPEAT_GROUP_TABLE_END_ADDRESS)
        .max(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS + 0x0000_0140)
        - 0x0800_0000) as usize;
    build_test_cartridge_rom(rom_byte_count)
}

pub(super) fn write_owner_rom_entry_branch_to_startup_prologue(rom_bytes: &mut [u8]) {
    // Skip-BIOS cartridge entry begins in ARM mode, so use a tiny ARM bootstrap
    // that switches into the Thumb startup prologue used by the owner-ROM bytes.
    write_word_bytes_to_rom(rom_bytes, 0x0800_0000, 0xE59F_0000);
    write_word_bytes_to_rom(rom_bytes, 0x0800_0004, 0xE12F_FF10);
    write_word_bytes_to_rom(rom_bytes, 0x0800_0008, OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS | 1);
}

pub(super) fn write_owner_rom_common_blank_save_scaffolding(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 0xDF0B);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS + 2, 0x4770);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 0x46C0);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_RETURN_SENTINEL_ADDRESS + 2, 0xE7FE);
    write_word_bytes_to_rom(rom_bytes, OWNER_ROM_GLOBAL_POINTER_TABLE_ADDRESS, OWNER_ROM_GLOBAL_WORK_POINTER_ADDRESS);
    copy_bytes_to_rom(rom_bytes, OWNER_ROM_FREE_TAG_ADDRESS, b"FREE");
}

pub(super) fn write_owner_rom_common_startup_scaffolding(rom_bytes: &mut [u8]) {
    write_owner_rom_common_blank_save_scaffolding(rom_bytes);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS, 0xDF01);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_REGISTER_RAM_RESET_HLE_STUB_ADDRESS + 2, 0x4770);
}

pub(super) fn write_owner_rom_follow_on_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIRST_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SECOND_FOLLOW_ON_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_THIRD_FOLLOW_ON_INIT_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_hardware_setup_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIRST_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SECOND_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_THIRD_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FOURTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_FIFTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS);
}

pub(super) fn write_owner_rom_mode_branch_return_stubs(rom_bytes: &mut [u8]) {
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_CLEAR_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_MODE_TWO_SET_STATUS_INIT_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(rom_bytes, OWNER_ROM_NON_MODE_TWO_STARTUP_INIT_STUB_ADDRESS);
}

pub(super) fn write_allocator_return_stub_to_rom(rom_bytes: &mut [u8]) {
    write_allocator_return_stub_to_rom_address(rom_bytes, OWNER_ROM_ALLOCATOR_STUB_ADDRESS);
}

pub(super) fn write_allocator_return_stub_to_rom_address(
    rom_bytes: &mut [u8],
    address: u32,
) {
    write_halfword_bytes_to_rom(rom_bytes, address, 0x4903);
    write_halfword_bytes_to_rom(rom_bytes, address + 2, 0x6808);
    write_halfword_bytes_to_rom(rom_bytes, address + 4, 0x4A03);
    write_halfword_bytes_to_rom(rom_bytes, address + 6, 0x1882);
    write_halfword_bytes_to_rom(rom_bytes, address + 8, 0x600A);
    write_halfword_bytes_to_rom(rom_bytes, address + 10, 0x4770);
    write_word_bytes_to_rom(rom_bytes, address + 16, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS);
    write_word_bytes_to_rom(rom_bytes, address + 20, OWNER_ROM_ALLOCATOR_POINTER_STRIDE);
}

pub(super) fn write_owner_rom_return_stub_to_rom(
    rom_bytes: &mut [u8],
    address: u32,
) {
    write_halfword_bytes_to_rom(rom_bytes, address, 0x4770);
}

pub(super) fn write_owner_rom_mode_query_stub_to_rom(rom_bytes: &mut [u8]) {
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS, 0x2001);
    write_halfword_bytes_to_rom(rom_bytes, OWNER_ROM_MODE_QUERY_STUB_ADDRESS + 2, 0x4770);
}

pub(super) fn write_owner_rom_non_mode_two_startup_descriptor_bytes(rom_bytes: &mut [u8]) {
    copy_bytes_to_rom(rom_bytes, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, b"GBS \0\0\0\0FREE\0\0\0\0");
}
