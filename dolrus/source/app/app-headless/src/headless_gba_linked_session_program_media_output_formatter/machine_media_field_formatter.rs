use emulation_gba_loader::{GbaCartridgeHardwareFeature, GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata, GbaProgramLoadReport};
use emulation_gba_machine::{
    GbaCartridgeEepromCommandState, GbaCartridgeEepromState, GbaMachineDisplayState, GbaMachineLowPowerState, GbaMachineRecentHleSoftwareInterruptState,
    GbaMachineRuntimeState,
};
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

const GBA_RTC_CONTROL_HOUR24_BIT: u8 = 0x40;
const GBA_RTC_HOUR_PM_BIT: u8 = 0x80;

pub(super) fn format_program_load_report_fields(machine_load_report: &GbaProgramLoadReport) -> String {
    format!(
        "boot={} firmware={} cartridge={}",
        format!("{:?}", machine_load_report.boot_path()),
        format_firmware_metadata(machine_load_report.firmware_metadata()),
        format_cartridge_metadata(machine_load_report.cartridge_metadata()),
    )
}

pub(super) fn format_optional_program_load_report_fields(machine_load_report: Option<&GbaProgramLoadReport>) -> String {
    machine_load_report.map_or_else(|| "boot=none firmware=none cartridge=none".to_owned(), format_program_load_report_fields)
}

pub(super) fn format_optional_program_load_report_fields_with_prefix(
    prefix: &str,
    machine_load_report: Option<&GbaProgramLoadReport>,
) -> String {
    let boot_value = machine_load_report
        .map(|machine_load_report| format!("{:?}", machine_load_report.boot_path()))
        .unwrap_or_else(|| "none".to_owned());
    let firmware_value = machine_load_report
        .map(|machine_load_report| format_firmware_metadata(machine_load_report.firmware_metadata()))
        .unwrap_or_else(|| "none".to_owned());
    let cartridge_value = machine_load_report
        .map(|machine_load_report| format_cartridge_metadata(machine_load_report.cartridge_metadata()))
        .unwrap_or_else(|| "none".to_owned());

    format!("{prefix}boot={boot_value} {prefix}firmware={firmware_value} {prefix}cartridge={cartridge_value}")
}

pub(super) fn format_optional_program_media_provenance_field(machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>) -> String {
    format_optional_program_media_provenance_field_with_prefix("", machine_media_provenance)
}

pub(super) fn format_optional_program_media_provenance_field_with_prefix(
    prefix: &str,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
) -> String {
    format!(
        "{prefix}source={}",
        machine_media_provenance.map_or("none", HeadlessGbaLinkedSessionProgramMediaProvenance::output_label)
    )
}

pub(super) fn format_optional_cartridge_rom_source_path_field(cartridge_rom_source_path: Option<&str>) -> String {
    format_optional_cartridge_rom_source_path_field_with_prefix("", cartridge_rom_source_path)
}

pub(super) fn format_optional_cartridge_rom_source_path_field_with_prefix(
    prefix: &str,
    cartridge_rom_source_path: Option<&str>,
) -> String {
    match cartridge_rom_source_path {
        Some(cartridge_rom_source_path) => format!("{prefix}cartridge-source-path={cartridge_rom_source_path:?}"),
        None => format!("{prefix}cartridge-source-path=none"),
    }
}

pub(super) fn format_final_machine_display_fragment(machine_display_state: Option<GbaMachineDisplayState>) -> String {
    let Some(machine_display_state) = machine_display_state else {
        return String::new();
    };

    let background_enable_bits = [
        machine_display_state.background_0_enabled(),
        machine_display_state.background_1_enabled(),
        machine_display_state.background_2_enabled(),
        machine_display_state.background_3_enabled(),
    ]
    .into_iter()
    .map(enabled_to_binary_digit)
    .collect::<String>();
    let window_enable_bits = [
        machine_display_state.window_0_enabled(),
        machine_display_state.window_1_enabled(),
        machine_display_state.object_window_enabled(),
    ]
    .into_iter()
    .map(enabled_to_binary_digit)
    .collect::<String>();

    format!(
        " display(dispcnt=0x{:04X},mode={},frame={},blank={},bg={},obj={},win={},backdrop=0x{:04X},dispstat=0x{:04X},vcount={})",
        machine_display_state.display_control_raw_value(),
        machine_display_state.display_mode(),
        enabled_to_binary_digit(machine_display_state.frame_select()),
        enabled_to_binary_digit(machine_display_state.forced_blank()),
        background_enable_bits,
        enabled_to_binary_digit(machine_display_state.objects_enabled()),
        window_enable_bits,
        machine_display_state.backdrop_color_raw_value(),
        machine_display_state.display_status_raw_value(),
        machine_display_state.vertical_count(),
    )
}

pub(crate) fn format_final_machine_runtime_fragment(machine_runtime_state: Option<GbaMachineRuntimeState>) -> String {
    let Some(machine_runtime_state) = machine_runtime_state else {
        return String::new();
    };

    let current_instruction_address = machine_runtime_state.current_instruction_address().map_or_else(
        || "none".to_owned(),
        |current_instruction_address| format!("0x{current_instruction_address:08X}"),
    );
    let low_power_state = machine_runtime_state
        .low_power_state()
        .map_or("none", format_low_power_state);
    let pending_intr_wait_mask = machine_runtime_state
        .pending_no_bios_intr_wait_interrupt_mask()
        .map_or_else(|| "none".to_owned(), |pending_intr_wait_mask| format!("0x{pending_intr_wait_mask:04X}"));
    let no_bios_irq_fragment = format_no_bios_irq_fragment(machine_runtime_state);
    let shared_callback_surface_fragment = format_shared_callback_surface_fragment(machine_runtime_state);

    format!(
        " cpu(exec={},pc={},mode={:?},priv={:?},irq_disabled={},low_power={},pending_intr_wait={}) irq(ime=0x{:04X},ie=0x{:04X},if=0x{:04X},postflg=0x{:02X}){}{}",
        enabled_to_binary_digit(machine_runtime_state.execution_enabled()),
        current_instruction_address,
        machine_runtime_state.execution_mode(),
        machine_runtime_state.privilege_mode(),
        enabled_to_binary_digit(machine_runtime_state.irq_disabled()),
        low_power_state,
        pending_intr_wait_mask,
        machine_runtime_state.master_interrupt_enable_raw_value(),
        machine_runtime_state.interrupt_enable_raw_value(),
        machine_runtime_state.interrupt_request_raw_value(),
        machine_runtime_state.post_boot_flag(),
        no_bios_irq_fragment,
        shared_callback_surface_fragment,
    )
}

pub(super) fn format_final_machine_serial_fragment(machine_serial_port_snapshot: Option<&GbaSerialPortState>) -> String {
    let Some(machine_serial_port_snapshot) = machine_serial_port_snapshot else {
        return String::new();
    };
    if !serial_port_snapshot_has_owner_visible_surface(machine_serial_port_snapshot) {
        return String::new();
    }

    let mut fragment = format!(" serial(mode={:?}", machine_serial_port_snapshot.mode());
    if let Some(unsupported_activity) = machine_serial_port_snapshot.unsupported_activity() {
        fragment.push_str(&format!(",unsupported={unsupported_activity:?}"));
    }

    if let Some(pending_joybus_host_command) = machine_serial_port_snapshot.pending_joybus_host_command() {
        fragment.push_str(&format!(
            ",pending={pending_joybus_host_command:?},joybus_control=0x{:04X},joybus_status=0x{:04X},joybus_tx=0x{:08X}",
            machine_serial_port_snapshot.joybus_control(),
            machine_serial_port_snapshot.joybus_status(),
            machine_serial_port_snapshot.joybus_transmit_data(),
        ));
        if machine_serial_port_snapshot.joybus_receive_data() != 0 {
            fragment.push_str(&format!(",joybus_rx=0x{:08X}", machine_serial_port_snapshot.joybus_receive_data()));
        }
    } else if matches!(machine_serial_port_snapshot.mode(), GbaSerialMode::JoyBus)
        && (machine_serial_port_snapshot.joybus_control() != 0
            || machine_serial_port_snapshot.joybus_status() != 0
            || machine_serial_port_snapshot.joybus_transmit_data() != 0
            || machine_serial_port_snapshot.joybus_receive_data() != 0)
    {
        fragment.push_str(&format!(
            ",joybus_control=0x{:04X},joybus_status=0x{:04X},joybus_tx=0x{:08X}",
            machine_serial_port_snapshot.joybus_control(),
            machine_serial_port_snapshot.joybus_status(),
            machine_serial_port_snapshot.joybus_transmit_data(),
        ));
        if machine_serial_port_snapshot.joybus_receive_data() != 0 {
            fragment.push_str(&format!(",joybus_rx=0x{:08X}", machine_serial_port_snapshot.joybus_receive_data()));
        }
    }

    if let Some(active_transfer) = machine_serial_port_snapshot.active_transfer() {
        fragment.push_str(&format!(",transfer={}", format_serial_transfer_surface(&active_transfer)));
    } else {
        match machine_serial_port_snapshot.mode() {
            GbaSerialMode::Multiplayer => {
                fragment.push_str(&format!(
                    ",devices={},device_id={},ready={},send=0x{:04X}",
                    machine_serial_port_snapshot.connected_device_count(),
                    machine_serial_port_snapshot.multiplayer_device_id(),
                    enabled_to_binary_digit(machine_serial_port_snapshot.multiplayer_ready()),
                    machine_serial_port_snapshot.multiplayer_send_data(),
                ));
            }
            GbaSerialMode::Normal8 if machine_serial_port_snapshot.normal_8_data() != 0 => {
                fragment.push_str(&format!(",send=0x{:02X}", machine_serial_port_snapshot.normal_8_data()));
            }
            GbaSerialMode::Normal32 if machine_serial_port_snapshot.normal_32_data() != 0 => {
                fragment.push_str(&format!(",send=0x{:08X}", machine_serial_port_snapshot.normal_32_data()));
            }
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => {}
        }
    }

    fragment.push(')');
    fragment
}

pub(crate) fn format_final_machine_recent_hle_software_interrupt_fragment(
    machine_recent_hle_software_interrupt_state: Option<&GbaMachineRecentHleSoftwareInterruptState>
) -> String {
    let Some(machine_recent_hle_software_interrupt_state) = machine_recent_hle_software_interrupt_state else {
        return String::new();
    };
    if machine_recent_hle_software_interrupt_state.is_empty() {
        return " hle=none".to_owned();
    }

    let recent_hle_entries = machine_recent_hle_software_interrupt_state
        .entries()
        .iter()
        .map(|recent_hle_entry| {
            let repeat_suffix = if recent_hle_entry.repeat_count() == 1 {
                String::new()
            } else {
                format!("(x{})", recent_hle_entry.repeat_count())
            };
            format!(
                "{:?}@0x{:08X}:{}{}",
                recent_hle_entry.execution_mode(),
                recent_hle_entry.instruction_address(),
                recent_hle_entry.software_interrupt_summary(),
                repeat_suffix,
            )
        })
        .collect::<Vec<_>>()
        .join("|");

    format!(" hle={recent_hle_entries}")
}

fn format_low_power_state(low_power_state: GbaMachineLowPowerState) -> &'static str {
    match low_power_state {
        GbaMachineLowPowerState::Halt => "Halt",
        GbaMachineLowPowerState::Stop => "Stop",
    }
}

fn format_no_bios_irq_fragment(machine_runtime_state: GbaMachineRuntimeState) -> String {
    let no_bios_irq_acknowledge_flags_raw_value = machine_runtime_state.no_bios_irq_acknowledge_flags_raw_value();
    let no_bios_irq_handler_pointer_raw_value = machine_runtime_state.no_bios_irq_handler_pointer_raw_value();
    if machine_runtime_state
        .pending_no_bios_intr_wait_interrupt_mask()
        .is_none()
        && no_bios_irq_acknowledge_flags_raw_value == 0
        && no_bios_irq_handler_pointer_raw_value == 0
    {
        return String::new();
    }

    format!(" no_bios_irq(ack=0x{no_bios_irq_acknowledge_flags_raw_value:04X},handler=0x{no_bios_irq_handler_pointer_raw_value:08X})")
}

fn format_shared_callback_surface_fragment(machine_runtime_state: GbaMachineRuntimeState) -> String {
    let shared_callback_gate_byte_raw_value = machine_runtime_state.shared_callback_gate_byte_raw_value();
    let shared_callback_alternate_stack_word_raw_value = machine_runtime_state.shared_callback_alternate_stack_word_raw_value();
    let shared_callback_saved_stack_word_raw_value = machine_runtime_state.shared_callback_saved_stack_word_raw_value();
    let shared_callback_saved_context_word_raw_value = machine_runtime_state.shared_callback_saved_context_word_raw_value();
    let shared_callback_entry_word_raw_value = machine_runtime_state.shared_callback_entry_word_raw_value();
    let shared_callback_counter_halfword_raw_value = machine_runtime_state.shared_callback_counter_halfword_raw_value();
    if shared_callback_gate_byte_raw_value == 0
        && shared_callback_alternate_stack_word_raw_value == 0
        && shared_callback_saved_stack_word_raw_value == 0
        && shared_callback_saved_context_word_raw_value == 0
        && shared_callback_entry_word_raw_value == 0
        && shared_callback_counter_halfword_raw_value == 0
    {
        return String::new();
    }

    format!(
        " callback(gate=0x{shared_callback_gate_byte_raw_value:02X},alt_sp=0x{shared_callback_alternate_stack_word_raw_value:08X},saved_sp=0x{shared_callback_saved_stack_word_raw_value:08X},saved_ctx=0x{shared_callback_saved_context_word_raw_value:08X},entry=0x{shared_callback_entry_word_raw_value:08X},count=0x{shared_callback_counter_halfword_raw_value:04X})"
    )
}

fn serial_port_snapshot_has_owner_visible_surface(machine_serial_port_snapshot: &GbaSerialPortState) -> bool {
    machine_serial_port_snapshot.mode() != GbaSerialMode::Normal8
        || machine_serial_port_snapshot.unsupported_activity().is_some()
        || machine_serial_port_snapshot
            .pending_joybus_host_command()
            .is_some()
        || machine_serial_port_snapshot.active_transfer().is_some()
        || machine_serial_port_snapshot.joybus_control() != 0
        || machine_serial_port_snapshot.joybus_status() != 0
        || machine_serial_port_snapshot.joybus_transmit_data() != 0
        || machine_serial_port_snapshot.joybus_receive_data() != 0
        || machine_serial_port_snapshot.multiplayer_send_data() != 0
        || machine_serial_port_snapshot.normal_8_data() != 0
        || machine_serial_port_snapshot.normal_32_data() != 0
        || machine_serial_port_snapshot.connected_device_count() != 1
        || machine_serial_port_snapshot.multiplayer_device_id() != 0
        || machine_serial_port_snapshot.multiplayer_ready()
}

fn format_serial_transfer_surface(active_transfer: &GbaSerialTransferRequest) -> String {
    let transfer_state = if active_transfer.ready_to_finish() { "ready" } else { "running" };

    match active_transfer {
        GbaSerialTransferRequest::Multiplayer {
            connected_device_count,
            device_id,
            send_data,
            remaining_cycle_count,
            total_cycle_count,
        } => {
            format!(
                "Multiplayer(state={transfer_state},rem={remaining_cycle_count}/{total_cycle_count},devices={connected_device_count},device_id={device_id},send=0x{send_data:04X})"
            )
        }
        GbaSerialTransferRequest::Normal8 {
            send_data,
            remaining_cycle_count,
            total_cycle_count,
        } => {
            format!("Normal8(state={transfer_state},rem={remaining_cycle_count}/{total_cycle_count},send=0x{send_data:02X})")
        }
        GbaSerialTransferRequest::Normal32 {
            send_data,
            remaining_cycle_count,
            total_cycle_count,
        } => {
            format!("Normal32(state={transfer_state},rem={remaining_cycle_count}/{total_cycle_count},send=0x{send_data:08X})")
        }
    }
}

pub(crate) fn format_machine_cartridge_hardware_fragment(
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>
) -> String {
    format_machine_cartridge_hardware_fragment_with_prefix("", machine_cartridge_hardware_snapshot)
}

pub(super) fn format_machine_cartridge_hardware_fragment_with_prefix(
    prefix: &str,
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
) -> String {
    let Some(machine_cartridge_hardware_snapshot) = machine_cartridge_hardware_snapshot else {
        return String::new();
    };

    let provisioned_hardware = [
        (machine_cartridge_hardware_snapshot.provisioned_rtc_gpio(), "RtcBackedGpio"),
        (machine_cartridge_hardware_snapshot.provisioned_e_reader(), "EReader"),
        (machine_cartridge_hardware_snapshot.provisioned_light_sensor(), "LightSensor"),
        (machine_cartridge_hardware_snapshot.provisioned_gyro_sensor(), "GyroSensor"),
        (machine_cartridge_hardware_snapshot.provisioned_rumble(), "Rumble"),
        (machine_cartridge_hardware_snapshot.provisioned_tilt_sensor(), "TiltSensor"),
    ]
    .into_iter()
    .filter_map(|(enabled, hardware_name)| enabled.then_some(hardware_name))
    .collect::<Vec<_>>();

    let mut fragment = String::new();
    if !provisioned_hardware.is_empty() {
        fragment.push_str(&format!(" {prefix}provisioned_hardware={}", provisioned_hardware.join("|")));
    }
    if let Some(eeprom_state) = machine_cartridge_hardware_snapshot.eeprom_state() {
        fragment.push_str(&format!(" {prefix}eeprom={}", format_eeprom_state_fragment(eeprom_state)));
    }
    if machine_cartridge_hardware_snapshot.provisioned_e_reader()
        && (machine_cartridge_hardware_snapshot.e_reader_scan_enabled()
            || machine_cartridge_hardware_snapshot.e_reader_scan_x() != 0
            || machine_cartridge_hardware_snapshot.e_reader_scan_y() != 0
            || machine_cartridge_hardware_snapshot.e_reader_configured_scan_height() != 0
            || machine_cartridge_hardware_snapshot.e_reader_current_scanline_block_loaded()
            || machine_cartridge_hardware_snapshot.e_reader_activated_scan_card_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_queued_scan_card_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_active_scan_card_scanline_block_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count() != 0)
    {
        let activated_scan_card_count = machine_cartridge_hardware_snapshot.e_reader_activated_scan_card_count();
        let queued_scan_card_count = machine_cartridge_hardware_snapshot.e_reader_queued_scan_card_count();
        let active_scan_card_scanline_block_count = machine_cartridge_hardware_snapshot.e_reader_active_scan_card_scanline_block_count();
        let served_scanline_block_count =
            active_scan_card_scanline_block_count.saturating_sub(machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count());
        let queued_scan_card_fragment = if queued_scan_card_count == 0 {
            String::new()
        } else {
            format!(",queued_scan_cards={queued_scan_card_count}")
        };
        let active_scan_card_fragment = if activated_scan_card_count == 0 {
            String::new()
        } else {
            format!(
                ",active_scan_card={activated_scan_card_count}/{}",
                activated_scan_card_count + queued_scan_card_count
            )
        };
        let scanline_block_progress_fragment = if active_scan_card_scanline_block_count == 0 {
            String::new()
        } else {
            format!(",served_scanline_blocks={served_scanline_block_count}/{active_scan_card_scanline_block_count}")
        };
        fragment.push_str(&format!(
            " {prefix}e_reader_scan={}(x={},y={},height={},current_scanline_block={},remaining_scanline_blocks={}{}{}{})",
            if machine_cartridge_hardware_snapshot.e_reader_scan_enabled() {
                "active"
            } else {
                "idle"
            },
            machine_cartridge_hardware_snapshot.e_reader_scan_x(),
            machine_cartridge_hardware_snapshot.e_reader_scan_y(),
            machine_cartridge_hardware_snapshot.e_reader_configured_scan_height(),
            if machine_cartridge_hardware_snapshot.e_reader_current_scanline_block_loaded() {
                "loaded"
            } else {
                "empty"
            },
            machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count(),
            queued_scan_card_fragment,
            active_scan_card_fragment,
            scanline_block_progress_fragment,
        ));
    }
    if machine_cartridge_hardware_snapshot.provisioned_rumble() || machine_cartridge_hardware_snapshot.rumble_active() {
        fragment.push_str(&format!(
            " {prefix}rumble={}",
            if machine_cartridge_hardware_snapshot.rumble_active() {
                "active"
            } else {
                "inactive"
            }
        ));
    }
    if let Some(rtc_control) = machine_cartridge_hardware_snapshot.rtc_control() {
        fragment.push_str(&format!(" {prefix}rtc-control=0x{rtc_control:02X}"));
    }
    if let Some(rtc_time_bytes) = machine_cartridge_hardware_snapshot.rtc_time_bytes() {
        let decoded_hour = decode_rtc_hour_byte(rtc_time_bytes[4], machine_cartridge_hardware_snapshot.rtc_control());
        fragment.push_str(&format!(
            " {prefix}rtc-date=20{:02}-{:02}-{:02} {prefix}rtc-weekday={} {prefix}rtc-time={:02}:{:02}:{:02}",
            decode_bcd_byte(rtc_time_bytes[0]),
            decode_bcd_byte(rtc_time_bytes[1]),
            decode_bcd_byte(rtc_time_bytes[2]),
            decode_bcd_byte(rtc_time_bytes[3]),
            decoded_hour,
            decode_bcd_byte(rtc_time_bytes[5]),
            decode_bcd_byte(rtc_time_bytes[6]),
        ));
    }
    if let Some(gpio_control) = machine_cartridge_hardware_snapshot.gpio_control() {
        fragment.push_str(&format!(" {prefix}gpio-control=0x{gpio_control:02X}"));
    }
    if let Some(gpio_direction) = machine_cartridge_hardware_snapshot.gpio_direction() {
        fragment.push_str(&format!(" {prefix}gpio-direction=0x{gpio_direction:02X}"));
    }
    if let Some(gpio_data) = machine_cartridge_hardware_snapshot.gpio_data() {
        fragment.push_str(&format!(" {prefix}gpio-data=0x{gpio_data:02X}"));
    }
    if let Some(light_sensor_luminance_level) = machine_cartridge_hardware_snapshot.light_sensor_luminance_level() {
        fragment.push_str(&format!(" {prefix}light-sensor-luminance={light_sensor_luminance_level}"));
    }
    if let Some(gyro_sensor_sample) = machine_cartridge_hardware_snapshot.gyro_sensor_sample() {
        fragment.push_str(&format!(" {prefix}gyro-sensor-sample=0x{gyro_sensor_sample:04X}"));
    }
    if let Some((tilt_sensor_x_sample, tilt_sensor_y_sample)) = machine_cartridge_hardware_snapshot.tilt_sensor_sample_levels() {
        fragment.push_str(&format!(
            " {prefix}tilt-sensor-x-sample=0x{tilt_sensor_x_sample:04X} {prefix}tilt-sensor-y-sample=0x{tilt_sensor_y_sample:04X}"
        ));
    }

    fragment
}

fn format_eeprom_state_fragment(eeprom_state: GbaCartridgeEepromState) -> String {
    format!(
        "({cmd},busy={},settle={},read_bits_remaining={},read_bit_addr=0x{:08X},write_bit_addr=0x{:08X},size={}B)",
        enabled_to_binary_digit(eeprom_state.busy()),
        eeprom_state.settle_remaining_cycles(),
        eeprom_state.read_bits_remaining(),
        eeprom_state.read_bit_address(),
        eeprom_state.write_bit_address(),
        eeprom_state.storage_byte_count(),
        cmd = format_eeprom_command(eeprom_state.command()),
    )
}

fn format_eeprom_command(command: GbaCartridgeEepromCommandState) -> &'static str {
    match command {
        GbaCartridgeEepromCommandState::None => "cmd=None",
        GbaCartridgeEepromCommandState::Pending => "cmd=Pending",
        GbaCartridgeEepromCommandState::Write => "cmd=Write",
        GbaCartridgeEepromCommandState::ReadPending => "cmd=ReadPending",
        GbaCartridgeEepromCommandState::Read => "cmd=Read",
    }
}

fn enabled_to_binary_digit(enabled: bool) -> char {
    if enabled { '1' } else { '0' }
}

fn decode_bcd_byte(value: u8) -> u8 {
    ((value >> 4) * 10) + (value & 0x0F)
}

fn decode_rtc_hour_byte(
    packed_hour: u8,
    rtc_control: Option<u8>,
) -> u8 {
    if rtc_control.unwrap_or(GBA_RTC_CONTROL_HOUR24_BIT) & GBA_RTC_CONTROL_HOUR24_BIT != 0 {
        return decode_bcd_byte(packed_hour);
    }

    let unpacked_twelve_hour = decode_bcd_byte(packed_hour & !GBA_RTC_HOUR_PM_BIT) % 12;
    if (packed_hour & GBA_RTC_HOUR_PM_BIT) != 0 {
        unpacked_twelve_hour + 12
    } else {
        unpacked_twelve_hour
    }
}

fn format_firmware_metadata(firmware_metadata: Option<&GbaFirmwareLoadMetadata>) -> String {
    match firmware_metadata {
        Some(firmware_metadata) => {
            format!("{:?}(checksum=0x{:08X})", firmware_metadata.image_kind(), firmware_metadata.bios_checksum())
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_metadata(cartridge_metadata: Option<&GbaCartridgeLoadMetadata>) -> String {
    match cartridge_metadata {
        Some(cartridge_metadata) => {
            let cartridge_header = cartridge_metadata.header();
            let save_type_fragment = format_cartridge_save_type_fragment(cartridge_metadata);
            let loaded_save_fragment = format_loaded_save_fragment(cartridge_metadata);
            let rtc_gpio_fragment = format_cartridge_rtc_gpio_fragment(cartridge_metadata);
            let required_hardware_fragment = format_required_hardware_fragment(cartridge_metadata);
            let e_reader_scan_card_fragment = format_e_reader_scan_card_fragment(cartridge_metadata);
            let pristine_rom_byte_fragment = format!(",pristine_rom_bytes={}", cartridge_metadata.pristine_rom_byte_count());
            let header_check = if cartridge_header.has_valid_complement_check() { "valid" } else { "invalid" };
            format!(
                "{title}(code={code},maker={maker}{save}{loaded_save}{rtc_gpio}{required_hardware}{e_reader_scan_cards}{pristine_rom},visible_rom_bytes={visible_rom_bytes},header_check={header_check})",
                title = cartridge_header.game_title_text(),
                code = cartridge_header.game_code_text(),
                maker = cartridge_header.maker_code_text(),
                save = save_type_fragment,
                loaded_save = loaded_save_fragment,
                rtc_gpio = rtc_gpio_fragment,
                required_hardware = required_hardware_fragment,
                e_reader_scan_cards = e_reader_scan_card_fragment,
                pristine_rom = pristine_rom_byte_fragment,
                visible_rom_bytes = cartridge_metadata.visible_rom_byte_count(),
                header_check = header_check,
            )
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_save_type_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    match (cartridge_metadata.provisioned_save_type(), cartridge_metadata.detected_save_type()) {
        (None, None) => String::new(),
        (Some(provisioned_save_type), Some(detected_save_type)) if provisioned_save_type == detected_save_type => format!(",save={provisioned_save_type:?}"),
        (Some(provisioned_save_type), detected_save_type) => {
            let detected_save_type_text = detected_save_type
                .map(|detected_save_type| format!("{detected_save_type:?}"))
                .unwrap_or_else(|| "none".to_owned());
            format!(",save={provisioned_save_type:?}(detected={})", detected_save_type_text)
        }
        (None, Some(detected_save_type)) => format!(",save=none(detected={detected_save_type:?})"),
    }
}

fn format_cartridge_rtc_gpio_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    match (cartridge_metadata.provisioned_rtc_backed_gpio(), cartridge_metadata.detected_rtc_backed_gpio()) {
        (false, false) => String::new(),
        (true, true) => ",rtc_gpio=enabled".to_owned(),
        (true, false) => ",rtc_gpio=enabled(detected=false)".to_owned(),
        (false, true) => ",rtc_gpio=disabled(detected=true)".to_owned(),
    }
}

fn format_loaded_save_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    cartridge_metadata
        .loaded_save_byte_count()
        .map(|loaded_save_byte_count| format!(",loaded_save_bytes={loaded_save_byte_count}"))
        .unwrap_or_default()
}

fn format_required_hardware_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    format_hardware_feature_list_fragment("required_hardware", cartridge_metadata.required_hardware_features())
}

fn format_hardware_feature_list_fragment(
    field_name: &str,
    hardware_features: &[GbaCartridgeHardwareFeature],
) -> String {
    if hardware_features.is_empty() {
        return String::new();
    }

    let feature_names = hardware_features
        .iter()
        .map(|hardware_feature| format!("{hardware_feature:?}"))
        .collect::<Vec<_>>()
        .join("|");
    format!(",{field_name}={feature_names}")
}

fn format_e_reader_scan_card_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    if !cartridge_metadata.provisioned_e_reader() {
        return String::new();
    }

    format!(",e_reader_scan_cards={}", cartridge_metadata.queued_e_reader_scan_card_count())
}
