use emulation_arm_core::ArmPrivilegeMode;

use super::execution_test_support::{
    build_arm_game_pak_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_exception_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_exception_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_exception_prefetch_test_machine,
    build_thumb_game_pak_exception_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_exception_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_exception_prefetch_test_machine,
};
use super::game_pak_prefetch_test_support::{
    ExceptionPrefetchExpectation, RegisterExpectation, assert_arm_condition_failed_exception_prefetch_behavior, assert_arm_exception_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior, assert_arm_rom0_to_rom1_exception_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_exception_prefetch_behavior, assert_arm_rom1_to_rom2_exception_prefetch_behavior,
    assert_thumb_exception_prefetch_behavior, assert_thumb_rom0_to_rom1_exception_prefetch_behavior, assert_thumb_rom1_to_rom2_exception_prefetch_behavior,
};

const ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_arm_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_exception_prefetch_test_machine(waitcnt, 0xEF12_3456, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_4004),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEF12_3456,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_4004,
            target_register_expectation: RegisterExpectation { register_index: 4, value: 4 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_arm_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_exception_prefetch_test_machine(waitcnt, 0xEE12_3456, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_5005),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEE12_3456,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_5005,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_arm_rom0_to_rom1_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom0_to_rom1_exception_prefetch_test_machine(waitcnt, 0xEF12_3456, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_4004),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEF12_3456,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_4004,
            target_register_expectation: RegisterExpectation { register_index: 4, value: 4 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_arm_rom0_to_rom1_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom0_to_rom1_exception_prefetch_test_machine(waitcnt, 0xEE12_3456, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_5005),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEE12_3456,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_5005,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_arm_rom1_to_rom2_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom1_to_rom2_exception_prefetch_test_machine(waitcnt, 0xEF12_3456, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_4004),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEF12_3456,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_4004,
            target_register_expectation: RegisterExpectation { register_index: 4, value: 4 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_arm_rom1_to_rom2_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom1_to_rom2_exception_prefetch_test_machine(waitcnt, 0xEE12_3456, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_5005),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0xEE12_3456,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_5005,
            target_register_expectation: RegisterExpectation { register_index: 5, value: 5 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_software_interrupt_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1F12_3456),
        0x1F12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_undefined_instruction_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1E12_3456),
        0x1E12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_software_interrupt() {
    assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom0_to_rom1_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1F12_3456),
        0x1F12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_undefined_instruction() {
    assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom0_to_rom1_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1E12_3456),
        0x1E12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_software_interrupt() {
    assert_arm_rom1_to_rom2_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom1_to_rom2_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1F12_3456),
        0x1F12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_undefined_instruction() {
    assert_arm_rom1_to_rom2_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_rom1_to_rom2_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1E12_3456),
        0x1E12_3456,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_thumb_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_exception_prefetch_test_machine(waitcnt, 0xDFAB, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_6006),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DFAB,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_6006,
            target_register_expectation: RegisterExpectation { register_index: 6, value: 6 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_thumb_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_exception_prefetch_test_machine(waitcnt, 0xDE34, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_7007),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DE34,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_7007,
            target_register_expectation: RegisterExpectation { register_index: 7, value: 7 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_thumb_rom0_to_rom1_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_rom0_to_rom1_exception_prefetch_test_machine(waitcnt, 0xDFAB, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_6006),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DFAB,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_6006,
            target_register_expectation: RegisterExpectation { register_index: 6, value: 6 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_thumb_rom0_to_rom1_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_rom0_to_rom1_exception_prefetch_test_machine(waitcnt, 0xDE34, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_7007),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DE34,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_7007,
            target_register_expectation: RegisterExpectation { register_index: 7, value: 7 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_thumb_rom1_to_rom2_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_rom1_to_rom2_exception_prefetch_test_machine(waitcnt, 0xDFAB, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_6006),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DFAB,
            vector_instruction_address: ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_6006,
            target_register_expectation: RegisterExpectation { register_index: 6, value: 6 },
            expected_privilege_mode: ArmPrivilegeMode::Supervisor,
        },
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_thumb_rom1_to_rom2_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_rom1_to_rom2_exception_prefetch_test_machine(waitcnt, 0xDE34, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_7007),
        ExceptionPrefetchExpectation {
            exception_opcode_bits: 0x0000_DE34,
            vector_instruction_address: ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
            vector_opcode_bits: 0xE3A0_7007,
            target_register_expectation: RegisterExpectation { register_index: 7, value: 7 },
            expected_privilege_mode: ArmPrivilegeMode::Undefined,
        },
    );
}
