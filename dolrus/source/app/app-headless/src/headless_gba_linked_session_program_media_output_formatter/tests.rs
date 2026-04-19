use emulation_arm_core::ArmExecutionMode;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachineDisplayState, GbaMachineExecutionDiagnosticReport, GbaMachineRecentHleSoftwareInterruptState};
use emulation_gba_serial::GbaSerialMode;
use emulation_session_types::SessionId;

use super::{
    format_applied_program_update_line, format_cartridge_save_writeback_line, format_final_machine_execution_diagnostic_lines, format_final_machine_media_line,
    format_machine_load_report_line,
};
use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionFinalMachineMediaView, HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_test_media::{build_boktai_test_cartridge_rom, build_test_cartridge_rom, build_test_cartridge_rom_with_game_code};

#[test]
fn machine_load_report_formatter_marks_provisioned_save_type_when_detection_is_missing() {
    let machine_load_report = load_report_for_signatureless_cartridge_seeded_with_save_bytes();

    let formatted_line = format_machine_load_report_line(
        SessionId(201),
        0,
        &machine_load_report,
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        None,
    );

    assert!(formatted_line.contains("save=Eeprom(detected=none)"));
    assert!(formatted_line.contains("loaded_save_bytes=512"));
    assert!(formatted_line.contains("source=owner-provided"));
    assert!(formatted_line.ends_with("cartridge-source-path=none"));
}

#[test]
fn cartridge_save_writeback_formatter_reports_step_scoped_machine_media_state() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(load_report_for_boktai_cartridge()),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\boktai.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false,
    )));
    let writeback_report =
        HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(0, Some(4), machine_media_snapshot, "C:\\captures\\console-0.sav".to_owned(), 0x8000);

    let formatted_line = format_cartridge_save_writeback_line(SessionId(218), &writeback_report);

    assert!(formatted_line.contains("cartridge-save-writeback session=218 step=4 console=0 kind=GameBoyAdvance bytes=32768"));
    assert!(formatted_line.contains("path=\"C:\\\\captures\\\\console-0.sav\""));
    assert!(formatted_line.contains("boot=SkipBios"));
    assert!(formatted_line.contains("source=owner-provided"));
    assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
    assert!(formatted_line.ends_with("provisioned_hardware=LightSensor"));
}

#[test]
fn applied_program_load_formatter_quotes_source_path() {
    let machine_load_report = load_report_for_signature_backed_sram_cartridge();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        3,
        1,
        HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
        machine_load_report,
        None,
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\replacement.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(202), &applied_program_update);

    assert!(formatted_line.contains("program-update session=202 step=3 console=1 kind=GameBoyAdvance action=load"));
    assert!(formatted_line.contains("replaced-boot=none"));
    assert!(formatted_line.contains("replaced-source=none"));
    assert!(formatted_line.contains("save=Sram"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\replacement.gba\""));
}

#[test]
fn applied_program_load_formatter_reports_replaced_media_and_post_load_state() {
    let replaced_machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(load_report_for_e_reader_cartridge_with_queued_scan_cards()),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided),
        Some("C:\\media\\old-ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
    )));
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        4,
        0,
        replaced_machine_media_snapshot,
        load_report_for_boktai_cartridge(),
        Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false,
        )),
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\boktai.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(217), &applied_program_update);

    assert!(formatted_line.contains("action=load"));
    assert!(formatted_line.contains("replaced-boot=SkipBios"));
    assert!(formatted_line.contains("replaced-source=driver-provided"));
    assert!(formatted_line.contains("replaced-cartridge-source-path=\"C:\\\\media\\\\old-ereader.gba\""));
    assert!(formatted_line.contains("replaced-provisioned_hardware=EReader"));
    assert!(formatted_line.contains("replaced-e_reader_scan=active("));
    assert!(formatted_line.contains("source=owner-provided"));
    assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
    assert!(formatted_line.ends_with("provisioned_hardware=LightSensor"));
}

#[test]
fn applied_program_clear_formatter_reports_cleared_media_and_blank_post_clear_state() {
    let cleared_machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(load_report_for_e_reader_cartridge_with_queued_scan_cards()),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
    )));
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(
        4,
        0,
        cleared_machine_media_snapshot,
        HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(216), &applied_program_update);

    assert!(formatted_line.contains("action=clear"));
    assert!(formatted_line.contains("cleared-boot=SkipBios"));
    assert!(formatted_line.contains("cleared-source=owner-provided"));
    assert!(formatted_line.contains("cleared-cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
    assert!(formatted_line.contains("cleared-provisioned_hardware=EReader"));
    assert!(formatted_line.contains("cleared-e_reader_scan=active("));
    assert!(formatted_line.ends_with("boot=none firmware=none cartridge=none source=none cartridge-source-path=none"));
}

#[test]
fn machine_load_report_formatter_includes_queued_e_reader_scan_card_counts() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();

    let formatted_line = format_machine_load_report_line(
        SessionId(203),
        0,
        &machine_load_report,
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba"),
    );

    assert!(formatted_line.contains("e_reader_scan_cards=2"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
}

#[test]
fn machine_load_report_formatter_reports_rtc_override_state_and_required_hardware() {
    let machine_load_report = load_report_for_rtc_override_cartridge();

    let formatted_line = format_machine_load_report_line(
        SessionId(209),
        0,
        &machine_load_report,
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\rtc.gba"),
    );

    assert!(formatted_line.contains("rtc_gpio=enabled(detected=false)"));
    assert!(formatted_line.contains("required_hardware=RtcBackedGpio"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\rtc.gba\""));
}

#[test]
fn machine_load_report_formatter_reports_mixed_required_hardware() {
    let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();

    let formatted_line = format_machine_load_report_line(
        SessionId(210),
        0,
        &machine_load_report,
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        None,
    );

    assert!(formatted_line.contains("required_hardware=Rumble|GyroSensor"));
    assert!(!formatted_line.contains("unhandled_required_hardware="));
    assert!(formatted_line.ends_with("cartridge-source-path=none"));
}

#[test]
fn final_machine_media_formatter_reports_live_cartridge_hardware_state() {
    let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\warioware.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, true, true, false, false, 0, 0, 0, false, 0, 0, 0, 0, true)
            .with_gyro_sensor_sample(Some(0x0ABC)),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(211), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("provisioned_hardware=GyroSensor|Rumble"));
    assert!(formatted_line.contains("rumble=active"));
    assert!(formatted_line.contains("gyro-sensor-sample=0x0ABC"));
    assert!(formatted_line.ends_with("provisioned_hardware=GyroSensor|Rumble rumble=active gyro-sensor-sample=0x0ABC"));
}

#[test]
fn final_machine_media_formatter_reports_live_eeprom_state() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
            .with_eeprom_state(Some(emulation_gba_machine::GbaCartridgeEepromState::new(
                emulation_gba_machine::GbaCartridgeEepromCommandState::ReadPending,
                true,
                113_000,
                0,
                0x0000_00C0,
                0x0000_0100,
                512,
            ))),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(225), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(
        formatted_line
            .contains("eeprom=(cmd=ReadPending,busy=1,settle=113000,read_bits_remaining=0,read_bit_addr=0x000000C0,write_bit_addr=0x00000100,size=512B)")
    );
    assert!(
        formatted_line
            .ends_with("eeprom=(cmd=ReadPending,busy=1,settle=113000,read_bits_remaining=0,read_bit_addr=0x000000C0,write_bit_addr=0x00000100,size=512B)")
    );
}

#[test]
fn final_machine_media_formatter_reports_live_display_state() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_display_state(Some(GbaMachineDisplayState::new(
        0xB595, 0x0336, 44, 0x7FFF, 5, true, true, true, false, true, false, true, true, false, true,
    )));

    let formatted_line = format_final_machine_media_line(SessionId(221), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("boot=none firmware=none cartridge=none"));
    assert!(formatted_line.contains("source=none"));
    assert!(formatted_line.contains("cartridge-source-path=none"));
    assert!(formatted_line.ends_with("display(dispcnt=0xB595,mode=5,frame=1,blank=1,bg=1010,obj=1,win=101,backdrop=0x7FFF,dispstat=0x0336,vcount=44)"));
}

#[test]
fn final_machine_media_formatter_reports_live_runtime_state() {
    let machine = emulation_gba_machine::GbaMachine::new().unwrap();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_runtime_state(Some(machine.runtime_state().unwrap()));

    let formatted_line = format_final_machine_media_line(SessionId(222), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("cpu(exec=0,pc=none,mode=Arm,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none)"));
    assert!(formatted_line.ends_with("irq(ime=0x0000,ie=0x0000,if=0x0000,postflg=0x00)"));
}

#[test]
fn final_machine_media_formatter_reports_no_bios_irq_scratch_state_when_intr_wait_is_pending() {
    let machine_media_snapshot =
        HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_runtime_state(Some(emulation_gba_machine::GbaMachineRuntimeState::new(
            true,
            Some(0x081D_A6C4),
            ArmExecutionMode::Thumb,
            emulation_arm_core::ArmPrivilegeMode::System,
            false,
            Some(emulation_gba_machine::GbaMachineLowPowerState::Halt),
            Some(0x0001),
            0x0008,
            0x0300_004C,
            0x00,
            0x0300_7A00,
            0x0300_7CBC,
            0x0000_0000,
            0x0800_063C,
            0x0000,
            0x0001,
            0x2001,
            0x0001,
            0x01,
        )));

    let formatted_line = format_final_machine_media_line(SessionId(230), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("pending_intr_wait=0x0001"));
    assert!(formatted_line.contains("irq(ime=0x0001,ie=0x2001,if=0x0001,postflg=0x01)"));
    assert!(formatted_line.ends_with(
        "no_bios_irq(ack=0x0008,handler=0x0300004C) callback(gate=0x00,alt_sp=0x03007A00,saved_sp=0x03007CBC,saved_ctx=0x00000000,entry=0x0800063C,count=0x0000)"
    ));
}

#[test]
fn final_machine_media_formatter_reports_pending_joybus_serial_state() {
    let mut machine = emulation_gba_machine::GbaMachine::new().unwrap();
    machine.write_serial_mode_control(0xC000).unwrap();
    machine.write_serial_joybus_status(0x0030).unwrap();
    machine.write_serial_joybus_transmit_data(0x1122_3344).unwrap();
    let machine_media_snapshot =
        HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_serial_port_snapshot(Some(machine.serial_port_state().unwrap()));

    let formatted_line = format_final_machine_media_line(SessionId(228), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("serial(mode=JoyBus"));
    assert!(formatted_line.contains("unsupported=JoyBus"));
    assert!(formatted_line.contains("pending=Transfer"));
    assert!(formatted_line.contains("joybus_control=0x0000"));
    assert!(formatted_line.contains("joybus_status=0x0038"));
    assert!(
        formatted_line.ends_with("serial(mode=JoyBus,unsupported=JoyBus,pending=Transfer,joybus_control=0x0000,joybus_status=0x0038,joybus_tx=0x11223344)")
    );
}

#[test]
fn final_machine_media_formatter_reports_active_multiplayer_serial_transfers() {
    let mut machine = emulation_gba_machine::GbaMachine::new().unwrap();
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.set_serial_connected_device_count(2).unwrap();
    machine.write_serial_multiplayer_send_data(0xCAFE).unwrap();
    machine.write_serial_control(0x2082).unwrap();
    let serial_port_snapshot = machine.serial_port_state().unwrap();
    assert_eq!(serial_port_snapshot.mode(), GbaSerialMode::Multiplayer);
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_serial_port_snapshot(Some(serial_port_snapshot));

    let formatted_line = format_final_machine_media_line(SessionId(229), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("serial(mode=Multiplayer"));
    assert!(formatted_line.contains("transfer=Multiplayer(state=running,rem="));
    assert!(formatted_line.contains("devices=2"));
    assert!(formatted_line.contains("device_id=0"));
    assert!(formatted_line.contains("send=0xCAFE)"));
}

#[test]
fn final_machine_media_formatter_reports_recent_hle_software_interrupt_history() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_recent_hle_software_interrupt_state(Some(
        GbaMachineRecentHleSoftwareInterruptState::new(vec![
            emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(ArmExecutionMode::Arm, 0x0300_00CC, 3, "VBlankIntrWait"),
            emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(ArmExecutionMode::Thumb, 0x0300_00D0, 1, "RegisterRamReset"),
        ]),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(223), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("hle=Arm@0x030000CC:VBlankIntrWait(x3)|Thumb@0x030000D0:RegisterRamReset"));
}

#[test]
fn final_machine_media_formatter_reports_recent_hle_software_interrupt_argument_summaries() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_recent_hle_software_interrupt_state(Some(
        GbaMachineRecentHleSoftwareInterruptState::new(vec![
            emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(
                ArmExecutionMode::Thumb,
                0x081D_A69C,
                2,
                "CpuSet(src=0x081DA800,dst=0x02000000,ctrl=0x04000020)",
            ),
        ]),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(224), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("hle=Thumb@0x081DA69C:CpuSet(src=0x081DA800,dst=0x02000000,ctrl=0x04000020)(x2)"));
}

#[test]
fn final_machine_media_formatter_reports_execution_diagnostic_lines() {
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_execution_diagnostic_report(Some(
        GbaMachineExecutionDiagnosticReport::new(
            "current fetch window (Thumb, current=0x081DA756):\n=> 0x081DA756: 0x1C20",
            "recent control transfer target windows:\n  Thumb target from Thumb 0x081DA7AC (current=0x081DA756):",
        )
        .with_register_snapshot_report("registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F")
        .with_recent_data_load_report("recent data loads:\n  Thumb 0x081DA82A: load16 0x0D000000 -> 0x00000001")
        .with_recent_data_store_report("recent data stores:\n  Thumb 0x081DA826: store16 0x04000000(DISPCNT) <- 0x00000080")
        .with_recent_general_register_write_report("recent general register writes:\n  Thumb 0x081DA828: 0x0449 r1 0x00000001 -> 0x00000000")
        .with_current_stack_window_producer_instruction_windows_report(
            "current stack window producer instruction windows:\n  Thumb 0x081DA784 producer for 0x03007C24..0x03007C2C (current=0x081DA784):",
        )
        .with_recent_control_transfer_report("recent control transfers:\n  Thumb 0x081DA83C: 0xD0F4 -> Thumb 0x081DA828"),
    ));

    let formatted_lines =
        format_final_machine_execution_diagnostic_lines(SessionId(225), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert_eq!(formatted_lines.len(), 15);
    assert_eq!(
        formatted_lines[0],
        "execution-diag session=225 console=0 registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F"
    );
    assert_eq!(
        formatted_lines[1],
        "execution-diag session=225 console=0 current fetch window (Thumb, current=0x081DA756):"
    );
    assert_eq!(formatted_lines[2], "execution-diag session=225 console=0 => 0x081DA756: 0x1C20");
    assert_eq!(formatted_lines[3], "execution-diag session=225 console=0 recent data loads:");
    assert_eq!(
        formatted_lines[4],
        "execution-diag session=225 console=0   Thumb 0x081DA82A: load16 0x0D000000 -> 0x00000001"
    );
    assert_eq!(formatted_lines[5], "execution-diag session=225 console=0 recent data stores:");
    assert_eq!(
        formatted_lines[6],
        "execution-diag session=225 console=0   Thumb 0x081DA826: store16 0x04000000(DISPCNT) <- 0x00000080"
    );
    assert_eq!(formatted_lines[7], "execution-diag session=225 console=0 recent general register writes:");
    assert_eq!(
        formatted_lines[8],
        "execution-diag session=225 console=0   Thumb 0x081DA828: 0x0449 r1 0x00000001 -> 0x00000000"
    );
    assert_eq!(
        formatted_lines[9],
        "execution-diag session=225 console=0 current stack window producer instruction windows:"
    );
    assert_eq!(
        formatted_lines[10],
        "execution-diag session=225 console=0   Thumb 0x081DA784 producer for 0x03007C24..0x03007C2C (current=0x081DA784):"
    );
    assert_eq!(formatted_lines[11], "execution-diag session=225 console=0 recent control transfers:");
    assert_eq!(
        formatted_lines[12],
        "execution-diag session=225 console=0   Thumb 0x081DA83C: 0xD0F4 -> Thumb 0x081DA828"
    );
    assert_eq!(
        formatted_lines[13],
        "execution-diag session=225 console=0 recent control transfer target windows:"
    );
    assert_eq!(
        formatted_lines[14],
        "execution-diag session=225 console=0   Thumb target from Thumb 0x081DA7AC (current=0x081DA756):"
    );
}

#[test]
fn final_machine_media_formatter_reports_live_rtc_state() {
    let machine_load_report = load_report_for_rtc_override_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ruby.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(true, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
            .with_rtc_state(Some(0x40), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00])),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(217), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("provisioned_hardware=RtcBackedGpio"));
    assert!(formatted_line.contains("rtc-control=0x40"));
    assert!(formatted_line.contains("rtc-date=2000-01-01"));
    assert!(formatted_line.contains("rtc-weekday=6"));
    assert!(formatted_line.ends_with("provisioned_hardware=RtcBackedGpio rtc-control=0x40 rtc-date=2000-01-01 rtc-weekday=6 rtc-time=00:00:00"));
}

#[test]
fn final_machine_media_formatter_reports_live_gpio_register_surface() {
    let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\warioware.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, true, true, false, false, 0, 0, 0, false, 0, 0, 0, 0, true)
            .with_gpio_register_surface(Some(0x01), Some(0x08), Some(0x08))
            .with_gyro_sensor_sample(Some(0x0ABC)),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(226), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("gpio-control=0x01"));
    assert!(formatted_line.contains("gpio-direction=0x08"));
    assert!(formatted_line.contains("gpio-data=0x08"));
    assert!(
        formatted_line
            .ends_with("provisioned_hardware=GyroSensor|Rumble rumble=active gpio-control=0x01 gpio-direction=0x08 gpio-data=0x08 gyro-sensor-sample=0x0ABC")
    );
}

#[test]
fn final_machine_media_formatter_normalizes_12_hour_rtc_state_to_24_hour_output() {
    let machine_load_report = load_report_for_rtc_override_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ruby.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(true, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
            .with_rtc_state(Some(0x00), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x59])),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(220), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("rtc-control=0x00"));
    assert!(formatted_line.contains("rtc-date=2024-12-31"));
    assert!(formatted_line.contains("rtc-weekday=2"));
    assert!(formatted_line.ends_with("provisioned_hardware=RtcBackedGpio rtc-control=0x00 rtc-date=2024-12-31 rtc-weekday=2 rtc-time=23:59:59"));
}

#[test]
fn final_machine_media_formatter_reports_live_light_sensor_configuration() {
    let machine_load_report = load_report_for_boktai_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\boktai.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
            .with_light_sensor_luminance_level(Some(3)),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(218), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("provisioned_hardware=LightSensor"));
    assert!(formatted_line.contains("light-sensor-luminance=3"));
    assert!(formatted_line.ends_with("provisioned_hardware=LightSensor light-sensor-luminance=3"));
}

#[test]
fn final_machine_media_formatter_reports_live_tilt_sensor_configuration() {
    let machine_load_report = load_report_for_tilt_cartridge();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\tilt.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, false, false, true, false, 0, 0, 0, false, 0, 0, 0, 0, false)
            .with_tilt_sensor_sample_levels(Some((0x0345, 0x0678))),
    ));

    let formatted_line = format_final_machine_media_line(SessionId(219), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("provisioned_hardware=TiltSensor"));
    assert!(formatted_line.contains("tilt-sensor-x-sample=0x0345"));
    assert!(formatted_line.contains("tilt-sensor-y-sample=0x0678"));
    assert!(formatted_line.ends_with("provisioned_hardware=TiltSensor tilt-sensor-x-sample=0x0345 tilt-sensor-y-sample=0x0678"));
}

#[test]
fn final_machine_media_formatter_reports_live_e_reader_scan_progress() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
    )));

    let formatted_line = format_final_machine_media_line(SessionId(212), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("provisioned_hardware=EReader"));
    assert!(
        formatted_line
            .contains(
                "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=loaded,remaining_scanline_blocks=17,queued_scan_cards=1,active_scan_card=1/2,served_scanline_blocks=1/18)"
            )
    );
}

#[test]
fn final_machine_media_formatter_reports_idle_e_reader_scan_geometry_when_configured() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, false, 0, 0, 14, false, 0, 0, 0, 0, false,
    )));

    let formatted_line = format_final_machine_media_line(SessionId(214), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains("e_reader_scan=idle(x=0,y=0,height=14,current_scanline_block=empty,remaining_scanline_blocks=0)"));
}

#[test]
fn final_machine_media_formatter_reports_a_latched_last_scanline_block_even_after_the_pending_queue_is_empty() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, true, 0, 0, 14, true, 1, 0, 1, 0, false,
    )));

    let formatted_line = format_final_machine_media_line(SessionId(213), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains(
        "e_reader_scan=active(x=0,y=0,height=14,current_scanline_block=loaded,remaining_scanline_blocks=0,active_scan_card=1/1,served_scanline_blocks=1/1)"
    ));
}

#[test]
fn final_machine_media_formatter_reports_exhausted_active_card_progress_after_scan_data_runs_out() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\ereader.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        false, true, false, false, false, false, true, 210, 3, 14, false, 2, 0, 18, 0, false,
    )));

    let formatted_line = format_final_machine_media_line(SessionId(215), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

    assert!(formatted_line.contains(
        "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=empty,remaining_scanline_blocks=0,active_scan_card=2/2,served_scanline_blocks=18/18)"
    ));
}

#[test]
fn applied_program_queue_formatter_reports_the_updated_queued_e_reader_scan_card_count() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
        4,
        0,
        false,
        2,
        machine_load_report,
        None,
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\ereader.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(204), &applied_program_update);

    assert!(formatted_line.contains("action=queue-e-reader-scan-cards"));
    assert!(formatted_line.contains("queued-scan-cards=2"));
    assert!(formatted_line.contains("e_reader_scan_cards=2"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
}

#[test]
fn applied_program_save_formatter_reports_existing_cartridge_save_reloads() {
    let machine_load_report = load_report_for_signature_backed_sram_cartridge();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
        5,
        0,
        true,
        0,
        machine_load_report,
        None,
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\save-backed.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(205), &applied_program_update);

    assert!(formatted_line.contains("action=load-cartridge-save"));
    assert!(formatted_line.contains("replaced-cartridge-save=true"));
    assert!(formatted_line.contains("queued-scan-cards=0"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\save-backed.gba\""));
}

#[test]
fn applied_program_cartridge_state_formatter_reports_combined_save_and_scan_updates() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
        6,
        0,
        true,
        2,
        machine_load_report,
        None,
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\ereader.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(206), &applied_program_update);

    assert!(formatted_line.contains("action=update-cartridge-state"));
    assert!(formatted_line.contains("replaced-cartridge-save=true"));
    assert!(formatted_line.contains("queued-scan-cards=2"));
    assert!(formatted_line.contains("e_reader_scan_cards=2"));
}

#[test]
fn applied_program_cartridge_state_formatter_reports_light_sensor_updates() {
    let machine_load_report = load_report_for_boktai_cartridge();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
        HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
            7,
            0,
            false,
            0,
            machine_load_report,
            None,
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\boktai.gba".to_owned()),
        )
        .with_light_sensor_luminance_level(3),
    );

    let formatted_line = format_applied_program_update_line(SessionId(207), &applied_program_update);

    assert!(formatted_line.contains("action=set-light-sensor-luminance"));
    assert!(formatted_line.contains("light-sensor-luminance=3"));
    assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
}

#[test]
fn applied_program_cartridge_state_formatter_reports_e_reader_scan_control_updates() {
    let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
        HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
            8,
            0,
            false,
            0,
            machine_load_report,
            Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
                false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
            )),
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_e_reader_scan_enabled(true)
        .with_e_reader_scan_height(14),
    );

    let formatted_line = format_applied_program_update_line(SessionId(208), &applied_program_update);

    assert!(formatted_line.contains("action=update-cartridge-state"));
    assert!(formatted_line.contains("e-reader-scan-enabled=true"));
    assert!(formatted_line.contains("e-reader-scan-height=14"));
    assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
    assert!(
        formatted_line
            .contains(
                "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=loaded,remaining_scanline_blocks=17,queued_scan_cards=1,active_scan_card=1/2,served_scanline_blocks=1/18)"
            )
    );
}

#[test]
fn applied_program_load_formatter_reports_prefixed_gpio_register_surface() {
    let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();
    let replaced_machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        Some(machine_load_report.clone()),
        Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
        Some("C:\\media\\old-warioware.gba".to_owned()),
    )
    .with_cartridge_hardware_snapshot(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, true, true, false, false, 0, 0, 0, false, 0, 0, 0, 0, true)
            .with_gpio_register_surface(Some(0x01), Some(0x08), Some(0x08))
            .with_gyro_sensor_sample(Some(0x0ABC)),
    ));
    let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        9,
        0,
        replaced_machine_media_snapshot,
        machine_load_report,
        None,
        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
        Some("C:\\media\\new-warioware.gba".to_owned()),
    ));

    let formatted_line = format_applied_program_update_line(SessionId(227), &applied_program_update);

    assert!(formatted_line.contains("replaced-gpio-control=0x01"));
    assert!(formatted_line.contains("replaced-gpio-direction=0x08"));
    assert!(formatted_line.contains("replaced-gpio-data=0x08"));
    assert!(formatted_line.contains("replaced-gyro-sensor-sample=0x0ABC"));
}

fn load_report_for_signatureless_cartridge_seeded_with_save_bytes() -> GbaProgramLoadReport {
    let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
    let cartridge_save_bytes = vec![0xFF; 0x0000_0200];

    let (_machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_cartridge_save_bytes(&cartridge_save_bytes),
    )
    .unwrap();

    load_report
}

fn load_report_for_signature_backed_sram_cartridge() -> GbaProgramLoadReport {
    let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
    cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    load_report
}

fn load_report_for_e_reader_cartridge_with_queued_scan_cards() -> GbaProgramLoadReport {
    let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
    cartridge_rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
    let first_scan_card_bytes = [0x12, 0x34, 0x56];
    let second_scan_card_bytes = [0x78, 0x9A];
    let queued_scan_card_bytes = [&first_scan_card_bytes[..], &second_scan_card_bytes[..]];

    let (_machine, load_report) = GbaProgramLoader::load_machine(
        GbaProgramLoadRequest::new()
            .with_cartridge_rom_bytes(&cartridge_rom_bytes)
            .with_queued_e_reader_scan_card_bytes(&queued_scan_card_bytes),
    )
    .unwrap();

    load_report
}

fn load_report_for_boktai_cartridge() -> GbaProgramLoadReport {
    let cartridge_rom_bytes = build_boktai_test_cartridge_rom(0x0002_0000);

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    load_report
}

fn load_report_for_rtc_override_cartridge() -> GbaProgramLoadReport {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"AXVE");

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    load_report
}

fn load_report_for_mixed_rumble_and_gyro_cartridge() -> GbaProgramLoadReport {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"RZWE");

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    load_report
}

fn load_report_for_tilt_cartridge() -> GbaProgramLoadReport {
    let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"KYGE");

    let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

    load_report
}
