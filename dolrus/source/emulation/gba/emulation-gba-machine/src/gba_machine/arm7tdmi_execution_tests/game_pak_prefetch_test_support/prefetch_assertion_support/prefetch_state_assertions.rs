use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

pub(in super::super::super) fn assert_game_pak_prefetch_state(
    machine: &GbaMachine,
    expected_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, expected_prefetch_state);
}
