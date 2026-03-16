use super::exception_test_assertions::assert_arm_condition_failed_exception_fallthrough;
use super::execution_test_support::build_arm_game_pak_condition_failed_exception_direct_test_machine;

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
