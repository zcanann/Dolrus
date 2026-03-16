use emulation_arm_core::ArmPrivilegeMode;

use super::exception_test_assertions::assert_thumb_exception_entry_refill;
use super::execution_test_support::build_thumb_game_pak_exception_direct_test_machine;

const ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

#[test]
fn thumb_game_pak_software_interrupt_enters_supervisor_mode_and_refills_from_the_bios_vector() {
    assert_thumb_exception_entry_refill(
        build_thumb_game_pak_exception_direct_test_machine(0x0414, 0xDFAB, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_6006),
        0x0000_DFAB,
        6,
        ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
        0xE3A0_6006,
        6,
        6,
        ArmPrivilegeMode::Supervisor,
    );
}

#[test]
fn thumb_game_pak_undefined_instruction_enters_undefined_mode_and_refills_from_the_bios_vector() {
    assert_thumb_exception_entry_refill(
        build_thumb_game_pak_exception_direct_test_machine(0x0414, 0xDE34, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_7007),
        0x0000_DE34,
        6,
        ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
        0xE3A0_7007,
        7,
        7,
        ArmPrivilegeMode::Undefined,
    );
}
