use emulation_gba_loader::GbaProgramLoadRequest;
use emulation_gba_machine::GbaMachineBootPath;
use emulation_session_types::SessionId;

use super::super::{
    HeadlessGbaLinkedSessionAppliedProgramUpdate, HeadlessGbaLinkedSessionProgramMediaProvenance, HeadlessGbaLinkedSessionRunConfiguration,
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateScript,
};

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_loads_media_before_stepping() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-load-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(112);
            let driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0x01, 0x02, 0x03, 0x04]),
                    )
                    .into(),
                )
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match &run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
                    assert_eq!(applied_program_load_update.session_step_index(), 0);
                    assert_eq!(applied_program_load_update.console_index(), 0);
                    assert_eq!(applied_program_load_update.machine_load_report().boot_path(), GbaMachineBootPath::Multiboot);
                    assert_eq!(
                        applied_program_load_update.machine_media_provenance(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided
                    );
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(_) => panic!("expected a program load update"),
            }
            assert_eq!(run_outcome.machine_load_report_count(), 1);
            assert_eq!(run_outcome.machine_load_report(0).unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            assert_eq!(
                run_outcome.machine_media_provenance(0),
                Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
            );
            assert_eq!(run_outcome.session_step_count(), 1);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates_applies_clear_steps_after_earlier_blocked_host_work() {
    std::thread::Builder::new()
        .name("app-headless-gba-runner-program-clear-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(113);
            let multiboot_payload_bytes = [0x01, 0x02, 0x03, 0x04];
            let mut driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                session_id,
                &[GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)],
            )
            .unwrap();
            let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(HeadlessGbaLinkedSessionProgramClearStep::new(0, 1).into())
                .unwrap();

            driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap();

            let run_outcome = run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
                HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_session_step_count(2)
                    .with_elapsed_cycles_per_step(0),
                driver,
                program_update_script,
                HeadlessGbaLinkedSessionInputScript::default(),
                HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                HeadlessGbaLinkedSessionJoybusModeScript::default(),
                HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
                HeadlessGbaLinkedSessionJoybusPacketScript::default(),
            )
            .unwrap();

            assert_eq!(run_outcome.applied_program_update_count(), 1);
            match run_outcome.applied_program_updates()[0] {
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(applied_program_clear_update) => {
                    assert_eq!(applied_program_clear_update.session_step_index(), 1);
                    assert_eq!(applied_program_clear_update.console_index(), 0);
                }
                HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(_) => panic!("expected a program clear update"),
            }
            assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
            assert_eq!(run_outcome.session_step_count(), 2);
            assert!(run_outcome.machine_load_report(0).is_none());
            assert_eq!(run_outcome.machine_media_provenance(0), None);
        })
        .unwrap()
        .join()
        .unwrap();
}
