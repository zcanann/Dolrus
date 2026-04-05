use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

#[test]
fn step_rejects_primary_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-primary-guest-start-multiplayer-send-data-mutation-test",
        SessionId(313),
        &[0x1111, 0x2222],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 0, |session| {
                session.write_serial_multiplayer_send_data(0, 0x3333).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x3333
            );
        },
    );
}

#[test]
fn step_rejects_second_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(314),
        &[0x1111, 0x2222],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 1, |session| {
                session.write_serial_multiplayer_send_data(1, 0x3333).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x3333
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(390),
        &[0x1111, 0x2222, 0x3333],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 2, |session| {
                session.write_serial_multiplayer_send_data(2, 0x4444).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(2)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x4444
            );
        },
    );
}

#[test]
fn step_rejects_fourth_machine_send_data_mutation_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-send-data-mutation-test",
        SessionId(391),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| {
            build_guest_started_multiplayer_request_mutation_error_message(session, 3, |session| {
                session.write_serial_multiplayer_send_data(3, 0x5555).unwrap();
            })
        },
        |session| {
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_send_data(),
                0x5555
            );
        },
    );
}

#[test]
fn step_rejects_primary_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-primary-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(315),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 0, 0x2003),
        |session| {
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_0_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(0).unwrap()),
                active_multiplayer_cycle_count(session.machine(1).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(0).unwrap()));
        },
    );
}

#[test]
fn step_rejects_second_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(316),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 1, 0x2003),
        |session| {
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_1_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(1).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(1).unwrap()));
        },
    );
}

#[test]
fn step_rejects_third_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(392),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 2, 0x2003),
        |session| {
            let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_2_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(2).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(2).unwrap()));
        },
    );
}

#[test]
fn step_rejects_fourth_machine_transfer_cycle_count_reconfiguration_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-cycle-count-reconfiguration-test",
        SessionId(393),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_transfer_cycle_count_mutation_error_message(session, 3, 0x2003),
        |session| {
            let machine_3_state = session.machine(3).unwrap().serial_port_state().unwrap();
            let configured_transfer_cycle_count = machine_3_state.configured_transfer_cycle_count().unwrap();

            assert_eq!(
                active_multiplayer_cycle_count(session.machine(3).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert_ne!(configured_transfer_cycle_count, active_multiplayer_cycle_count(session.machine(3).unwrap()));
        },
    );
}

#[test]
fn step_rejects_primary_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-primary-guest-start-multiplayer-ready-state-drift-test",
        SessionId(317),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 0, false),
        |session| {
            assert!(
                !session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
            assert!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
        },
    );
}

#[test]
fn step_rejects_second_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(318),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 1, false),
        |session| {
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
            assert!(
                !session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready()
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(394),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 2, false),
        |session| {
            for machine_index in 0..3 {
                let multiplayer_ready = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready();

                if machine_index == 2 {
                    assert!(!multiplayer_ready);
                    continue;
                }

                assert!(multiplayer_ready);
            }
        },
    );
}

#[test]
fn step_rejects_fourth_machine_multiplayer_ready_state_drift_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-ready-state-drift-test",
        SessionId(395),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_ready_state_mutation_error_message(session, 3, false),
        |session| {
            for machine_index in 0..4 {
                let multiplayer_ready = session
                    .machine(machine_index)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .multiplayer_ready();

                if machine_index == 3 {
                    assert!(!multiplayer_ready);
                    continue;
                }

                assert!(multiplayer_ready);
            }
        },
    );
}

#[test]
fn step_rejects_primary_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-primary-guest-start-multiplayer-restart-test",
        SessionId(319),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 0),
        |session| {
            assert_eq!(session.machine(0).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
                active_multiplayer_cycle_count(session.machine(0).unwrap())
            );
            assert!(
                session
                    .machine(1)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );
        },
    );
}

#[test]
fn step_rejects_second_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-second-machine-guest-start-multiplayer-restart-test",
        SessionId(320),
        &[0x1111, 0x2222],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 1),
        |session| {
            assert_eq!(session.machine(1).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
                active_multiplayer_cycle_count(session.machine(1).unwrap())
            );
            assert!(
                session
                    .machine(0)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap()
                    .is_some()
            );
        },
    );
}

#[test]
fn step_rejects_third_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-three-machine-guest-start-multiplayer-restart-test",
        SessionId(396),
        &[0x1111, 0x2222, 0x3333],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 2),
        |session| {
            assert_eq!(session.machine(2).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()),
                active_multiplayer_cycle_count(session.machine(2).unwrap())
            );
            for machine_index in 0..2 {
                assert!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap()
                        .is_some()
                );
            }
        },
    );
}

#[test]
fn step_rejects_fourth_machine_locally_restarted_transfer_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_validation_test(
        "emulation-session-four-machine-guest-start-multiplayer-restart-test",
        SessionId(397),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        |session| build_guest_started_multiplayer_local_restart_error_message(session, 3),
        |session| {
            assert_eq!(session.machine(3).unwrap().serial_port_state().unwrap().mode(), GbaSerialMode::Multiplayer);
            assert_eq!(
                active_multiplayer_remaining_cycle_count(session.machine(3).unwrap()),
                active_multiplayer_cycle_count(session.machine(3).unwrap())
            );
            for machine_index in 0..3 {
                assert!(
                    session
                        .machine(machine_index)
                        .unwrap()
                        .active_serial_transfer()
                        .unwrap()
                        .is_some()
                );
            }
        },
    );
}

#[test]
fn step_rejects_primary_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-primary-guest-start-multiplayer-mode-switch-test",
        SessionId(321),
        &[0x1111, 0x2222],
        0,
    );
}

#[test]
fn step_rejects_second_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-second-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(322),
        &[0x1111, 0x2222],
        1,
    );
}

#[test]
fn step_rejects_third_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-three-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(398),
        &[0x1111, 0x2222, 0x3333],
        2,
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switch_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_mode_switch_test(
        "emulation-session-four-machine-guest-start-multiplayer-mode-switch-test",
        SessionId(399),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
    );
}

#[test]
fn step_rejects_primary_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-primary-guest-start-multiplayer-partial-disappearance-test",
        SessionId(323),
        &[0x1111, 0x2222],
        0,
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_second_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-second-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(324),
        &[0x1111, 0x2222],
        1,
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_third_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(400),
        &[0x1111, 0x2222, 0x3333],
        2,
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fourth_machine_partial_transfer_disappearance_before_guest_started_later_completion() {
    run_guest_started_multiplayer_later_completion_partial_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-partial-disappearance-test",
        SessionId(401),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        3,
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}

#[test]
fn step_rejects_fully_cleared_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-guest-start-multiplayer-full-disappearance-test",
        SessionId(325),
        &[0x1111, 0x2222],
        [0x1111, 0x2222, 0xFFFF, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_three_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-three-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(402),
        &[0x1111, 0x2222, 0x3333],
        [0x1111, 0x2222, 0x3333, 0xFFFF],
    );
}

#[test]
fn step_rejects_fully_cleared_four_machine_guest_started_multiplayer_transfer_before_later_completion() {
    run_guest_started_multiplayer_later_completion_fully_cleared_transfer_disappearance_test(
        "emulation-session-four-machine-guest-start-multiplayer-full-disappearance-test",
        SessionId(403),
        &[0x1111, 0x2222, 0x3333, 0x4444],
        [0x1111, 0x2222, 0x3333, 0x4444],
    );
}
