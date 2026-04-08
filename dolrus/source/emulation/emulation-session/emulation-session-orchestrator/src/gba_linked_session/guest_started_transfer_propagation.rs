use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use crate::{GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn coordinate_guest_started_serial_transfer_after_machine_step(
        &mut self,
        multiplayer_link_step_outcome: &mut GbaMultiplayerLinkStepOutcome,
        normal_link_step_outcome: &mut GbaNormalLinkStepOutcome,
    ) -> Result<(), DolrusError> {
        let post_step_serial_port_states = self.collect_serial_port_states()?;
        let active_transfers = post_step_serial_port_states
            .iter()
            .enumerate()
            .filter_map(|(machine_index, serial_port_state)| {
                serial_port_state
                    .active_transfer()
                    .map(|active_transfer| (machine_index, active_transfer))
            })
            .collect::<Vec<_>>();
        if active_transfers.is_empty() {
            return Ok(());
        }

        let active_transfer_mode = active_transfers[0].1.mode();
        for (machine_index, active_transfer) in active_transfers.iter().copied() {
            if active_transfer.mode() != active_transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session observed mixed active serial modes after machine stepping: machine {machine_index} reported {:?}, but the active transfer mode is {:?}",
                    active_transfer.mode(),
                    active_transfer_mode
                )));
            }
        }
        match active_transfers[0].1 {
            GbaSerialTransferRequest::Multiplayer { .. } => {
                self.propagate_guest_started_multiplayer_transfer(&post_step_serial_port_states, &active_transfers)?;
                multiplayer_link_step_outcome.record_propagated_master_transfer_start();
                Ok(())
            }
            GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                self.propagate_guest_started_normal_transfer(active_transfer_mode, &post_step_serial_port_states, &active_transfers)?;
                normal_link_step_outcome.record_propagated_primary_transfer_start();
                Ok(())
            }
        }
    }

    fn propagate_guest_started_multiplayer_transfer(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        self.validate_multiplayer_topology(
            serial_port_states,
            "after machine 0 started a multiplayer transfer during machine stepping",
            "after machine 0 started a multiplayer transfer during machine stepping",
        )?;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to be configured for multiplayer mode after machine 0 started a multiplayer transfer, but found {:?}",
                    serial_port_state.mode()
                )));
            }
        }

        if active_transfers.len() != 1 {
            return Err(DolrusError::new(format!(
                "gba linked session observed {} active multiplayer transfers across {machine_count} attached machines after machine stepping; expected only machine 0 to be active before session propagation",
                active_transfers.len()
            )));
        }

        let (active_machine_index, master_transfer) = active_transfers[0];
        let GbaSerialTransferRequest::Multiplayer {
            remaining_cycle_count,
            total_cycle_count,
            ..
        } = master_transfer
        else {
            return Err(DolrusError::new(
                "gba linked session attempted to propagate a non-multiplayer guest-started transfer through the multiplayer seam",
            ));
        };
        if active_machine_index != 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a multiplayer transfer after machine stepping because machine {active_machine_index} became active before machine 0"
            )));
        }
        let elapsed_transfer_cycle_count = total_cycle_count - remaining_cycle_count;

        for secondary_machine_index in 1..machine_count {
            self.machine_mut(secondary_machine_index)?
                .activate_secondary_multiplayer_transfer_with_cycle_count(total_cycle_count)?;
            if elapsed_transfer_cycle_count != 0 {
                self.machine_mut(secondary_machine_index)?
                    .advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        self.validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, total_cycle_count, remaining_cycle_count)
    }

    fn propagate_guest_started_normal_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        if machine_count < 2 {
            return Err(DolrusError::new(
                "gba linked session cannot coordinate a normal serial transfer with fewer than two attached machines",
            ));
        }

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot propagate a guest-started {:?} transfer because machine {machine_index} is configured for {:?}",
                    transfer_mode,
                    serial_port_state.mode()
                )));
            }
        }

        if active_transfers.len() != 1 {
            let unexpected_machine_index = active_transfers
                .iter()
                .find(|(machine_index, _)| *machine_index != 0)
                .map(|(machine_index, _)| *machine_index)
                .unwrap_or(1);
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {unexpected_machine_index} locally start a {:?} transfer before the session owner propagated it",
                transfer_mode
            )));
        }

        let (active_machine_index, primary_transfer) = active_transfers[0];
        if active_machine_index != 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer after machine stepping because machine {active_machine_index} became active before machine 0",
                transfer_mode
            )));
        }

        let (remaining_cycle_count, total_cycle_count) = match primary_transfer {
            GbaSerialTransferRequest::Normal8 {
                remaining_cycle_count,
                total_cycle_count,
                ..
            }
            | GbaSerialTransferRequest::Normal32 {
                remaining_cycle_count,
                total_cycle_count,
                ..
            } => (remaining_cycle_count, total_cycle_count),
            GbaSerialTransferRequest::Multiplayer { .. } => {
                return Err(DolrusError::new(
                    "gba linked session attempted to propagate a multiplayer transfer through the linked normal serial seam",
                ));
            }
        };
        if remaining_cycle_count == 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer after machine 0 completed its countdown within the same machine step",
                transfer_mode
            )));
        }

        let elapsed_transfer_cycle_count = total_cycle_count - remaining_cycle_count;

        for secondary_machine_index in 1..machine_count {
            self.machine_mut(secondary_machine_index)?
                .activate_secondary_normal_transfer(total_cycle_count)?;
            if elapsed_transfer_cycle_count != 0 {
                self.machine_mut(secondary_machine_index)?
                    .advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        self.validate_guest_started_transfer_alignment(transfer_mode, total_cycle_count, remaining_cycle_count)?;
        Ok(())
    }

    fn validate_guest_started_transfer_alignment(
        &self,
        transfer_mode: GbaSerialMode,
        expected_total_cycle_count: u32,
        expected_remaining_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for (machine_index, machine) in self.machines.iter().enumerate() {
            let current_active_transfer = machine.active_serial_transfer()?.ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose an active {:?} transfer after guest-start propagation",
                    transfer_mode
                ))
            })?;
            if current_active_transfer.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose an active {:?} transfer after guest-start propagation, but found {:?}",
                    transfer_mode,
                    current_active_transfer.mode()
                )));
            }
            if current_active_transfer.total_cycle_count() != expected_total_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} total cycle count {expected_total_cycle_count} after guest-start propagation, but found {}",
                    transfer_mode,
                    current_active_transfer.total_cycle_count()
                )));
            }
            if current_active_transfer.remaining_cycle_count() != expected_remaining_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} remaining cycle count {expected_remaining_cycle_count} after guest-start propagation, but found {}",
                    transfer_mode,
                    current_active_transfer.remaining_cycle_count()
                )));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferRequest};
    use emulation_session_types::SessionId;

    use crate::gba_linked_session_tests::gba_linked_session_test_support::{
        active_multiplayer_cycle_count, active_multiplayer_remaining_cycle_count, active_normal_cycle_count, active_normal_remaining_cycle_count,
        build_branch_to_self_test_bios, build_serial_control_write_test_bios, configure_multiplayer_port, configure_normal_8_port, configure_normal_32_port,
    };

    use super::GbaLinkedSession;

    #[test]
    fn guest_started_normal_8_alignment_rejects_secondary_transfer_disappearance() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-alignment-disappearance-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(671), GbaSerialMode::Normal8);

            session.write_serial_mode_control(1, 0xC000).unwrap();

            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Normal8 transfer after guest-start propagation"
            );
        });
    }

    #[test]
    fn guest_started_multiplayer_propagation_rejects_non_multiplayer_transfer_request() {
        run_guest_started_alignment_test("emulation-session-guest-start-multiplayer-seam-mismatch-test", || {
            let mut session = build_two_machine_multiplayer_configuration_session(SessionId(683));
            let serial_port_states = session.collect_serial_port_states().unwrap();
            let active_transfers = vec![(
                0,
                GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 64,
                    total_cycle_count: 64,
                },
            )];

            let propagation_error = session
                .propagate_guest_started_multiplayer_transfer(&serial_port_states, &active_transfers)
                .unwrap_err();

            assert_eq!(
                propagation_error.message(),
                "gba linked session attempted to propagate a non-multiplayer guest-started transfer through the multiplayer seam"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        });
    }

    #[test]
    fn guest_started_normal_8_propagation_rejects_single_machine_session() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-single-machine-test", || {
            let mut session = GbaLinkedSession::new(SessionId(684), 1).unwrap();
            configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
            let serial_port_states = session.collect_serial_port_states().unwrap();
            let active_transfers = vec![(
                0,
                GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 64,
                    total_cycle_count: 64,
                },
            )];

            let propagation_error = session
                .propagate_guest_started_normal_transfer(GbaSerialMode::Normal8, &serial_port_states, &active_transfers)
                .unwrap_err();

            assert_eq!(
                propagation_error.message(),
                "gba linked session cannot coordinate a normal serial transfer with fewer than two attached machines"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
        });
    }

    #[test]
    fn guest_started_normal_8_propagation_rejects_multiplayer_transfer_request() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-seam-mismatch-test", || {
            let mut session = build_two_machine_normal_configuration_session(SessionId(685), GbaSerialMode::Normal8);
            let serial_port_states = session.collect_serial_port_states().unwrap();
            let active_transfers = vec![(
                0,
                GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: 64,
                    total_cycle_count: 64,
                },
            )];

            let propagation_error = session
                .propagate_guest_started_normal_transfer(GbaSerialMode::Normal8, &serial_port_states, &active_transfers)
                .unwrap_err();

            assert_eq!(
                propagation_error.message(),
                "gba linked session attempted to propagate a multiplayer transfer through the linked normal serial seam"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        });
    }

    #[test]
    fn guest_started_normal_32_propagation_rejects_multiplayer_transfer_request() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-32-seam-mismatch-test", || {
            let mut session = build_two_machine_normal_configuration_session(SessionId(686), GbaSerialMode::Normal32);
            let serial_port_states = session.collect_serial_port_states().unwrap();
            let active_transfers = vec![(
                0,
                GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: 64,
                    total_cycle_count: 64,
                },
            )];

            let propagation_error = session
                .propagate_guest_started_normal_transfer(GbaSerialMode::Normal32, &serial_port_states, &active_transfers)
                .unwrap_err();

            assert_eq!(
                propagation_error.message(),
                "gba linked session attempted to propagate a multiplayer transfer through the linked normal serial seam"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        });
    }

    #[test]
    fn guest_started_normal_8_alignment_rejects_secondary_remaining_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-alignment-remaining-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(672), GbaSerialMode::Normal8);

            assert!(expected_remaining_cycle_count > 0);
            assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

            let actual_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8);
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Normal8 remaining cycle count {expected_remaining_cycle_count} after guest-start propagation, but found {actual_remaining_cycle_count}"
                )
            );
        });
    }

    #[test]
    fn guest_started_normal_8_alignment_rejects_secondary_wrong_mode() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-alignment-wrong-mode-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(677), GbaSerialMode::Normal8);

            replace_secondary_with_active_normal_transfer(
                &mut session,
                GbaSerialMode::Normal32,
                expected_total_cycle_count,
                expected_remaining_cycle_count,
            );

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Normal8 transfer after guest-start propagation, but found Normal32"
            );
        });
    }

    #[test]
    fn guest_started_normal_8_alignment_rejects_secondary_total_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-8-alignment-total-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(678), GbaSerialMode::Normal8);
            let actual_total_cycle_count = expected_total_cycle_count + 32;

            replace_secondary_with_active_normal_transfer(&mut session, GbaSerialMode::Normal8, actual_total_cycle_count, expected_remaining_cycle_count);

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Normal8 total cycle count {expected_total_cycle_count} after guest-start propagation, but found {actual_total_cycle_count}"
                )
            );
        });
    }

    #[test]
    fn guest_started_normal_32_alignment_rejects_secondary_transfer_disappearance() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-32-alignment-disappearance-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(673), GbaSerialMode::Normal32);

            session.write_serial_mode_control(1, 0xC000).unwrap();

            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal32, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Normal32 transfer after guest-start propagation"
            );
        });
    }

    #[test]
    fn guest_started_normal_32_alignment_rejects_secondary_remaining_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-32-alignment-remaining-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(674), GbaSerialMode::Normal32);

            assert!(expected_remaining_cycle_count > 0);
            assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

            let actual_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32);
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal32, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Normal32 remaining cycle count {expected_remaining_cycle_count} after guest-start propagation, but found {actual_remaining_cycle_count}"
                )
            );
        });
    }

    #[test]
    fn guest_started_normal_32_alignment_rejects_secondary_wrong_mode() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-32-alignment-wrong-mode-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(679), GbaSerialMode::Normal32);

            replace_secondary_with_active_normal_transfer(&mut session, GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count);

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal32, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Normal32 transfer after guest-start propagation, but found Normal8"
            );
        });
    }

    #[test]
    fn guest_started_normal_32_alignment_rejects_secondary_total_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-normal-32-alignment-total-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) =
                build_two_machine_guest_started_normal_session(SessionId(680), GbaSerialMode::Normal32);
            let actual_total_cycle_count = expected_total_cycle_count + 64;

            replace_secondary_with_active_normal_transfer(&mut session, GbaSerialMode::Normal32, actual_total_cycle_count, expected_remaining_cycle_count);

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Normal32, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Normal32 total cycle count {expected_total_cycle_count} after guest-start propagation, but found {actual_total_cycle_count}"
                )
            );
        });
    }

    #[test]
    fn guest_started_multiplayer_alignment_rejects_secondary_transfer_disappearance() {
        run_guest_started_alignment_test("emulation-session-guest-start-multiplayer-alignment-disappearance-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) = build_two_machine_guest_started_multiplayer_session(SessionId(675));

            session.write_serial_mode_control(1, 0xC000).unwrap();

            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Multiplayer transfer after guest-start propagation"
            );
        });
    }

    #[test]
    fn guest_started_multiplayer_alignment_rejects_secondary_wrong_mode() {
        run_guest_started_alignment_test("emulation-session-guest-start-multiplayer-alignment-wrong-mode-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) = build_two_machine_guest_started_multiplayer_session(SessionId(681));

            replace_secondary_with_active_normal_transfer(&mut session, GbaSerialMode::Normal8, expected_total_cycle_count, expected_remaining_cycle_count);

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                "gba linked session expected machine 1 to expose an active Multiplayer transfer after guest-start propagation, but found Normal8"
            );
        });
    }

    #[test]
    fn guest_started_multiplayer_alignment_rejects_secondary_total_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-multiplayer-alignment-total-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) = build_two_machine_guest_started_multiplayer_session(SessionId(682));
            session.write_serial_mode_control(1, 0xC000).unwrap();
            session.write_serial_mode_control(1, 0x0000).unwrap();
            session.write_serial_multiplayer_send_data(1, 0x2222).unwrap();
            session.write_serial_control(1, 0x2083).unwrap();

            let actual_total_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());
            assert_ne!(actual_total_cycle_count, expected_total_cycle_count);

            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Multiplayer total cycle count {expected_total_cycle_count} after guest-start propagation, but found {actual_total_cycle_count}"
                )
            );
        });
    }

    #[test]
    fn guest_started_multiplayer_alignment_rejects_secondary_remaining_cycle_drift() {
        run_guest_started_alignment_test("emulation-session-guest-start-multiplayer-alignment-remaining-cycle-drift-test", || {
            let (mut session, expected_total_cycle_count, expected_remaining_cycle_count) = build_two_machine_guest_started_multiplayer_session(SessionId(676));

            assert!(expected_remaining_cycle_count > 0);
            assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

            let actual_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(1).unwrap());
            let validation_error = session
                .validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, expected_total_cycle_count, expected_remaining_cycle_count)
                .unwrap_err();

            assert_eq!(
                validation_error.message(),
                format!(
                    "gba linked session expected machine 1 to expose Multiplayer remaining cycle count {expected_remaining_cycle_count} after guest-start propagation, but found {actual_remaining_cycle_count}"
                )
            );
        });
    }

    fn run_guest_started_alignment_test<TestBody>(
        thread_name: &str,
        test_body: TestBody,
    ) where
        TestBody: FnOnce() + Send + 'static,
    {
        std::thread::Builder::new()
            .name(thread_name.to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(test_body)
            .unwrap()
            .join()
            .unwrap();
    }

    fn build_two_machine_guest_started_normal_session(
        session_id: SessionId,
        transfer_mode: GbaSerialMode,
    ) -> (GbaLinkedSession, u32, u32) {
        let guest_start_bios = build_serial_control_write_test_bios(match transfer_mode {
            GbaSerialMode::Normal8 => 0x4082,
            GbaSerialMode::Normal32 => 0x5082,
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {
                panic!("expected a guest-start normal transfer mode")
            }
        });
        let branch_to_self_bios = build_branch_to_self_test_bios();
        let load_requests = vec![
            GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
            GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
        ];
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        match transfer_mode {
            GbaSerialMode::Normal8 => {
                configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
                configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            }
            GbaSerialMode::Normal32 => {
                configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5000);
                configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            }
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {
                panic!("expected a guest-start normal transfer mode")
            }
        }

        let guest_start_step_cycle_count = match transfer_mode {
            GbaSerialMode::Normal8 => 32,
            GbaSerialMode::Normal32 => 64,
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {
                panic!("expected a guest-start normal transfer mode")
            }
        };

        session.step(guest_start_step_cycle_count).unwrap();

        let expected_total_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), transfer_mode);
        let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), transfer_mode);

        assert_eq!(
            active_normal_cycle_count(session.machine(1).unwrap(), transfer_mode),
            expected_total_cycle_count
        );
        assert_eq!(
            active_normal_remaining_cycle_count(session.machine(1).unwrap(), transfer_mode),
            expected_remaining_cycle_count
        );

        (session, expected_total_cycle_count, expected_remaining_cycle_count)
    }

    fn build_two_machine_guest_started_multiplayer_session(session_id: SessionId) -> (GbaLinkedSession, u32, u32) {
        let guest_start_bios = build_serial_control_write_test_bios(0x2082);
        let branch_to_self_bios = build_branch_to_self_test_bios();
        let load_requests = vec![
            GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
            GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
        ];
        let mut session = GbaLinkedSession::from_program_load_requests(session_id, &load_requests).unwrap();

        configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
        configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

        session.step(64).unwrap();

        let expected_total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
        let expected_remaining_cycle_count = active_multiplayer_remaining_cycle_count(session.machine(0).unwrap());

        assert_eq!(active_multiplayer_cycle_count(session.machine(1).unwrap()), expected_total_cycle_count);
        assert_eq!(
            active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()),
            expected_remaining_cycle_count
        );

        (session, expected_total_cycle_count, expected_remaining_cycle_count)
    }

    fn build_two_machine_multiplayer_configuration_session(session_id: SessionId) -> GbaLinkedSession {
        let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

        configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
        configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);

        session
    }

    fn build_two_machine_normal_configuration_session(
        session_id: SessionId,
        transfer_mode: GbaSerialMode,
    ) -> GbaLinkedSession {
        let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

        match transfer_mode {
            GbaSerialMode::Normal8 => {
                configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
                configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            }
            GbaSerialMode::Normal32 => {
                configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5000);
                configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            }
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {
                panic!("expected a normal transfer mode")
            }
        }

        session
    }

    fn replace_secondary_with_active_normal_transfer(
        session: &mut GbaLinkedSession,
        transfer_mode: GbaSerialMode,
        total_cycle_count: u32,
        expected_remaining_cycle_count: u32,
    ) {
        match transfer_mode {
            GbaSerialMode::Normal8 => configure_normal_8_port(session, 1, 0x22, 0x4000),
            GbaSerialMode::Normal32 => configure_normal_32_port(session, 1, 0x5566_7788, 0x5000),
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {
                panic!("expected a normal transfer mode")
            }
        }

        session
            .activate_secondary_normal_transfer(1, total_cycle_count)
            .unwrap();
        let elapsed_cycle_count = total_cycle_count - expected_remaining_cycle_count;
        assert!(
            !session
                .advance_serial_transfer_cycles(1, elapsed_cycle_count)
                .unwrap()
        );
    }
}
