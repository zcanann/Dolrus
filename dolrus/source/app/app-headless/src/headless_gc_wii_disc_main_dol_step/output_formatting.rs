use emulation_common_disc::DiscFormat;
use emulation_powerpc_interpreter::{InterpreterStopReason, PowerPcInterpreterRunOutcome, PowerPcMainRamCaptureAddressRange};
use emulation_wii_loader::WiiPartitionDecryptionKeys;

use super::{HeadlessPowerPcInstructionTraceLine, HeadlessPowerPcMainRamReadCaptureLine, HeadlessPowerPcMainRamWriteCaptureLine};

pub(super) fn format_common_key_indexes(wii_partition_decryption_keys: &WiiPartitionDecryptionKeys) -> String {
    if wii_partition_decryption_keys.common_keys().is_empty() {
        return String::from("none");
    }

    wii_partition_decryption_keys
        .common_keys()
        .iter()
        .map(|common_key| common_key.index().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn format_disc_format(disc_format: DiscFormat) -> &'static str {
    match disc_format {
        DiscFormat::GameCubeOpticalDisc => "GameCubeOpticalDisc",
        DiscFormat::WiiOpticalDisc => "WiiOpticalDisc",
    }
}

pub(super) fn format_stop_reason(run_outcome: PowerPcInterpreterRunOutcome) -> String {
    match run_outcome.stop_reason() {
        InterpreterStopReason::BudgetExhausted => String::from("budget-exhausted"),
        InterpreterStopReason::WaitingForInterrupt { privilege_level } => {
            format!("waiting-for-interrupt({})", format!("{privilege_level:?}").to_ascii_lowercase())
        }
    }
}

pub(super) fn format_instruction_trace_output(
    console_name: &str,
    requested_trace_instruction_count: u64,
    trace_lines: &[HeadlessPowerPcInstructionTraceLine],
) -> String {
    if requested_trace_instruction_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} instruction-trace requested={} captured={}",
        requested_trace_instruction_count,
        trace_lines.len()
    );

    for trace_line in trace_lines {
        formatted_output.push_str(&format!(
            "\n{console_name} instruction-trace step={} pc={} instruction={} next-pc={} lr={}",
            trace_line.step_index,
            format_hex_u32(trace_line.program_counter),
            format_hex_u32(trace_line.instruction_word),
            format_hex_u32(trace_line.next_program_counter),
            format_hex_u32(trace_line.link_register),
        ));
    }

    formatted_output
}

pub(super) fn format_main_ram_read_capture_output(
    console_name: &str,
    requested_read_capture_count: u64,
    main_ram_read_captures: &[HeadlessPowerPcMainRamReadCaptureLine],
) -> String {
    if requested_read_capture_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} main-ram-read-capture requested={} captured={}",
        requested_read_capture_count,
        main_ram_read_captures.len()
    );

    for read_capture in main_ram_read_captures {
        formatted_output.push_str(&format!(
            "\n{console_name} main-ram-read step={} address={} width-bytes={} value={}",
            read_capture.step_index,
            format_hex_u32(read_capture.address),
            read_capture.byte_width,
            format_hex_u32_with_byte_width(read_capture.value, read_capture.byte_width),
        ));
    }

    formatted_output
}

pub(super) fn format_main_ram_write_capture_output(
    console_name: &str,
    requested_write_capture_count: u64,
    main_ram_write_captures: &[HeadlessPowerPcMainRamWriteCaptureLine],
) -> String {
    if requested_write_capture_count == 0 {
        return String::new();
    }

    let mut formatted_output = format!(
        "\n{console_name} main-ram-write-capture requested={} captured={}",
        requested_write_capture_count,
        main_ram_write_captures.len()
    );

    for write_capture in main_ram_write_captures {
        formatted_output.push_str(&format!(
            "\n{console_name} main-ram-write step={} address={} width-bytes={} value={}",
            write_capture.step_index,
            format_hex_u32(write_capture.address),
            write_capture.byte_width,
            format_hex_u32_with_byte_width(write_capture.value, write_capture.byte_width),
        ));
    }

    formatted_output
}

pub(super) fn format_capture_address_range(capture_address_range: Option<PowerPcMainRamCaptureAddressRange>) -> String {
    match capture_address_range {
        Some(capture_address_range) => format!(
            "[{}, {})",
            format_hex_u32(capture_address_range.start_address()),
            format_hex_u32(capture_address_range.end_address_exclusive()),
        ),
        None => String::from("none"),
    }
}

pub(super) fn format_hex_u32(value: u32) -> String {
    format!("0x{value:08X}")
}

pub(super) fn format_hex_u32_with_byte_width(
    value: u32,
    byte_width: u8,
) -> String {
    match byte_width {
        1 => format!("0x{value:02X}"),
        2 => format!("0x{value:04X}"),
        _ => format_hex_u32(value),
    }
}

pub(super) fn format_hex_u64(value: u64) -> String {
    format!("0x{value:08X}")
}

pub(super) fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
