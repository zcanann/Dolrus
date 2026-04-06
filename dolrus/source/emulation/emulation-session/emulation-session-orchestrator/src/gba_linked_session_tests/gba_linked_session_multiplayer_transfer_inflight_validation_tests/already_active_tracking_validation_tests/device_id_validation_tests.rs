use super::super::THREE_MACHINE_SEND_DATA;
use super::shared::{
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test,
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test,
};
use crate::gba_linked_session_tests::gba_linked_session_test_support::SessionId;

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(229), &THREE_MACHINE_SEND_DATA, 2, 1);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_start_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_start_active_before_tracking_test(SessionId(230), &THREE_MACHINE_SEND_DATA, 2, 3);
}
