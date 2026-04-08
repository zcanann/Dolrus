use super::super::super::gba_linked_session_test_support::*;

macro_rules! generate_multiplayer_guest_execution_validation_tests {
    (
        $(
            $test_name:ident => {
                runner: $runner:path,
                thread_name: $thread_name:expr,
                session_id: $session_id:expr,
                send_data_values: $send_data_values:expr,
                machine_index: $machine_index:expr
                $(
                    ,
                    extra_args: ($($extra_arg:expr),* $(,)?)
                )?
                $(,)?
            }
        ),+ $(,)?
    ) => {
        $(
            #[test]
            fn $test_name() {
                $runner(
                    $thread_name,
                    $session_id,
                    $send_data_values,
                    $machine_index
                    $(, $($extra_arg),*)?
                );
            }
        )+
    };
}

pub(super) use generate_multiplayer_guest_execution_validation_tests;

pub(super) const TWO_MACHINE_SEND_DATA: [u16; 2] = [0x1111, 0x2222];
pub(super) const THREE_MACHINE_SEND_DATA: [u16; 3] = [0x1111, 0x2222, 0x3333];
pub(super) const FOUR_MACHINE_SEND_DATA: [u16; 4] = [0x1111, 0x2222, 0x3333, 0x4444];

pub(super) const TWO_MACHINE_MUTATED_SEND_DATA: u16 = 0x4444;
pub(super) const THREE_MACHINE_MUTATED_SEND_DATA: u16 = 0x4444;
pub(super) const FOUR_MACHINE_MUTATED_SEND_DATA: u16 = 0x5555;

pub(super) fn run_guest_execution_validation_test(
    thread_name: String,
    test_body: impl FnOnce() + Send + 'static,
) {
    std::thread::Builder::new()
        .name(thread_name)
        .stack_size(8 * 1024 * 1024)
        .spawn(test_body)
        .unwrap()
        .join()
        .unwrap();
}

pub(super) fn build_multiplayer_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
    target_machine_index: usize,
    target_machine_bios: &[u8],
) -> GbaLinkedSession {
    let branch_to_self_bios = build_branch_to_self_test_bios();
    let program_load_requests = send_data_values
        .iter()
        .enumerate()
        .map(|(machine_index, _)| {
            let bios_bytes = if machine_index == target_machine_index {
                target_machine_bios
            } else {
                &branch_to_self_bios
            };

            GbaProgramLoadRequest::new().with_bios_bytes(bios_bytes)
        })
        .collect::<Vec<_>>();
    let mut session = GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap();

    configure_multiplayer_session_ports(&mut session, send_data_values);

    session
}

pub(super) fn build_prepared_secondary_multiplayer_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
    guest_machine_index: usize,
    guest_machine_bios: &[u8],
) -> GbaLinkedSession {
    let mut session = build_multiplayer_validation_session(session_id, send_data_values, guest_machine_index, guest_machine_bios);

    for secondary_machine_index in 1..send_data_values.len() {
        session
            .activate_secondary_multiplayer_transfer(secondary_machine_index)
            .unwrap();
    }

    session
}

fn configure_multiplayer_session_ports(
    session: &mut GbaLinkedSession,
    send_data_values: &[u16],
) {
    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(session, machine_index, *send_data_value, serial_control_value);
    }
}
