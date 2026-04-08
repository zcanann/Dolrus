use super::super::super::gba_linked_session_test_support::*;

macro_rules! generate_prepared_normal_guest_execution_validation_tests {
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

pub(super) use generate_prepared_normal_guest_execution_validation_tests;

pub(super) const TWO_MACHINE_NORMAL_8_SEND_DATA: [u8; 2] = [0x11, 0x22];
pub(super) const THREE_MACHINE_NORMAL_8_SEND_DATA: [u8; 3] = [0x11, 0x22, 0x33];
pub(super) const FOUR_MACHINE_NORMAL_8_SEND_DATA: [u8; 4] = [0x11, 0x22, 0x33, 0x44];

pub(super) const TWO_MACHINE_NORMAL_32_SEND_DATA: [u32; 2] = [0x1122_3344, 0x5566_7788];
pub(super) const THREE_MACHINE_NORMAL_32_SEND_DATA: [u32; 3] = [0x1122_3344, 0x5566_7788, 0x99AA_BBCC];
pub(super) const FOUR_MACHINE_NORMAL_32_SEND_DATA: [u32; 4] = [0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00];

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

pub(super) fn build_bios_images_with_target_bios(
    machine_count: usize,
    target_machine_index: usize,
    target_bios: Vec<u8>,
) -> Vec<Vec<u8>> {
    let branch_to_self_bios = build_branch_to_self_test_bios();
    (0..machine_count)
        .map(|machine_index| {
            if machine_index == target_machine_index {
                target_bios.clone()
            } else {
                branch_to_self_bios.clone()
            }
        })
        .collect()
}

pub(super) fn configure_prepared_normal_8_session_ports(
    session: &mut GbaLinkedSession,
    send_data_by_machine: &[u8],
) {
    for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
        let serial_control = if machine_index == 0 { 0x4082 } else { 0x4000 };
        configure_normal_8_port(session, machine_index, *send_data, serial_control);
    }
}

pub(super) fn configure_prepared_normal_32_session_ports(
    session: &mut GbaLinkedSession,
    send_data_by_machine: &[u32],
) {
    for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
        let serial_control = if machine_index == 0 { 0x5082 } else { 0x5000 };
        configure_normal_32_port(session, machine_index, *send_data, serial_control);
    }
}

pub(super) fn assert_prepared_normal_8_transfer_states(
    session: &GbaLinkedSession,
    send_data_by_machine: &[u8],
    missing_machine_index: Option<usize>,
) {
    for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
        let machine = session.machine(machine_index).unwrap();

        if Some(machine_index) == missing_machine_index {
            assert_eq!(machine.active_serial_transfer().unwrap(), None);
            continue;
        }

        assert_eq!(
            machine.active_serial_transfer().unwrap(),
            Some(GbaSerialTransferRequest::Normal8 {
                send_data: *send_data,
                remaining_cycle_count: 0,
                total_cycle_count: 64,
            })
        );
    }
}

pub(super) fn assert_prepared_normal_32_transfer_states(
    session: &GbaLinkedSession,
    send_data_by_machine: &[u32],
    missing_machine_index: Option<usize>,
) {
    for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
        let machine = session.machine(machine_index).unwrap();

        if Some(machine_index) == missing_machine_index {
            assert_eq!(machine.active_serial_transfer().unwrap(), None);
            continue;
        }

        assert_eq!(
            machine.active_serial_transfer().unwrap(),
            Some(GbaSerialTransferRequest::Normal32 {
                send_data: *send_data,
                remaining_cycle_count: 192,
                total_cycle_count: 256,
            })
        );
    }
}

pub(super) fn assert_completed_normal_32_transfer_states(
    session: &GbaLinkedSession,
    send_data_by_machine: &[u32],
) {
    for (machine_index, send_data) in send_data_by_machine.iter().enumerate() {
        let machine = session.machine(machine_index).unwrap();

        assert_eq!(
            machine.active_serial_transfer().unwrap(),
            Some(GbaSerialTransferRequest::Normal32 {
                send_data: *send_data,
                remaining_cycle_count: 0,
                total_cycle_count: 256,
            })
        );
    }
}
