use super::super::super::super::gba_linked_session_test_support::*;
use super::super::super::guest_execution_validation_test_matrix::*;
use super::super::guest_execution_validation_test_support::*;

generate_multiplayer_guest_execution_validation_tests! {
    step_rejects_session_owner_prepared_multiplayer_mode_switches_after_coordination_was_prepared => {
        runner: run_prepared_owner_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-mode-mutation-test",
        session_id: SessionId(133),
        send_data_values: &TWO_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_mode_switches_after_coordination_was_prepared_in_three_machine_sessions => {
        runner: run_prepared_owner_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-owner-three-machine-mode-mutation-test",
        session_id: SessionId(605),
        send_data_values: &THREE_MACHINE_SEND_DATA,
        machine_index: 0,
    },
    step_rejects_session_owner_prepared_multiplayer_mode_switches_after_coordination_was_prepared_in_four_machine_sessions => {
        runner: run_prepared_owner_multiplayer_mode_switch_validation_test,
        thread_name: "emulation-session-multiplayer-owner-four-machine-mode-mutation-test",
        session_id: SessionId(606),
        send_data_values: &FOUR_MACHINE_SEND_DATA,
        machine_index: 0,
    },
}

fn run_prepared_owner_multiplayer_mode_switch_validation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u16],
    switched_machine_index: usize,
) {
    let thread_name = thread_name.to_owned();
    let send_data_values = send_data_values.to_vec();

    run_guest_execution_validation_test(thread_name, move || {
        let joybus_mode_bios = build_serial_mode_control_write_test_bios(0xC000);
        let mut session = build_multiplayer_validation_session(session_id, &send_data_values, switched_machine_index, &joybus_mode_bios);

        let step_error = session.step(64).unwrap_err();

        assert_eq!(
            step_error.message(),
            format!(
                "gba linked session observed machine {switched_machine_index} switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            )
        );

        for machine_index in 0..send_data_values.len() {
            assert_eq!(
                session
                    .machine(machine_index)
                    .unwrap()
                    .active_serial_transfer()
                    .unwrap(),
                None
            );
        }
    });
}
