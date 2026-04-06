use super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_test_common::*;

pub(crate) fn run_guest_started_normal_8_later_completion_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    run_guest_started_normal_later_completion_success_test(normal_8_guest_started_transfer_session_test_config(), thread_name, session_id, send_data_values);
}

pub(crate) fn run_guest_started_normal_8_serial_irq_timing_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    run_guest_started_normal_serial_irq_timing_test(normal_8_guest_started_transfer_session_test_config(), thread_name, session_id, send_data_values);
}

pub(crate) fn run_guest_started_normal_8_later_completion_full_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
) {
    run_guest_started_normal_later_completion_full_disappearance_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_partial_disappearance_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    disappearing_machine_index: usize,
) {
    run_guest_started_normal_later_completion_partial_disappearance_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        disappearing_machine_index,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_request_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
    mutated_send_data: u8,
) {
    run_guest_started_normal_later_completion_request_mutation_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        mutated_machine_index,
        mutated_send_data,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_remaining_cycle_divergence_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    diverged_machine_index: usize,
) {
    run_guest_started_normal_later_completion_remaining_cycle_divergence_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        diverged_machine_index,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_cycle_count_mutation_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    mutated_machine_index: usize,
) {
    run_guest_started_normal_later_completion_cycle_count_mutation_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        mutated_machine_index,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_local_restart_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    restarted_machine_index: usize,
) {
    run_guest_started_normal_later_completion_local_restart_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        restarted_machine_index,
    );
}

pub(crate) fn run_guest_started_normal_8_later_completion_mode_switch_test(
    thread_name: &str,
    session_id: SessionId,
    send_data_values: &[u8],
    switched_machine_index: usize,
) {
    run_guest_started_normal_later_completion_mode_switch_test(
        normal_8_guest_started_transfer_session_test_config(),
        thread_name,
        session_id,
        send_data_values,
        switched_machine_index,
    );
}
