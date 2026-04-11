use crate::headless_app_command::HeadlessAppOutputDetail;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_frame_output_formatter::format_completed_frame_publication_batch_lines;
use crate::headless_gba_linked_session_input_output_formatter::format_applied_input_update_line;
use crate::headless_gba_linked_session_joybus_output_formatter::{
    format_applied_joybus_host_transfer_update_batch_lines, format_applied_joybus_mode_update_batch_lines, format_applied_joybus_packet_update_batch_lines,
    format_blocked_joybus_host_work_batch_lines, format_serviced_joybus_command_batch_lines, format_waited_joybus_host_work_line,
};
use crate::headless_gba_linked_session_program_media_output_formatter::{
    format_applied_program_update_line, format_cartridge_save_writeback_line, format_final_machine_execution_diagnostic_lines, format_final_machine_media_line,
    format_machine_load_report_line,
};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunMode, HeadlessGbaLinkedSessionRunOutcome};

pub fn format_gba_linked_session_run_output(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    output_detail: HeadlessAppOutputDetail,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
) -> String {
    let summary_line = format_run_summary(run_mode, run_outcome, writeback_reports.len());

    if !output_detail.includes_detail_lines() {
        return summary_line;
    }

    let detail_lines = format_detailed_report(run_outcome, writeback_reports, output_detail.includes_frame_publication_lines());
    if detail_lines.is_empty() {
        return format!("{summary_line}\nreport-detail none");
    }

    format!("{summary_line}\n{}", detail_lines.join("\n"))
}

fn format_run_summary(
    run_mode: HeadlessGbaLinkedSessionRunMode,
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    cartridge_save_writeback_count: usize,
) -> String {
    let summary_view = run_outcome.summary_view();
    let run_label = match run_mode {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount { .. }
        | HeadlessGbaLinkedSessionRunMode::UntilVisibleFramePublicationCount { .. } => "Dolrus headless linked-session run completed",
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { .. } => "Dolrus headless linked-session step batch completed",
        HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount { .. } => "Dolrus headless linked-session JoyBus host-work wait completed",
    };
    let completion_target_reached = summary_view.termination() != HeadlessGbaLinkedSessionRunTermination::MaxSessionStepCountReached;

    format!(
        "{}. Completion target reached: {}. GBA consoles: {}. Program load reports: {}. Applied program updates: {}. Applied input updates: {}. Applied JoyBus mode updates: {}. Applied JoyBus host transfer updates: {}. Applied JoyBus packet updates: {}. Published frames: {}. Serviced JoyBus commands: {}. Blocked JoyBus waits: {}. Session steps: {}. First frame index: {}. Last frame index: {}. First frame scanlines: {}. Cartridge save write-backs: {}.",
        run_label,
        if completion_target_reached { "yes" } else { "no" },
        summary_view.attached_console_count(),
        summary_view.program_load_report_count(),
        summary_view.applied_program_update_count(),
        summary_view.applied_input_update_count(),
        summary_view.applied_joybus_mode_update_count(),
        summary_view.applied_joybus_host_transfer_update_count(),
        summary_view.applied_joybus_packet_update_count(),
        summary_view.completed_frame_publication_count(),
        summary_view.serviced_joybus_command_count(),
        summary_view.blocked_joybus_wait_count(),
        summary_view.session_step_count(),
        format_optional_u64(summary_view.first_frame_index()),
        format_optional_u64(summary_view.last_frame_index()),
        format_optional_u16(summary_view.first_frame_captured_scanline_count()),
        cartridge_save_writeback_count,
    )
}

fn format_detailed_report(
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
    include_frame_publication_lines: bool,
) -> Vec<String> {
    let mut detail_lines = Vec::new();
    let step_writeback_count = writeback_reports.partition_point(|writeback_report| writeback_report.session_step_index().is_some());
    let (mut remaining_step_writeback_reports, final_writeback_reports) = writeback_reports.split_at(step_writeback_count);

    for (console_index, machine_load_report) in run_outcome.initial_machine_load_reports() {
        detail_lines.push(format_machine_load_report_line(
            run_outcome.session_id(),
            console_index,
            machine_load_report,
            run_outcome.initial_machine_media_provenance(console_index),
            run_outcome.initial_machine_cartridge_rom_source_path(console_index),
        ));
    }

    if include_frame_publication_lines {
        for completed_frame_publication_batch_report in run_outcome.pre_run_completed_frame_publication_batch_reports() {
            detail_lines.extend(format_completed_frame_publication_batch_lines(completed_frame_publication_batch_report));
        }
    }

    for (session_step_index, session_step_view) in run_outcome.session_step_views().enumerate() {
        let (step_writeback_reports, still_remaining_step_writeback_reports) =
            split_session_step_prefix(remaining_step_writeback_reports, session_step_index, |writeback_report| {
                writeback_report.session_step_index().unwrap_or(usize::MAX)
            });
        remaining_step_writeback_reports = still_remaining_step_writeback_reports;

        detail_lines.extend(
            step_writeback_reports
                .iter()
                .map(|writeback_report| format_cartridge_save_writeback_line(run_outcome.session_id(), writeback_report)),
        );

        for applied_program_update in session_step_view.applied_program_updates() {
            detail_lines.push(format_applied_program_update_line(run_outcome.session_id(), applied_program_update));
        }

        for applied_input_update in session_step_view.applied_input_updates() {
            detail_lines.push(format_applied_input_update_line(run_outcome.session_id(), applied_input_update));
        }

        detail_lines.extend(format_applied_joybus_mode_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_mode_updates(),
        ));

        detail_lines.extend(format_applied_joybus_host_transfer_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_host_transfer_updates(),
        ));

        detail_lines.extend(format_applied_joybus_packet_update_batch_lines(
            run_outcome.session_id(),
            session_step_view.applied_joybus_packet_updates(),
        ));

        for blocked_joybus_host_work_report in session_step_view.blocked_joybus_host_work_reports() {
            detail_lines.push(format_waited_joybus_host_work_line(
                blocked_joybus_host_work_report,
                session_step_view.completed_frame_publication_count(),
            ));
            detail_lines.extend(format_blocked_joybus_host_work_batch_lines(blocked_joybus_host_work_report));
            detail_lines.extend(format_serviced_joybus_command_batch_lines(blocked_joybus_host_work_report));
        }

        if include_frame_publication_lines {
            for completed_frame_publication_batch_report in session_step_view.completed_frame_publication_batch_reports() {
                detail_lines.extend(format_completed_frame_publication_batch_lines(completed_frame_publication_batch_report));
            }
        }
    }

    for final_machine_media_view in run_outcome.final_machine_media_views() {
        detail_lines.push(format_final_machine_media_line(run_outcome.session_id(), final_machine_media_view));
        detail_lines.extend(format_final_machine_execution_diagnostic_lines(
            run_outcome.session_id(),
            final_machine_media_view,
        ));
    }
    detail_lines.extend(
        final_writeback_reports
            .iter()
            .map(|writeback_report| format_cartridge_save_writeback_line(run_outcome.session_id(), writeback_report)),
    );

    detail_lines
}

fn format_optional_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn format_optional_u16(value: Option<u16>) -> String {
    value.map_or_else(|| "none".to_owned(), |value| value.to_string())
}

fn split_session_step_prefix<Item>(
    items: &[Item],
    session_step_index: usize,
    step_index_for_item: impl Fn(&Item) -> usize,
) -> (&[Item], &[Item]) {
    let matching_prefix_count = items.partition_point(|item| step_index_for_item(item) == session_step_index);
    items.split_at(matching_prefix_count)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use common_errors::DolrusError;
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_gba_machine::GbaMachine;
    use emulation_session_orchestrator::{
        GbaLinkedSession, GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
        GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    };
    use emulation_session_types::SessionId;
    use emulation_session_types::{ConsoleHandle, ConsoleKind};

    use super::format_gba_linked_session_run_output;
    use crate::headless_app_command::HeadlessAppOutputDetail;
    use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
    use crate::headless_gba_linked_session_joybus_bootstrap::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrap,
    };
    use crate::headless_gba_linked_session_joybus_host_transfer_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
        HeadlessGbaLinkedSessionJoybusHostTransferStep,
    };
    use crate::headless_gba_linked_session_joybus_mode_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
    };
    use crate::headless_gba_linked_session_joybus_packet_script::{
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript,
    };
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
    use crate::headless_gba_linked_session_program_load_files::{HeadlessGbaLinkedSessionProgramLoadFiles, HeadlessOwnedGbaProgramLoadRequest};
    use crate::headless_gba_linked_session_program_update_script::{HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateScript};
    use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunTermination;
    use crate::headless_gba_linked_session_runner::{
        HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode, HeadlessGbaLinkedSessionRunOutcome,
        run_gba_linked_session_driver_on_emulation_thread, run_gba_linked_session_driver_on_emulation_thread_with_input_script,
        run_gba_linked_session_on_emulation_thread, run_gba_linked_session_program_load_requests_on_emulation_thread,
        run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates,
        run_gba_linked_session_program_load_requests_with_owner_configuration, run_gba_linked_session_with_driver,
        run_gba_linked_session_with_driver_and_scripts, run_gba_linked_session_with_owner_configuration,
    };
    use crate::headless_gba_test_media::{
        build_boktai_test_cartridge_rom, build_branch_to_self_multiboot_payload, build_branch_to_self_test_bios, build_test_cartridge_rom,
    };

    #[test]
    fn summary_only_output_stays_single_line() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::SummaryOnly,
            &run_outcome,
            &[],
        );

        assert!(!formatted_output.contains('\n'));
        assert!(formatted_output.contains("Program load reports: 0."));
        assert!(formatted_output.contains("Applied input updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus mode updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus host transfer updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
        assert!(formatted_output.contains("Blocked JoyBus waits: 0."));
        assert!(formatted_output.contains("Cartridge save write-backs: 0."));
    }

    #[test]
    fn summary_output_includes_cartridge_save_writeback_count_from_formatter_input() {
        let run_outcome =
            run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0))
                .unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_target_completed_frame_publication_count(0)
                .run_mode(),
            HeadlessAppOutputDetail::SummaryOnly,
            &run_outcome,
            &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                0,
                None,
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                "C:/captures/console-0.sav".to_owned(),
                0x8000,
            )],
        );

        assert!(formatted_output.contains("Cartridge save write-backs: 1."));
    }

    #[test]
    fn diagnostic_output_omits_completed_frame_publication_lines_but_keeps_final_diagnostics() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::DiagnosticReport,
            &run_outcome,
            &[],
        );

        assert!(formatted_output.contains("Published frames: 1."));
        assert!(!formatted_output.contains("\nframe-publication-batch "));
        assert!(!formatted_output.contains("\nframe-publication "));
        assert!(formatted_output.contains("\nfinal-media session=0 console=0 kind=GameBoyAdvance"));
        assert!(formatted_output.contains("display(dispcnt=0x0080,mode=0,frame=0,blank=1"));
    }

    #[test]
    fn detailed_output_lists_final_media_lines_for_blank_sessions() {
        let run_outcome =
            run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0))
                .unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_target_completed_frame_publication_count(0)
                .run_mode(),
            HeadlessAppOutputDetail::DetailedReport,
            &run_outcome,
            &[],
        );

        assert!(
            formatted_output.contains(
                "\nfinal-media session=0 console=0 kind=GameBoyAdvance boot=none firmware=none cartridge=none source=none cartridge-source-path=none"
            )
        );
        assert!(formatted_output.contains("display(dispcnt=0x0080,mode=0,frame=0,blank=1,bg=0000,obj=0,win=000,backdrop=0x0000,dispstat=0x0000,vcount=0)"));
        assert!(formatted_output.contains("cpu(exec=0,pc=none,mode=Arm,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none)"));
        assert!(formatted_output.contains("irq(ime=0x0000,ie=0x0000,if=0x0000,postflg=0x00)"));
    }

    #[test]
    fn detailed_output_lists_collected_final_cartridge_hardware_state() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-final-hardware-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(99);
                let boktai_rom_bytes = build_boktai_test_cartridge_rom(0x0002_0000);
                let mut machine = GbaMachine::new().unwrap();
                machine.load_cartridge_rom_bytes(&boktai_rom_bytes).unwrap();
                machine.provision_cartridge_light_sensor(true).unwrap();
                let linked_session_driver =
                    HeadlessGbaLinkedSessionDriver::from_linked_session(GbaLinkedSession::from_machines(session_id, vec![machine]).unwrap());
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_completed_frame_publication_count(0);
                let run_outcome = run_gba_linked_session_with_driver(configuration, linked_session_driver).unwrap();

                let formatted_output =
                    format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);

                assert!(formatted_output.contains("\nfinal-media session=99 console=0 kind=GameBoyAdvance"));
                assert!(formatted_output.contains("provisioned_hardware=LightSensor"));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_lists_completed_frame_publication_lines() {
        let run_outcome = run_gba_linked_session_on_emulation_thread(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        let formatted_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessAppOutputDetail::DetailedReport,
            &run_outcome,
            &[],
        );

        assert!(formatted_output.contains("\nframe-publication-batch session=0 step=0 completed-frame-publications=1 consoles=1 digest=0x"));
        assert!(
            formatted_output
                .contains("\nframe-publication session=0 step=0 console=0 kind=GameBoyAdvance handoffs=1 frame=0 scanlines=160 digest=0x9D9C62FF4FAB0445")
        );
    }

    #[test]
    fn detailed_output_lists_machine_load_report_lines_for_loaded_sessions() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(91);
                let temporary_directory = create_temporary_media_directory("output-load-report");
                let bios_file_path = temporary_directory.join("console-0-bios.bin");
                let cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let multiboot_file_path = temporary_directory.join("console-2.mb");

                fs::write(&bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_completed_frame_publication_count(0);
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(2, multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(configuration, owned_program_load_requests).unwrap();

                let formatted_output = format_gba_linked_session_run_output(
                    configuration.run_mode(),
                    HeadlessAppOutputDetail::DetailedReport,
                    &run_outcome,
                    &[],
                );

                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied input updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
                assert!(formatted_output.contains(
                    "\nload-report session=91 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(formatted_output.contains(
                    &format!(
                        "\nload-report session=91 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        cartridge_rom_file_path.display().to_string(),
                    )
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=91 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));
                assert!(formatted_output.contains(
                    "\nfinal-media session=91 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(formatted_output.contains(
                    &format!(
                        "\nfinal-media session=91 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path={:?}",
                        cartridge_rom_file_path.display().to_string(),
                    )
                ));
                assert!(formatted_output.contains(
                    "\nfinal-media session=91 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_omits_load_reports_for_blank_consoles_but_keeps_final_media_lines() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-partial-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(92);
                let temporary_directory = create_temporary_media_directory("output-partial-load-report");
                let bios_file_path = temporary_directory.join("console-0-bios.bin");
                let multiboot_file_path = temporary_directory.join("console-2.mb");

                fs::write(&bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_completed_frame_publication_count(0);
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, bios_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(2, multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread(configuration, owned_program_load_requests).unwrap();

                let formatted_output = format_gba_linked_session_run_output(
                    configuration.run_mode(),
                    HeadlessAppOutputDetail::DetailedReport,
                    &run_outcome,
                    &[],
                );

                assert!(formatted_output.contains("Program load reports: 2."));
                assert!(formatted_output.contains(
                    "\nload-report session=92 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown("
                ));
                assert!(!formatted_output.contains("\nload-report session=92 console=1 kind=GameBoyAdvance"));
                assert!(formatted_output.contains(
                    "\nload-report session=92 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none source=owner-provided cartridge-source-path=none"
                ));
                assert!(formatted_output.contains(
                    "\nfinal-media session=92 console=1 kind=GameBoyAdvance boot=none firmware=none cartridge=none source=none cartridge-source-path=none"
                ));

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_keeps_initial_load_reports_distinct_from_final_media_after_program_replacement() {
        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(SessionId(135))
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
            configuration,
            vec![Some(
                HeadlessOwnedGbaProgramLoadRequest::new()
                    .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                    .with_cartridge_rom_source_path("C:/media/initial.gba"),
            )],
            HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .with_cartridge_rom_source_path("C:/media/replacement.gba"),
                    )
                    .into(),
                )
                .unwrap(),
            HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
        let initial_load_report_line_index = formatted_output
            .find(
                "\nload-report session=135 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path=\"C:/media/initial.gba\"",
            )
            .unwrap();
        let program_update_line_index = formatted_output
            .find(
                "\nprogram-update session=135 step=0 console=0 kind=GameBoyAdvance action=load replaced-boot=SkipBios replaced-firmware=none replaced-cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) replaced-source=owner-provided replaced-cartridge-source-path=\"C:/media/initial.gba\" boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path=\"C:/media/replacement.gba\"",
            )
            .unwrap();
        let final_media_line_index = formatted_output
            .find(
                "\nfinal-media session=135 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=owner-provided cartridge-source-path=\"C:/media/replacement.gba\"",
            )
            .unwrap();

        assert!(formatted_output.contains("Program load reports: 1."));
        assert!(formatted_output.contains("Applied program updates: 1."));
        assert!(initial_load_report_line_index < program_update_line_index);
        assert!(program_update_line_index < final_media_line_index);
    }

    #[test]
    fn detailed_output_places_step_writebacks_before_same_step_program_updates_and_final_writebacks_after_final_media() {
        let session_id = SessionId(134);
        let mut initial_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let mut replacement_cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        initial_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
        replacement_cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
            configuration,
            vec![Some(
                HeadlessOwnedGbaProgramLoadRequest::new()
                    .with_cartridge_rom_bytes(initial_cartridge_rom_bytes)
                    .with_cartridge_rom_source_path("C:/media/initial.gba"),
            )],
            HeadlessGbaLinkedSessionProgramUpdateScript::default()
                .with_program_update_step(
                    HeadlessGbaLinkedSessionProgramLoadStep::new(
                        0,
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(replacement_cartridge_rom_bytes)
                            .with_cartridge_rom_source_path("C:/media/replacement.gba"),
                    )
                    .into(),
                )
                .unwrap(),
            HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();
        let writeback_reports = [
            HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                0,
                Some(0),
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                "C:/captures/before-replace.sav".to_owned(),
                0x8000,
            ),
            HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(
                0,
                None,
                HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
                "C:/captures/after-replace.sav".to_owned(),
                0x8000,
            ),
        ];

        let formatted_output = format_gba_linked_session_run_output(
            configuration.run_mode(),
            HeadlessAppOutputDetail::DetailedReport,
            &run_outcome,
            &writeback_reports,
        );
        let step_writeback_line_index = formatted_output
            .find("\ncartridge-save-writeback session=134 step=0 console=0 kind=GameBoyAdvance bytes=32768 path=\"C:/captures/before-replace.sav\"")
            .unwrap();
        let program_update_line_index = formatted_output
            .find("\nprogram-update session=134 step=0 console=0 kind=GameBoyAdvance action=load")
            .unwrap();
        let final_media_line_index = formatted_output
            .find("\nfinal-media session=134 console=0 kind=GameBoyAdvance boot=SkipBios")
            .unwrap();
        let final_writeback_line_index = formatted_output
            .find("\ncartridge-save-writeback session=134 console=0 kind=GameBoyAdvance bytes=32768 path=\"C:/captures/after-replace.sav\"")
            .unwrap();

        assert!(formatted_output.contains("Applied program updates: 1."));
        assert!(formatted_output.contains("Cartridge save write-backs: 2."));
        assert!(step_writeback_line_index < program_update_line_index);
        assert!(program_update_line_index < final_media_line_index);
        assert!(final_media_line_index < final_writeback_line_index);
    }

    #[test]
    fn detailed_output_lists_applied_input_update_lines() {
        let session_id = SessionId(92);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap()
            .with_pressed_keys_step(0, 1, 0x0000)
            .unwrap();

        driver.write_key_control_for_test(0, 0x4000 | 0x0001).unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(2)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_driver_on_emulation_thread_with_input_script(configuration, driver, input_script).unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);

        assert!(formatted_output.contains("Applied input updates: 2."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 0."));
        assert!(formatted_output.contains("\ninput-update session=92 step=0 console=0 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=true"));
        assert!(formatted_output.contains("\ninput-update session=92 step=1 console=0 kind=GameBoyAdvance pressed-keys=0x0000 keypad-irq-requested=false"));
    }

    #[test]
    fn detailed_output_reports_none_for_direct_driver_cartridge_source_paths() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-driver-cartridge-source-path-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(911);
                let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let program_load_request = GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes);
                let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(session_id, &[program_load_request]).unwrap();
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_target_completed_frame_publication_count(0);
                let run_outcome = run_gba_linked_session_driver_on_emulation_thread(configuration, linked_session_driver).unwrap();

                let formatted_output =
                    format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);

                assert!(formatted_output.contains(
                    "\nfinal-media session=911 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=driver-provided cartridge-source-path=none"
                ));
                assert!(formatted_output.contains(
                    "\nload-report session=911 console=0 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid) source=driver-provided cartridge-source-path=none"
                ));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_lists_applied_joybus_packet_update_lines() {
        let session_id = SessionId(93);
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(0, 0, 0x0040, 0x0000)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
            ))
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script,
            HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
            joybus_packet_script,
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);

        assert!(formatted_output.contains("Applied input updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus mode updates: 1."));
        assert!(formatted_output.contains("Applied JoyBus host transfer updates: 0."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
        assert!(formatted_output.contains("\njoybus-packet-batch session=93 step=0 packet-updates=1 consoles=1 digest=0x"));
        assert!(formatted_output.contains(
            "\njoybus-packet-update session=93 step=0 console=0 kind=GameBoyAdvance command=Receive(0x11223344) command-packet=0x1544332211 response=ReceiveStatus(0x02) response-packet=0x02"
        ));
    }

    #[test]
    fn detailed_output_lists_applied_joybus_mode_and_host_transfer_batches_before_packets() {
        let session_id = SessionId(931);
        let joybus_mode_script = HeadlessGbaLinkedSessionJoybusModeScript::default()
            .with_joybus_mode_step(0, 0, 0x0040, 0x0030)
            .unwrap();
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_packet_step(game_boy_player_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll))
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
        let mode_batch_line_index = formatted_output
            .find("\njoybus-mode-batch session=931 step=0 mode-updates=1 consoles=1 digest=0x")
            .unwrap();
        let mode_line_index = formatted_output
            .find("\njoybus-mode-update session=931 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030")
            .unwrap();
        let host_transfer_batch_line_index = formatted_output
            .find("\njoybus-host-transfer-batch session=931 step=0 host-transfer-updates=1 consoles=1 digest=0x")
            .unwrap();
        let host_transfer_line_index = formatted_output
            .find("\njoybus-host-transfer-update session=931 step=0 console=0 kind=GameBoyAdvance control=0x0040 status=0x0030 transmit=0x11223344")
            .unwrap();
        let packet_batch_line_index = formatted_output
            .find("\njoybus-packet-batch session=931 step=0 packet-updates=1 consoles=1 digest=0x")
            .unwrap();
        let packet_line_index = formatted_output
            .find("\njoybus-packet-update session=931 step=0 console=0 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x38) response-packet=0x000438")
            .unwrap();

        assert!(formatted_output.contains("Applied JoyBus mode updates: 1."));
        assert!(formatted_output.contains("Applied JoyBus host transfer updates: 1."));
        assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
        assert!(mode_batch_line_index < mode_line_index);
        assert!(mode_line_index < host_transfer_line_index);
        assert!(host_transfer_batch_line_index < host_transfer_line_index);
        assert!(mode_line_index < host_transfer_batch_line_index);
        assert!(host_transfer_line_index < packet_batch_line_index);
        assert!(packet_batch_line_index < packet_line_index);
    }

    #[test]
    fn detailed_output_lists_blocked_joybus_host_work_lines() {
        let session_id = SessionId(94);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);

        assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
        assert!(formatted_output.contains("\njoybus-wait session=94 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications=0"));
        assert!(formatted_output.contains("\njoybus-blocked-batch session=94 step=0 blocked-commands=1 consoles=1 digest=0x"));
        assert!(
            formatted_output
                .contains("\njoybus-blocked session=94 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
        );
        assert!(formatted_output.contains("\njoybus-command-batch session=94 step=0 serviced-commands=1 consoles=1 digest=0x"));
        assert!(
            formatted_output
                .contains("\njoybus-command session=94 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
        );
    }

    #[test]
    fn detailed_output_keeps_non_transfer_joybus_packet_lines_ahead_of_blocked_transfer_host_work() {
        for (command, packet_line_prefix) in [
            (
                GbaGameBoyPlayerJoybusCommand::Reset,
                "\njoybus-packet-update session=141 step=0 console=0 kind=GameBoyAdvance command=Reset",
            ),
            (
                GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x5566_7788 },
                "\njoybus-packet-update session=141 step=0 console=0 kind=GameBoyAdvance command=Receive(0x55667788)",
            ),
        ] {
            let session_id = SessionId(141);
            let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
            linked_session_driver
                .prime_game_boy_player_joybus_host_transfer_request(0, 0x0000, 0x0000, 0x1122_3344)
                .unwrap();
            let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                .with_packet_step(game_boy_player_packet_step(0, 0, command))
                .unwrap();
            let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(1)
                .with_elapsed_cycles_per_step(0);
            let run_outcome = run_gba_linked_session_with_driver_and_scripts(
                configuration,
                linked_session_driver,
                HeadlessGbaLinkedSessionInputScript::default(),
                joybus_packet_script,
            )
            .unwrap();
            let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
            let packet_batch_line_index = formatted_output
                .find("\njoybus-packet-batch session=141 step=0 packet-updates=1 consoles=1 digest=0x")
                .unwrap();
            let packet_line_index = formatted_output.find(packet_line_prefix).unwrap();
            let waited_line_index = formatted_output
                .find("\njoybus-wait session=141 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications=0")
                .unwrap();
            let blocked_line_index = formatted_output
                .find("\njoybus-blocked session=141 step=0 console=0 kind=GameBoyAdvance command=Transfer")
                .unwrap();
            let serviced_line_index = formatted_output
                .find("\njoybus-command session=141 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(")
                .unwrap();

            assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
            assert!(formatted_output.contains("Serviced JoyBus commands: 1."));
            assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
            assert!(packet_batch_line_index < packet_line_index);
            assert!(packet_line_index < waited_line_index);
            assert!(waited_line_index < blocked_line_index);
            assert!(blocked_line_index < serviced_line_index);
        }
    }

    #[test]
    fn detailed_output_preserves_step_chronology_between_blocked_joybus_work_and_frame_publications() {
        let session_id = SessionId(95);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(session_id);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
        let waited_line_index = formatted_output
            .find("\njoybus-wait session=95 step=0 pending-commands=1 serviced-commands=1 completed-frame-publications=1")
            .unwrap();
        let blocked_line_index = formatted_output
            .find("\njoybus-blocked session=95 step=0 console=0 kind=GameBoyAdvance command=Transfer")
            .unwrap();
        let serviced_line_index = formatted_output
            .find("\njoybus-command session=95 step=0 console=0 kind=GameBoyAdvance command=Transfer")
            .unwrap();
        let frame_batch_line_index = formatted_output
            .find("\nframe-publication-batch session=95 step=0 completed-frame-publications=1 consoles=1 digest=0x")
            .unwrap();
        let frame_line_index = formatted_output
            .find("\nframe-publication session=95 step=0 console=0 kind=GameBoyAdvance")
            .unwrap();

        assert!(waited_line_index < blocked_line_index);
        assert!(blocked_line_index < serviced_line_index);
        assert!(serviced_line_index < frame_batch_line_index);
        assert!(frame_batch_line_index < frame_line_index);
        assert!(serviced_line_index < frame_line_index);
    }

    #[test]
    fn detailed_output_keeps_multi_console_blocked_joybus_batches_in_console_order() {
        let session_id = SessionId(96);
        let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
            .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
            .unwrap()
            .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
            .unwrap();

        let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
            .with_session_id(session_id)
            .with_machine_count(2)
            .with_target_session_step_count(1)
            .with_elapsed_cycles_per_step(0);
        let run_outcome = run_gba_linked_session_with_owner_configuration(
            configuration,
            HeadlessGbaLinkedSessionInputScript::default(),
            HeadlessGbaLinkedSessionJoybusBootstrap::default(),
            HeadlessGbaLinkedSessionJoybusModeScript::default(),
            joybus_host_transfer_script,
            HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        )
        .unwrap();

        let formatted_output = format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
        let waited_line_index = formatted_output
            .find("\njoybus-wait session=96 step=0 pending-commands=2 serviced-commands=2 completed-frame-publications=0")
            .unwrap();
        let blocked_batch_line_index = formatted_output
            .find("\njoybus-blocked-batch session=96 step=0 blocked-commands=2 consoles=2 digest=0x")
            .unwrap();
        let blocked_console_0_line_index = formatted_output
            .find("\njoybus-blocked session=96 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
            .unwrap();
        let blocked_console_1_line_index = formatted_output
            .find("\njoybus-blocked session=96 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
            .unwrap();
        let command_batch_line_index = formatted_output
            .find("\njoybus-command-batch session=96 step=0 serviced-commands=2 consoles=2 digest=0x")
            .unwrap();
        let serviced_console_0_line_index = formatted_output
            .find("\njoybus-command session=96 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
            .unwrap();
        let serviced_console_1_line_index = formatted_output
            .find("\njoybus-command session=96 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
            .unwrap();

        assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
        assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
        assert!(waited_line_index < blocked_console_0_line_index);
        assert!(waited_line_index < blocked_batch_line_index);
        assert!(blocked_batch_line_index < blocked_console_0_line_index);
        assert!(blocked_console_0_line_index < blocked_console_1_line_index);
        assert!(blocked_console_1_line_index < command_batch_line_index);
        assert!(command_batch_line_index < serviced_console_0_line_index);
        assert!(blocked_console_1_line_index < serviced_console_0_line_index);
        assert!(serviced_console_0_line_index < serviced_console_1_line_index);
    }

    #[test]
    fn detailed_output_keeps_joybus_batch_summary_lines_distinct_for_count_and_console_order_drift() {
        let baseline_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count: 1 },
            HeadlessAppOutputDetail::DetailedReport,
            &build_run_outcome_with_blocked_joybus_batch(
                SessionId(132),
                3,
                &[
                    TestJoybusBatchEntry::Transfer {
                        console_index: 0,
                        joybus_control: 0x0000,
                        joybus_status: 0x0008,
                        joybus_transmit_data: 0x1122_3344,
                        response: GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x1122_3344,
                            status: 0x08,
                        },
                    },
                    TestJoybusBatchEntry::Poll {
                        console_index: 2,
                        joybus_control: 0x0040,
                        joybus_status: 0x0030,
                        response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    },
                ],
            ),
            &[],
        );
        let count_drift_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count: 1 },
            HeadlessAppOutputDetail::DetailedReport,
            &build_run_outcome_with_blocked_joybus_batch(
                SessionId(132),
                3,
                &[TestJoybusBatchEntry::Transfer {
                    console_index: 0,
                    joybus_control: 0x0000,
                    joybus_status: 0x0008,
                    joybus_transmit_data: 0x1122_3344,
                    response: GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x08,
                    },
                }],
            ),
            &[],
        );
        let order_drift_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count: 1 },
            HeadlessAppOutputDetail::DetailedReport,
            &build_run_outcome_with_blocked_joybus_batch(
                SessionId(132),
                3,
                &[
                    TestJoybusBatchEntry::Poll {
                        console_index: 2,
                        joybus_control: 0x0040,
                        joybus_status: 0x0030,
                        response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    },
                    TestJoybusBatchEntry::Transfer {
                        console_index: 0,
                        joybus_control: 0x0000,
                        joybus_status: 0x0008,
                        joybus_transmit_data: 0x1122_3344,
                        response: GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x1122_3344,
                            status: 0x08,
                        },
                    },
                ],
            ),
            &[],
        );

        let baseline_blocked_batch_line = extract_report_line(&baseline_output, "joybus-blocked-batch ");
        let count_drift_blocked_batch_line = extract_report_line(&count_drift_output, "joybus-blocked-batch ");
        let order_drift_blocked_batch_line = extract_report_line(&order_drift_output, "joybus-blocked-batch ");
        let baseline_command_batch_line = extract_report_line(&baseline_output, "joybus-command-batch ");
        let count_drift_command_batch_line = extract_report_line(&count_drift_output, "joybus-command-batch ");
        let order_drift_command_batch_line = extract_report_line(&order_drift_output, "joybus-command-batch ");

        assert_ne!(baseline_blocked_batch_line, count_drift_blocked_batch_line);
        assert_ne!(baseline_blocked_batch_line, order_drift_blocked_batch_line);
        assert_ne!(count_drift_blocked_batch_line, order_drift_blocked_batch_line);
        assert_ne!(baseline_command_batch_line, count_drift_command_batch_line);
        assert_ne!(baseline_command_batch_line, order_drift_command_batch_line);
        assert_ne!(count_drift_command_batch_line, order_drift_command_batch_line);
        assert!(baseline_blocked_batch_line.starts_with("joybus-blocked-batch session=132 step=0 blocked-commands=2 consoles=2 digest=0x"));
        assert!(count_drift_blocked_batch_line.starts_with("joybus-blocked-batch session=132 step=0 blocked-commands=1 consoles=1 digest=0x"));
        assert!(order_drift_blocked_batch_line.starts_with("joybus-blocked-batch session=132 step=0 blocked-commands=2 consoles=2 digest=0x"));
        assert!(baseline_command_batch_line.starts_with("joybus-command-batch session=132 step=0 serviced-commands=2 consoles=2 digest=0x"));
        assert!(count_drift_command_batch_line.starts_with("joybus-command-batch session=132 step=0 serviced-commands=1 consoles=1 digest=0x"));
        assert!(order_drift_command_batch_line.starts_with("joybus-command-batch session=132 step=0 serviced-commands=2 consoles=2 digest=0x"));
    }

    #[test]
    fn detailed_output_keeps_blocked_and_serviced_joybus_line_order_distinct_for_console_order_drift() {
        let baseline_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count: 1 },
            HeadlessAppOutputDetail::DetailedReport,
            &build_run_outcome_with_blocked_joybus_batch(
                SessionId(133),
                3,
                &[
                    TestJoybusBatchEntry::Transfer {
                        console_index: 0,
                        joybus_control: 0x0000,
                        joybus_status: 0x0008,
                        joybus_transmit_data: 0x1122_3344,
                        response: GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x1122_3344,
                            status: 0x08,
                        },
                    },
                    TestJoybusBatchEntry::Poll {
                        console_index: 2,
                        joybus_control: 0x0040,
                        joybus_status: 0x0030,
                        response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    },
                ],
            ),
            &[],
        );
        let order_drift_output = format_gba_linked_session_run_output(
            HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count: 1 },
            HeadlessAppOutputDetail::DetailedReport,
            &build_run_outcome_with_blocked_joybus_batch(
                SessionId(133),
                3,
                &[
                    TestJoybusBatchEntry::Poll {
                        console_index: 2,
                        joybus_control: 0x0040,
                        joybus_status: 0x0030,
                        response: GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    },
                    TestJoybusBatchEntry::Transfer {
                        console_index: 0,
                        joybus_control: 0x0000,
                        joybus_status: 0x0008,
                        joybus_transmit_data: 0x1122_3344,
                        response: GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x1122_3344,
                            status: 0x08,
                        },
                    },
                ],
            ),
            &[],
        );

        assert_eq!(
            extract_report_lines(&baseline_output, "joybus-blocked "),
            vec![
                "joybus-blocked session=133 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344",
                "joybus-blocked session=133 step=0 console=2 kind=GameBoyAdvance command=Poll control=0x0040 status=0x0030 transmit=0x00000000",
            ]
        );
        assert_eq!(
            extract_report_lines(&order_drift_output, "joybus-blocked "),
            vec![
                "joybus-blocked session=133 step=0 console=2 kind=GameBoyAdvance command=Poll control=0x0040 status=0x0030 transmit=0x00000000",
                "joybus-blocked session=133 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344",
            ]
        );
        assert_eq!(
            extract_report_lines(&baseline_output, "joybus-command "),
            vec![
                "joybus-command session=133 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)",
                "joybus-command session=133 step=0 console=2 kind=GameBoyAdvance command=Poll response=Status(0x30)",
            ]
        );
        assert_eq!(
            extract_report_lines(&order_drift_output, "joybus-command "),
            vec![
                "joybus-command session=133 step=0 console=2 kind=GameBoyAdvance command=Poll response=Status(0x30)",
                "joybus-command session=133 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)",
            ]
        );
    }

    #[test]
    fn detailed_output_keeps_multi_console_blocked_joybus_batches_ahead_of_same_step_frame_publications_for_bootstrap_runs() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-multi-console-blocked-joybus-frame-order-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(97);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3);
                let input_script = HeadlessGbaLinkedSessionInputScript::default()
                    .with_pressed_keys_step(1, 0, 0x0001)
                    .unwrap();
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                    .unwrap();
                let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                    .unwrap()
                    .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                    .unwrap();
                let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_packet_step(game_boy_player_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll))
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                    configuration,
                    vec![None, None, None],
                    input_script,
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    joybus_host_transfer_script,
                    joybus_packet_script,
                )
                .unwrap();
                let formatted_output =
                    format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
                let blocked_console_0_line_index = formatted_output
                    .find("\njoybus-blocked session=97 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
                    .unwrap();
                let blocked_console_1_line_index = formatted_output
                    .find("\njoybus-blocked session=97 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
                    .unwrap();
                let command_batch_line_index = formatted_output
                    .find("\njoybus-command-batch session=97 step=0 serviced-commands=2 consoles=2 digest=0x")
                    .unwrap();
                let serviced_console_0_line_index = formatted_output
                    .find("\njoybus-command session=97 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
                    .unwrap();
                let serviced_console_1_line_index = formatted_output
                    .find("\njoybus-command session=97 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
                    .unwrap();
                let first_frame_batch_line_index = formatted_output
                    .find("\nframe-publication-batch session=97 step=0 completed-frame-publications=3 consoles=3 digest=0x")
                    .unwrap();

                assert!(formatted_output.contains("Program load reports: 1."));
                assert!(formatted_output.contains("Applied input updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus mode updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus host transfer updates: 2."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(blocked_console_0_line_index < blocked_console_1_line_index);
                assert!(blocked_console_1_line_index < command_batch_line_index);
                assert!(command_batch_line_index < serviced_console_0_line_index);
                assert!(serviced_console_0_line_index < serviced_console_1_line_index);
                assert!(serviced_console_1_line_index < first_frame_batch_line_index);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn detailed_output_keeps_mixed_media_blocked_joybus_batches_ahead_of_same_step_frame_publications() {
        std::thread::Builder::new()
            .name("app-headless-gba-output-mixed-media-joybus-frame-order-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("output-mixed-media-joybus-frame-order");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

                fs::write(&console_0_bios_file_path, build_branch_to_self_test_bios()).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, build_branch_to_self_multiboot_payload()).unwrap();

                let session_id = SessionId(98);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3);
                let input_script = HeadlessGbaLinkedSessionInputScript::default()
                    .with_pressed_keys_step(1, 0, 0x0001)
                    .unwrap();
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_bootstrap_target(game_boy_player_bootstrap_target(2))
                    .unwrap();
                let joybus_host_transfer_script = HeadlessGbaLinkedSessionJoybusHostTransferScript::default()
                    .with_joybus_host_transfer_step(0, 0, 0x0000, 0x0000, 0x1122_3344)
                    .unwrap()
                    .with_joybus_host_transfer_step(1, 0, 0x0040, 0x0030, 0x5566_7788)
                    .unwrap();
                let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
                    .with_packet_step(game_boy_player_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll))
                    .unwrap();
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                let run_outcome = run_gba_linked_session_program_load_requests_with_owner_configuration(
                    configuration,
                    owned_program_load_requests,
                    input_script,
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusModeScript::default(),
                    joybus_host_transfer_script,
                    joybus_packet_script,
                )
                .unwrap();
                let formatted_output =
                    format_gba_linked_session_run_output(configuration.run_mode(), HeadlessAppOutputDetail::DetailedReport, &run_outcome, &[]);
                let load_console_0_line_index = formatted_output
                    .find("\nload-report session=98 console=0 kind=GameBoyAdvance boot=Bios firmware=Unknown(")
                    .unwrap();
                let load_console_1_line_index = formatted_output
                    .find(
                        "\nload-report session=98 console=1 kind=GameBoyAdvance boot=SkipBios firmware=none cartridge=TEST GAME(code=ABCE,maker=01,pristine_rom_bytes=131072,visible_rom_bytes=131072,header_check=valid)",
                    )
                    .unwrap();
                let load_console_2_line_index = formatted_output
                    .find("\nload-report session=98 console=2 kind=GameBoyAdvance boot=Multiboot firmware=none cartridge=none")
                    .unwrap();
                let input_line_index = formatted_output
                    .find("\ninput-update session=98 step=0 console=1 kind=GameBoyAdvance pressed-keys=0x0001 keypad-irq-requested=false")
                    .unwrap();
                let packet_batch_line_index = formatted_output
                    .find("\njoybus-packet-batch session=98 step=0 packet-updates=1 consoles=1 digest=0x")
                    .unwrap();
                let packet_line_index = formatted_output
                    .find("\njoybus-packet-update session=98 step=0 console=2 kind=GameBoyAdvance command=Poll command-packet=0x00 response=Status(0x30) response-packet=0x000430")
                    .unwrap();
                let blocked_console_0_line_index = formatted_output
                    .find("\njoybus-blocked session=98 step=0 console=0 kind=GameBoyAdvance command=Transfer control=0x0000 status=0x0008 transmit=0x11223344")
                    .unwrap();
                let blocked_console_1_line_index = formatted_output
                    .find("\njoybus-blocked session=98 step=0 console=1 kind=GameBoyAdvance command=Transfer control=0x0040 status=0x0038 transmit=0x55667788")
                    .unwrap();
                let command_batch_line_index = formatted_output
                    .find("\njoybus-command-batch session=98 step=0 serviced-commands=2 consoles=2 digest=0x")
                    .unwrap();
                let serviced_console_0_line_index = formatted_output
                    .find("\njoybus-command session=98 step=0 console=0 kind=GameBoyAdvance command=Transfer response=TransferData(0x11223344,0x08)")
                    .unwrap();
                let serviced_console_1_line_index = formatted_output
                    .find("\njoybus-command session=98 step=0 console=1 kind=GameBoyAdvance command=Transfer response=TransferData(0x55667788,0x38)")
                    .unwrap();
                let first_frame_batch_line_index = formatted_output
                    .find("\nframe-publication-batch session=98 step=0 completed-frame-publications=3 consoles=3 digest=0x")
                    .unwrap();

                assert!(formatted_output.contains("Program load reports: 3."));
                assert!(formatted_output.contains("Applied input updates: 1."));
                assert!(formatted_output.contains("Applied JoyBus mode updates: 0."));
                assert!(formatted_output.contains("Applied JoyBus host transfer updates: 2."));
                assert!(formatted_output.contains("Applied JoyBus packet updates: 1."));
                assert!(formatted_output.contains("Published frames: 3."));
                assert!(formatted_output.contains("Serviced JoyBus commands: 2."));
                assert!(formatted_output.contains("Blocked JoyBus waits: 1."));
                assert!(formatted_output.contains("Session steps: 1."));
                assert!(load_console_0_line_index < load_console_1_line_index);
                assert!(load_console_1_line_index < load_console_2_line_index);
                assert!(load_console_2_line_index < input_line_index);
                assert!(input_line_index < packet_batch_line_index);
                assert!(packet_batch_line_index < packet_line_index);
                assert!(packet_line_index < blocked_console_0_line_index);
                assert!(blocked_console_0_line_index < blocked_console_1_line_index);
                assert!(blocked_console_1_line_index < command_batch_line_index);
                assert!(command_batch_line_index < serviced_console_0_line_index);
                assert!(serviced_console_0_line_index < serviced_console_1_line_index);
                assert!(serviced_console_1_line_index < first_frame_batch_line_index);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    fn game_boy_player_packet_step(
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
    }

    trait HeadlessGbaLinkedSessionJoybusModeScriptTestExt {
        fn with_joybus_mode_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
        ) -> Result<Self, DolrusError>
        where
            Self: Sized;
    }

    impl HeadlessGbaLinkedSessionJoybusModeScriptTestExt for HeadlessGbaLinkedSessionJoybusModeScript {
        fn with_joybus_mode_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
        ) -> Result<Self, DolrusError> {
            self.with_mode_step(game_boy_player_mode_step(console_index, session_step_index, joybus_control, joybus_status))
        }
    }

    trait HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt {
        fn with_joybus_host_transfer_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
        ) -> Result<Self, DolrusError>
        where
            Self: Sized;
    }

    impl HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt for HeadlessGbaLinkedSessionJoybusHostTransferScript {
        fn with_joybus_host_transfer_step(
            self,
            console_index: usize,
            session_step_index: usize,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
        ) -> Result<Self, DolrusError> {
            self.with_host_transfer_step(game_boy_player_host_transfer_step(
                console_index,
                session_step_index,
                joybus_control,
                joybus_status,
                joybus_transmit_data,
            ))
        }
    }

    fn game_boy_player_mode_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> HeadlessGbaLinkedSessionJoybusModeStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
    }

    fn game_boy_player_host_transfer_step(
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> HeadlessGbaLinkedSessionJoybusHostTransferStep {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
            .into()
    }

    fn game_boy_player_bootstrap_target(
        console_index: usize
    ) -> crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrapTarget {
        HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-output-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn build_run_outcome_with_blocked_joybus_batch(
        session_id: SessionId,
        attached_console_count: usize,
        batch_entries: &[TestJoybusBatchEntry],
    ) -> HeadlessGbaLinkedSessionRunOutcome {
        let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
        run_report.record_blocked_joybus_host_work_batch(session_step_index(), build_blocked_joybus_host_work_batch(session_id, batch_entries));
        run_report.record_session_step();

        HeadlessGbaLinkedSessionRunOutcome::new(
            session_id,
            attached_console_count,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); attached_console_count],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); attached_console_count],
            vec![None; attached_console_count],
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
            run_report,
            HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        )
    }

    fn build_blocked_joybus_host_work_batch(
        session_id: SessionId,
        batch_entries: &[TestJoybusBatchEntry],
    ) -> GbaLinkedSessionBlockedJoybusHostWorkBatch {
        let mut pending_requests = Vec::with_capacity(batch_entries.len());
        let mut serviced_commands = Vec::with_capacity(batch_entries.len());

        for batch_entry in batch_entries {
            let console_handle = ConsoleHandle::new(session_id, batch_entry.console_index(), ConsoleKind::GameBoyAdvance);
            let pending_request = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest::from_pending_command(console_handle, batch_entry.pending_command());

            pending_requests.push(GbaLinkedSessionJoybusHostCommandRequest::from(pending_request));
            serviced_commands.push(GbaLinkedSessionServicedJoybusHostCommand::game_boy_player(
                pending_request,
                batch_entry.response(),
            ));
        }

        GbaLinkedSessionBlockedJoybusHostWorkBatch::new(pending_requests, serviced_commands)
    }

    fn extract_report_line<'a>(
        formatted_output: &'a str,
        line_prefix: &str,
    ) -> &'a str {
        formatted_output
            .lines()
            .find(|line| line.starts_with(line_prefix))
            .unwrap_or_else(|| panic!("expected detailed report line starting with {line_prefix}"))
    }

    fn extract_report_lines<'a>(
        formatted_output: &'a str,
        line_prefix: &str,
    ) -> Vec<&'a str> {
        formatted_output
            .lines()
            .filter(|line| line.starts_with(line_prefix))
            .collect()
    }

    const fn session_step_index() -> usize {
        0
    }

    #[derive(Clone, Copy)]
    enum TestJoybusBatchEntry {
        Transfer {
            console_index: u8,
            joybus_control: u16,
            joybus_status: u16,
            joybus_transmit_data: u32,
            response: GbaGameBoyPlayerJoybusResponse,
        },
        Poll {
            console_index: u8,
            joybus_control: u16,
            joybus_status: u16,
            response: GbaGameBoyPlayerJoybusResponse,
        },
    }

    impl TestJoybusBatchEntry {
        const fn console_index(self) -> u8 {
            match self {
                Self::Transfer { console_index, .. } | Self::Poll { console_index, .. } => console_index,
            }
        }

        fn pending_command(self) -> GbaGameBoyPlayerPendingJoybusHostCommand {
            match self {
                Self::Transfer {
                    joybus_control,
                    joybus_status,
                    joybus_transmit_data,
                    ..
                } => {
                    GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Transfer, joybus_control, joybus_status, joybus_transmit_data)
                }
                Self::Poll {
                    joybus_control, joybus_status, ..
                } => GbaGameBoyPlayerPendingJoybusHostCommand::new(GbaGameBoyPlayerJoybusCommand::Poll, joybus_control, joybus_status, 0),
            }
        }

        const fn response(self) -> GbaGameBoyPlayerJoybusResponse {
            match self {
                Self::Transfer { response, .. } | Self::Poll { response, .. } => response,
            }
        }
    }
}
