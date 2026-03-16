use emulation_arm_core::ArmPrivilegeMode;

use super::exception_test_assertions::{assert_arm_condition_failed_exception_fallthrough, assert_arm_exception_entry_refill};
use super::execution_test_support::{build_arm_game_pak_condition_failed_exception_direct_test_machine, build_arm_game_pak_exception_direct_test_machine};

const ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

#[test]
fn arm_game_pak_software_interrupt_enters_supervisor_mode_and_refills_from_the_bios_vector() {
    assert_arm_exception_entry_refill(
        build_arm_game_pak_exception_direct_test_machine(0x0414, 0xEF12_3456, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_4004),
        0xEF12_3456,
        8,
        ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
        0xE3A0_4004,
        4,
        4,
        ArmPrivilegeMode::Supervisor,
    );
}

#[test]
fn arm_game_pak_undefined_instruction_enters_undefined_mode_and_refills_from_the_bios_vector() {
    assert_arm_exception_entry_refill(
        build_arm_game_pak_exception_direct_test_machine(0x0414, 0xEE12_3456, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_5005),
        0xEE12_3456,
        8,
        ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
        0xE3A0_5005,
        5,
        5,
        ArmPrivilegeMode::Undefined,
    );
}

#[test]
fn arm_game_pak_condition_failed_software_interrupt_falls_through_without_entering_exception_state() {
    assert_arm_condition_failed_exception_fallthrough(
        build_arm_game_pak_condition_failed_exception_direct_test_machine(0x0414, 0x1F12_3456),
        0x1F12_3456,
        6,
    );
}

#[test]
fn arm_game_pak_condition_failed_undefined_instruction_falls_through_without_entering_exception_state() {
    assert_arm_condition_failed_exception_fallthrough(
        build_arm_game_pak_condition_failed_exception_direct_test_machine(0x0414, 0x1E12_3456),
        0x1E12_3456,
        6,
    );
}
