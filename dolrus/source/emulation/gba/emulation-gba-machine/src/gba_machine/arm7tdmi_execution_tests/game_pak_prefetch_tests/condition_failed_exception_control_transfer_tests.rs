use super::super::execution_test_support::{
    build_arm_game_pak_condition_failed_exception_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_test_machine,
};
use super::super::game_pak_prefetch_test_support::{
    assert_arm_condition_failed_exception_branch_exchange_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_behavior,
};

const CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS: u32 = 0x1F12_3456;
const CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS: u32 = 0x1E12_3456;

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_software_interrupt_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| build_arm_game_pak_condition_failed_exception_branch_exchange_prefetch_test_machine(waitcnt, CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS),
        CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_undefined_instruction_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| {
            build_arm_game_pak_condition_failed_exception_branch_exchange_prefetch_test_machine(waitcnt, CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS)
        },
        CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_credit_across_a_condition_failed_software_interrupt_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| {
            build_arm_game_pak_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_test_machine(
                waitcnt,
                CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS,
            )
        },
        CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_credit_across_a_condition_failed_undefined_instruction_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| {
            build_arm_game_pak_rom0_to_rom1_condition_failed_exception_branch_exchange_prefetch_test_machine(
                waitcnt,
                CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS,
            )
        },
        CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_credit_across_a_condition_failed_software_interrupt_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| {
            build_arm_game_pak_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_test_machine(
                waitcnt,
                CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS,
            )
        },
        CONDITION_FAILED_SOFTWARE_INTERRUPT_OPCODE_BITS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_credit_across_a_condition_failed_undefined_instruction_before_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_behavior(
        |waitcnt| {
            build_arm_game_pak_rom1_to_rom2_condition_failed_exception_branch_exchange_prefetch_test_machine(
                waitcnt,
                CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS,
            )
        },
        CONDITION_FAILED_UNDEFINED_INSTRUCTION_OPCODE_BITS,
    );
}
