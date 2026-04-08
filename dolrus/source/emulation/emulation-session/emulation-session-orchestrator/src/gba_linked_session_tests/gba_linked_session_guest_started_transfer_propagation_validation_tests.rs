use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mixed_guest_started_multiplayer_and_normal_8_transfers_after_machine_stepping() {
    run_mixed_guest_started_serial_mode_validation_test(
        "emulation-session-mixed-guest-start-multiplayer-normal-8-test",
        SessionId(634),
        build_serial_control_write_test_bios(0x2082),
        build_serial_control_write_test_bios(0x4082),
        |session| {
            configure_multiplayer_port(session, 0, 0x1111, 0x2000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
        "gba linked session observed mixed active serial modes after machine stepping: machine 1 reported Normal8, but the active transfer mode is Multiplayer",
    );
}

#[test]
fn step_rejects_mixed_guest_started_normal_8_and_normal_32_transfers_after_machine_stepping() {
    run_mixed_guest_started_serial_mode_validation_test(
        "emulation-session-mixed-guest-start-normal-8-normal-32-test",
        SessionId(635),
        build_serial_control_write_test_bios(0x4082),
        build_serial_control_write_test_bios(0x5082),
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4000);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
        "gba linked session observed mixed active serial modes after machine stepping: machine 1 reported Normal32, but the active transfer mode is Normal8",
    );
}

#[test]
fn step_rejects_guest_started_normal_8_transfer_when_second_machine_remains_in_normal_32_mode_after_machine_stepping() {
    run_guest_started_normal_mode_mismatch_validation_test(
        "emulation-session-guest-start-normal-8-normal-32-mode-mismatch-after-machine-step-test",
        SessionId(644),
        build_serial_control_write_test_bios(0x4082),
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4000);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
        |session| GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
            total_cycle_count: active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        },
        "gba linked session cannot propagate a guest-started Normal8 transfer because machine 1 is configured for Normal32",
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_after_machine_stepping() {
    run_guest_started_normal_owner_validation_test(
        "emulation-session-second-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(646),
        build_serial_control_write_test_bios(0x4082),
        |session, machine_index| configure_normal_8_port(session, machine_index, ((machine_index + 1) as u8) * 0x11, 0x4000),
        |session, machine_index| {
            (machine_index == 1).then(|| GbaSerialTransferRequest::Normal8 {
                send_data: ((machine_index + 1) as u8) * 0x11,
                remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                total_cycle_count: active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            })
        },
        "gba linked session cannot propagate a linked Normal8 transfer after machine stepping because machine 1 became active before machine 0",
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-second-machine-three-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(651),
        3,
        GbaSerialMode::Normal8,
        1,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_8_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-second-machine-four-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(652),
        4,
        GbaSerialMode::Normal8,
        1,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_8_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-third-machine-four-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(653),
        4,
        GbaSerialMode::Normal8,
        2,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_8_transfers_after_machine_stepping() {
    run_multiple_guest_started_normal_transfer_validation_test(
        "emulation-session-owner-and-second-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(647),
        build_serial_control_write_test_bios(0x4082),
        |session, machine_index| configure_normal_8_port(session, machine_index, ((machine_index + 1) as u8) * 0x11, 0x4000),
        |session, machine_index| {
            Some(GbaSerialTransferRequest::Normal8 {
                send_data: ((machine_index + 1) as u8) * 0x11,
                remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
                total_cycle_count: active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal8),
            })
        },
        "gba linked session observed machine 1 locally start a Normal8 transfer before the session owner propagated it",
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_8_transfers_after_machine_stepping_in_three_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-second-machine-three-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(654),
        3,
        GbaSerialMode::Normal8,
        1,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_8_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-second-machine-four-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(655),
        4,
        GbaSerialMode::Normal8,
        1,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_third_machine_guest_started_normal_8_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-third-machine-four-machine-guest-start-normal-8-after-machine-step-test",
        SessionId(656),
        4,
        GbaSerialMode::Normal8,
        2,
        build_serial_control_write_test_bios(0x4082),
        configure_multi_machine_normal_8_validation_port,
        build_multi_machine_normal_8_expected_transfer,
    );
}

#[test]
fn step_rejects_guest_started_normal_32_transfer_when_second_machine_remains_in_normal_8_mode_after_machine_stepping() {
    run_guest_started_normal_mode_mismatch_validation_test(
        "emulation-session-guest-start-normal-32-normal-8-mode-mismatch-after-machine-step-test",
        SessionId(648),
        build_serial_control_write_test_bios(0x5082),
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
        |session| GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
            total_cycle_count: active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
        },
        "gba linked session cannot propagate a guest-started Normal32 transfer because machine 1 is configured for Normal8",
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_after_machine_stepping() {
    run_guest_started_normal_owner_validation_test(
        "emulation-session-second-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(649),
        build_serial_control_write_test_bios(0x5082),
        |session, machine_index| configure_normal_32_port(session, machine_index, 0x1122_3344 + ((machine_index as u32) * 0x4444_4444), 0x5000),
        |session, machine_index| {
            (machine_index == 1).then(|| GbaSerialTransferRequest::Normal32 {
                send_data: 0x1122_3344 + ((machine_index as u32) * 0x4444_4444),
                remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                total_cycle_count: active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            })
        },
        "gba linked session cannot propagate a linked Normal32 transfer after machine stepping because machine 1 became active before machine 0",
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-second-machine-three-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(657),
        3,
        GbaSerialMode::Normal32,
        1,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_normal_32_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-second-machine-four-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(658),
        4,
        GbaSerialMode::Normal32,
        1,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_normal_32_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_normal_owner_validation_test_for_machine_count(
        "emulation-session-third-machine-four-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(659),
        4,
        GbaSerialMode::Normal32,
        2,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_32_transfers_after_machine_stepping() {
    run_multiple_guest_started_normal_transfer_validation_test(
        "emulation-session-owner-and-second-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(650),
        build_serial_control_write_test_bios(0x5082),
        |session, machine_index| configure_normal_32_port(session, machine_index, 0x1122_3344 + ((machine_index as u32) * 0x4444_4444), 0x5000),
        |session, machine_index| {
            Some(GbaSerialTransferRequest::Normal32 {
                send_data: 0x1122_3344 + ((machine_index as u32) * 0x4444_4444),
                remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
                total_cycle_count: active_normal_cycle_count(session.machine(machine_index).unwrap(), GbaSerialMode::Normal32),
            })
        },
        "gba linked session observed machine 1 locally start a Normal32 transfer before the session owner propagated it",
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_32_transfers_after_machine_stepping_in_three_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-second-machine-three-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(660),
        3,
        GbaSerialMode::Normal32,
        1,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_second_machine_guest_started_normal_32_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-second-machine-four-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(661),
        4,
        GbaSerialMode::Normal32,
        1,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_owner_and_third_machine_guest_started_normal_32_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_normal_transfer_validation_test_for_machine_count(
        "emulation-session-owner-and-third-machine-four-machine-guest-start-normal-32-after-machine-step-test",
        SessionId(662),
        4,
        GbaSerialMode::Normal32,
        2,
        build_serial_control_write_test_bios(0x5082),
        configure_multi_machine_normal_32_validation_port,
        build_multi_machine_normal_32_expected_transfer,
    );
}

#[test]
fn step_rejects_guest_started_normal_8_transfer_when_machine_0_completes_it_within_same_machine_step_after_machine_stepping() {
    run_guest_started_normal_same_step_completion_validation_test(
        "emulation-session-guest-start-normal-8-same-step-completion-after-machine-step-test",
        SessionId(663),
        1024,
        build_serial_control_write_test_bios(0x4082),
        |session| {
            configure_normal_8_port(session, 0, 0x11, 0x4000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
        |session| GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
            total_cycle_count: active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        },
        "gba linked session cannot propagate a linked Normal8 transfer after machine 0 completed its countdown within the same machine step",
    );
}

#[test]
fn step_rejects_guest_started_normal_32_transfer_when_machine_0_completes_it_within_same_machine_step_after_machine_stepping() {
    run_guest_started_normal_same_step_completion_validation_test(
        "emulation-session-guest-start-normal-32-same-step-completion-after-machine-step-test",
        SessionId(664),
        1024,
        build_serial_control_write_test_bios(0x5082),
        |session| {
            configure_normal_32_port(session, 0, 0x1122_3344, 0x5000);
            configure_normal_32_port(session, 1, 0x5566_7788, 0x5000);
        },
        |session| GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
            total_cycle_count: active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32),
        },
        "gba linked session cannot propagate a linked Normal32 transfer after machine 0 completed its countdown within the same machine step",
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_remains_in_normal_8_mode_after_machine_stepping() {
    run_guest_started_multiplayer_mode_mismatch_validation_test(
        "emulation-session-guest-start-multiplayer-normal-8-mode-mismatch-after-machine-step-test",
        SessionId(645),
        build_serial_control_write_test_bios(0x2082),
        |session| {
            configure_multiplayer_port(session, 0, 0x1111, 0x2000);
            configure_normal_8_port(session, 1, 0x22, 0x4000);
        },
        0x1111,
        "gba linked session expected machine 1 to be configured for multiplayer mode after machine 0 started a multiplayer transfer, but found Normal8",
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_connected_count_drift_after_machine_stepping() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-connected-count-drift-after-machine-step-test",
        SessionId(665),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_connected_count_drift_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-three-machine-connected-count-drift-after-machine-step-test",
        SessionId(666),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_primary_machine_reports_connected_count_drift_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-primary-machine-three-machine-connected-count-drift-after-machine-step-test",
        SessionId(667),
        &[0x1111, 0x2222, 0x3333],
        0,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_connected_count_drift_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-four-machine-connected-count-drift-after-machine-step-test",
        SessionId(668),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_primary_machine_reports_connected_count_drift_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-primary-machine-four-machine-connected-count-drift-after-machine-step-test",
        SessionId(669),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        0,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_third_machine_reports_connected_count_drift_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_connected_count_validation_test(
        "emulation-session-guest-start-multiplayer-third-machine-four-machine-connected-count-drift-after-machine-step-test",
        SessionId(670),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        2,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_duplicate_device_id_after_machine_stepping() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-duplicate-device-id-after-machine-step-test",
        SessionId(671),
        &[0x1111, 0x2222],
        1,
        0,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_duplicate_device_id_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-three-machine-duplicate-device-id-after-machine-step-test",
        SessionId(672),
        &[0x1111, 0x2222, 0x3333],
        1,
        0,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_primary_machine_reports_duplicate_device_id_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-primary-machine-three-machine-duplicate-device-id-after-machine-step-test",
        SessionId(673),
        &[0x1111, 0x2222, 0x3333],
        0,
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_duplicate_device_id_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-four-machine-duplicate-device-id-after-machine-step-test",
        SessionId(674),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
        0,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_primary_machine_reports_duplicate_device_id_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-primary-machine-four-machine-duplicate-device-id-after-machine-step-test",
        SessionId(675),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        0,
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_third_machine_reports_duplicate_device_id_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-third-machine-four-machine-duplicate-device-id-after-machine-step-test",
        SessionId(676),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        2,
        1,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_fourth_machine_reports_duplicate_device_id_after_machine_stepping() {
    run_guest_started_multiplayer_duplicate_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-fourth-machine-duplicate-device-id-after-machine-step-test",
        SessionId(677),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        2,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_out_of_range_device_id_after_machine_stepping() {
    run_guest_started_multiplayer_out_of_range_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-out-of-range-device-id-after-machine-step-test",
        SessionId(678),
        &[0x1111, 0x2222],
        1,
        2,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_second_machine_reports_out_of_range_device_id_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_out_of_range_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-second-machine-three-machine-out-of-range-device-id-after-machine-step-test",
        SessionId(679),
        &[0x1111, 0x2222, 0x3333],
        1,
        3,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_primary_machine_reports_out_of_range_device_id_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_out_of_range_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-primary-machine-three-machine-out-of-range-device-id-after-machine-step-test",
        SessionId(680),
        &[0x1111, 0x2222, 0x3333],
        0,
        3,
    );
}

#[test]
fn step_rejects_guest_started_multiplayer_transfer_when_third_machine_reports_out_of_range_device_id_after_machine_stepping() {
    run_guest_started_multiplayer_out_of_range_device_id_validation_test(
        "emulation-session-guest-start-multiplayer-third-machine-out-of-range-device-id-after-machine-step-test",
        SessionId(681),
        &[0x1111, 0x2222, 0x3333],
        2,
        3,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_multiplayer_transfer_after_machine_stepping() {
    run_guest_started_multiplayer_owner_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-after-machine-step-test",
        SessionId(636),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_multiplayer_transfer_after_machine_stepping_in_three_machine_sessions() {
    run_guest_started_multiplayer_owner_validation_test(
        "emulation-session-second-machine-three-machine-guest-start-multiplayer-after-machine-step-test",
        SessionId(637),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_second_machine_guest_started_multiplayer_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_owner_validation_test(
        "emulation-session-second-machine-four-machine-guest-start-multiplayer-after-machine-step-test",
        SessionId(638),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_third_machine_guest_started_multiplayer_transfer_after_machine_stepping_in_four_machine_sessions() {
    run_guest_started_multiplayer_owner_validation_test(
        "emulation-session-third-machine-four-machine-guest-start-multiplayer-after-machine-step-test",
        SessionId(639),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        2,
    );
}

#[test]
fn step_rejects_two_guest_started_multiplayer_transfers_after_machine_stepping() {
    run_multiple_guest_started_multiplayer_transfer_validation_test(
        "emulation-session-two-machine-dual-guest-start-multiplayer-after-machine-step-test",
        SessionId(640),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_two_guest_started_multiplayer_transfers_after_machine_stepping_in_three_machine_sessions() {
    run_multiple_guest_started_multiplayer_transfer_validation_test(
        "emulation-session-three-machine-dual-guest-start-multiplayer-after-machine-step-test",
        SessionId(641),
        &[0x1111, 0x2222, 0x3333],
        1,
    );
}

#[test]
fn step_rejects_two_guest_started_multiplayer_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_multiplayer_transfer_validation_test(
        "emulation-session-four-machine-dual-guest-start-multiplayer-after-machine-step-test",
        SessionId(642),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        1,
    );
}

#[test]
fn step_rejects_non_owner_and_owner_guest_started_multiplayer_transfers_after_machine_stepping_in_four_machine_sessions() {
    run_multiple_guest_started_multiplayer_transfer_validation_test(
        "emulation-session-four-machine-third-machine-dual-guest-start-multiplayer-after-machine-step-test",
        SessionId(643),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        2,
    );
}

fn run_mixed_guest_started_serial_mode_validation_test<ConfigureSession>(
    thread_name: &str,
    session_id: SessionId,
    machine_0_bios: Vec<u8>,
    machine_1_bios: Vec<u8>,
    configure_session: ConfigureSession,
    expected_error_message: &str,
) where
    ConfigureSession: FnOnce(&mut GbaLinkedSession) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_0_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_1_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            configure_session(&mut session);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_mode_mismatch_validation_test<ConfigureSession, ExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    machine_0_bios: Vec<u8>,
    configure_session: ConfigureSession,
    expected_machine_0_transfer: ExpectedTransfer,
    expected_error_message: &str,
) where
    ConfigureSession: FnOnce(&mut GbaLinkedSession) + Send + 'static,
    ExpectedTransfer: FnOnce(&GbaLinkedSession) -> GbaSerialTransferRequest + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_0_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            configure_session(&mut session);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(expected_machine_0_transfer(&session))
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_owner_validation_test<ConfigureSession, ExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    guest_start_bios: Vec<u8>,
    configure_machine: ConfigureSession,
    expected_transfer: ExpectedTransfer,
    expected_error_message: &str,
) where
    ConfigureSession: Fn(&mut GbaLinkedSession, usize) + Send + 'static,
    ExpectedTransfer: Fn(&GbaLinkedSession, usize) -> Option<GbaSerialTransferRequest> + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for machine_index in 0..2 {
                configure_machine(&mut session, machine_index);
            }

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
            for machine_index in 0..2 {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer(&session, machine_index)
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn configure_multi_machine_normal_8_validation_port(
    session: &mut GbaLinkedSession,
    machine_index: usize,
) {
    configure_normal_8_port(session, machine_index, ((machine_index + 1) as u8) * 0x11, 0x4000);
}

fn build_multi_machine_normal_8_expected_transfer(machine_index: usize) -> GbaSerialTransferRequest {
    GbaSerialTransferRequest::Normal8 {
        send_data: ((machine_index + 1) as u8) * 0x11,
        remaining_cycle_count: 0,
        total_cycle_count: 0,
    }
}

fn configure_multi_machine_normal_32_validation_port(
    session: &mut GbaLinkedSession,
    machine_index: usize,
) {
    configure_normal_32_port(session, machine_index, 0x1122_3344 + ((machine_index as u32) * 0x4444_4444), 0x5000);
}

fn build_multi_machine_normal_32_expected_transfer(machine_index: usize) -> GbaSerialTransferRequest {
    GbaSerialTransferRequest::Normal32 {
        send_data: 0x1122_3344 + ((machine_index as u32) * 0x4444_4444),
        remaining_cycle_count: 0,
        total_cycle_count: 0,
    }
}

fn run_guest_started_normal_owner_validation_test_for_machine_count<ConfigurePort, BuildExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    machine_count: usize,
    transfer_mode: GbaSerialMode,
    guest_started_machine_index: usize,
    guest_start_bios: Vec<u8>,
    configure_port: ConfigurePort,
    build_expected_transfer: BuildExpectedTransfer,
) where
    ConfigurePort: Fn(&mut GbaLinkedSession, usize) + Send + 'static,
    BuildExpectedTransfer: Fn(usize) -> GbaSerialTransferRequest + Send + 'static,
{
    let thread_name = thread_name.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = (0..machine_count)
                .map(|machine_index| {
                    let bios_image = if machine_index == guest_started_machine_index {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for machine_index in 0..machine_count {
                configure_port(&mut session, machine_index);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_normal_cycle_count(session.machine(guest_started_machine_index).unwrap(), transfer_mode);
            let expected_remaining_cycle_count =
                active_normal_remaining_cycle_count(session.machine(guest_started_machine_index).unwrap(), transfer_mode);

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session cannot propagate a linked {:?} transfer after machine stepping because machine {guest_started_machine_index} became active before machine 0",
                    transfer_mode
                )
            );

            for machine_index in 0..machine_count {
                let expected_transfer = if machine_index == guest_started_machine_index {
                    Some(match build_expected_transfer(machine_index) {
                        GbaSerialTransferRequest::Normal8 { send_data, .. } => GbaSerialTransferRequest::Normal8 {
                            send_data,
                            remaining_cycle_count: expected_remaining_cycle_count,
                            total_cycle_count: expected_cycle_count,
                        },
                        GbaSerialTransferRequest::Normal32 { send_data, .. } => GbaSerialTransferRequest::Normal32 {
                            send_data,
                            remaining_cycle_count: expected_remaining_cycle_count,
                            total_cycle_count: expected_cycle_count,
                        },
                        GbaSerialTransferRequest::Multiplayer { .. } => {
                            panic!("expected a normal transfer request for multi-machine normal ownership validation")
                        }
                    })
                } else {
                    None
                };

                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_multiple_guest_started_normal_transfer_validation_test<ConfigureSession, ExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    guest_start_bios: Vec<u8>,
    configure_machine: ConfigureSession,
    expected_transfer: ExpectedTransfer,
    expected_error_message: &str,
) where
    ConfigureSession: Fn(&mut GbaLinkedSession, usize) + Send + 'static,
    ExpectedTransfer: Fn(&GbaLinkedSession, usize) -> Option<GbaSerialTransferRequest> + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for machine_index in 0..2 {
                configure_machine(&mut session, machine_index);
            }

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
            for machine_index in 0..2 {
                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer(&session, machine_index)
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_multiple_guest_started_normal_transfer_validation_test_for_machine_count<ConfigurePort, BuildExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    machine_count: usize,
    transfer_mode: GbaSerialMode,
    secondary_started_machine_index: usize,
    guest_start_bios: Vec<u8>,
    configure_port: ConfigurePort,
    build_expected_transfer: BuildExpectedTransfer,
) where
    ConfigurePort: Fn(&mut GbaLinkedSession, usize) + Send + 'static,
    BuildExpectedTransfer: Fn(usize) -> GbaSerialTransferRequest + Send + 'static,
{
    let thread_name = thread_name.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = (0..machine_count)
                .map(|machine_index| {
                    let bios_image = if machine_index == 0 || machine_index == secondary_started_machine_index {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for machine_index in 0..machine_count {
                configure_port(&mut session, machine_index);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
            let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), transfer_mode);

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed machine {secondary_started_machine_index} locally start a {:?} transfer before the session owner propagated it",
                    transfer_mode
                )
            );

            for machine_index in 0..machine_count {
                let expected_transfer = if machine_index == 0 || machine_index == secondary_started_machine_index {
                    Some(match build_expected_transfer(machine_index) {
                        GbaSerialTransferRequest::Normal8 { send_data, .. } => GbaSerialTransferRequest::Normal8 {
                            send_data,
                            remaining_cycle_count: expected_remaining_cycle_count,
                            total_cycle_count: expected_cycle_count,
                        },
                        GbaSerialTransferRequest::Normal32 { send_data, .. } => GbaSerialTransferRequest::Normal32 {
                            send_data,
                            remaining_cycle_count: expected_remaining_cycle_count,
                            total_cycle_count: expected_cycle_count,
                        },
                        GbaSerialTransferRequest::Multiplayer { .. } => {
                            panic!("expected a normal transfer request for multi-machine normal start validation")
                        }
                    })
                } else {
                    None
                };

                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_same_step_completion_validation_test<ConfigureSession, ExpectedTransfer>(
    thread_name: &str,
    session_id: SessionId,
    step_cycle_count: u32,
    guest_start_bios: Vec<u8>,
    configure_session: ConfigureSession,
    expected_machine_0_transfer: ExpectedTransfer,
    expected_error_message: &str,
) where
    ConfigureSession: FnOnce(&mut GbaLinkedSession) + Send + 'static,
    ExpectedTransfer: FnOnce(&GbaLinkedSession) -> GbaSerialTransferRequest + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            configure_session(&mut session);

            let step_error = session.step(step_cycle_count).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(expected_machine_0_transfer(&session))
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_multiplayer_mode_mismatch_validation_test<ConfigureSession>(
    thread_name: &str,
    session_id: SessionId,
    machine_0_bios: Vec<u8>,
    configure_session: ConfigureSession,
    expected_machine_0_send_data: u16,
    expected_error_message: &str,
) where
    ConfigureSession: FnOnce(&mut GbaLinkedSession) + Send + 'static,
{
    let thread_name = thread_name.to_owned();
    let expected_error_message = expected_error_message.to_owned();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = vec![
                GbaProgramLoadRequest::new().with_bios_bytes(&machine_0_bios),
                GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
            ];
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            configure_session(&mut session);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(step_error.message(), expected_error_message);
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 0,
                    send_data: expected_machine_0_send_data,
                    remaining_cycle_count: active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
                    total_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_multiplayer_connected_count_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_image = if machine_index == 0 {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();
            let expected_connected_device_count = (send_data_values.len() - 1) as u8;
            let drifted_connected_device_count = expected_connected_device_count - 1;

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            session
                .set_serial_connected_device_count(mutated_machine_index, drifted_connected_device_count)
                .unwrap();

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session expected connected device count {expected_connected_device_count} for {} attached machines after machine 0 started a multiplayer transfer during machine stepping, but machine {mutated_machine_index} reported {drifted_connected_device_count}",
                    send_data_values.len()
                )
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count(),
                drifted_connected_device_count
            );
            assert_guest_started_multiplayer_transfer_remains_local_to_machine_0(
                &session,
                &send_data_values,
                Some(mutated_machine_index),
                None,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_multiplayer_duplicate_device_id_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_image = if machine_index == 0 {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            assert_eq!(
                session
                    .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
                    .unwrap(),
                duplicated_device_id
            );

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed duplicate multiplayer device id {duplicated_device_id} after machine 0 started a multiplayer transfer during machine stepping"
                )
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id(),
                duplicated_device_id
            );
            assert_guest_started_multiplayer_transfer_remains_local_to_machine_0(
                &session,
                &send_data_values,
                None,
                Some(mutated_machine_index),
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_multiplayer_out_of_range_device_id_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    mutated_machine_index: usize,
    out_of_range_device_id: u8,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_image = if machine_index == 0 {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            assert_eq!(
                session
                    .set_serial_multiplayer_device_id(mutated_machine_index, out_of_range_device_id)
                    .unwrap(),
                out_of_range_device_id
            );

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {} attached machines after machine 0 started a multiplayer transfer during machine stepping",
                    send_data_values.len()
                )
            );
            assert_eq!(
                session
                    .machine(mutated_machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id(),
                out_of_range_device_id
            );
            assert_guest_started_multiplayer_transfer_remains_local_to_machine_0(
                &session,
                &send_data_values,
                None,
                Some(mutated_machine_index),
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_multiplayer_owner_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    guest_started_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_image = if machine_index == guest_started_machine_index {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(guest_started_machine_index).unwrap());

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session cannot propagate a multiplayer transfer after machine stepping because machine {guest_started_machine_index} became active before machine 0"
                )
            );

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                let expected_transfer = if machine_index == guest_started_machine_index {
                    Some(GbaSerialTransferRequest::Multiplayer {
                        connected_device_count: (send_data_values.len() - 1) as u8,
                        device_id: machine_index as u8,
                        send_data: *send_data_value,
                        remaining_cycle_count: expected_cycle_count,
                        total_cycle_count: expected_cycle_count,
                    })
                } else {
                    None
                };

                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn assert_guest_started_multiplayer_transfer_remains_local_to_machine_0(
    session: &GbaLinkedSession,
    send_data_values: &[u16],
    connected_count_mutation_machine_index: Option<usize>,
    device_id_mutation_machine_index: Option<usize>,
) {
    let expected_connected_device_count = (send_data_values.len() - 1) as u8;

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let expected_transfer = if machine_index == 0 {
            let connected_device_count = if connected_count_mutation_machine_index == Some(0) {
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .connected_device_count()
            } else {
                expected_connected_device_count
            };
            let device_id = if device_id_mutation_machine_index == Some(0) {
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_device_id()
            } else {
                0
            };

            Some(GbaSerialTransferRequest::Multiplayer {
                connected_device_count,
                device_id,
                send_data: *send_data_value,
                remaining_cycle_count: active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
                total_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
            })
        } else {
            None
        };

        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            expected_transfer
        );
    }
}

fn run_multiple_guest_started_multiplayer_transfer_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    secondary_started_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let guest_start_bios = build_serial_control_write_test_bios(0x2082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let load_requests = send_data_values
                .iter()
                .enumerate()
                .map(|(machine_index, _)| {
                    let bios_image = if machine_index == 0 || machine_index == secondary_started_machine_index {
                        &guest_start_bios
                    } else {
                        &branch_to_self_bios
                    };

                    GbaProgramLoadRequest::new().with_bios_bytes(bios_image)
                })
                .collect::<Vec<_>>();
            let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                configure_multiplayer_port(&mut session, machine_index, *send_data_value, 0x2000);
            }

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                format!(
                    "gba linked session observed 2 active multiplayer transfers across {} attached machines after machine stepping; expected only machine 0 to be active before session propagation",
                    send_data_values.len()
                )
            );

            for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
                let expected_transfer = if machine_index == 0 || machine_index == secondary_started_machine_index {
                    Some(GbaSerialTransferRequest::Multiplayer {
                        connected_device_count: (send_data_values.len() - 1) as u8,
                        device_id: machine_index as u8,
                        send_data: *send_data_value,
                        remaining_cycle_count: expected_cycle_count,
                        total_cycle_count: expected_cycle_count,
                    })
                } else {
                    None
                };

                assert_eq!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap(),
                    expected_transfer
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
