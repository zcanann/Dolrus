use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};
use super::shared::{
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test,
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test,
};
use crate::gba_linked_session_tests::gba_linked_session_test_support::SessionId;

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(529), &TWO_MACHINE_SEND_DATA, 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(563), &TWO_MACHINE_SEND_DATA, 0, 1);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(530), &THREE_MACHINE_SEND_DATA, 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(564), &THREE_MACHINE_SEND_DATA, 0, 1);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(531), &FOUR_MACHINE_SEND_DATA, 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(565), &FOUR_MACHINE_SEND_DATA, 0, 1);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(229), &THREE_MACHINE_SEND_DATA, 2, 1);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(532), &FOUR_MACHINE_SEND_DATA, 2, 1);
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(533), &FOUR_MACHINE_SEND_DATA, 3, 2);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(534), &TWO_MACHINE_SEND_DATA, 1, 2);
}

#[test]
fn step_rejects_primary_machine_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(566), &TWO_MACHINE_SEND_DATA, 0, 2);
}

#[test]
fn step_rejects_second_machine_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(535), &THREE_MACHINE_SEND_DATA, 1, 3);
}

#[test]
fn step_rejects_primary_machine_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(567), &THREE_MACHINE_SEND_DATA, 0, 3);
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(230), &THREE_MACHINE_SEND_DATA, 2, 3);
}
