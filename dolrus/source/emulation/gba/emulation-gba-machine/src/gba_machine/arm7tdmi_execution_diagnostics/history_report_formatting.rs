use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ArmExecutionMode, ArmRegisterFile};
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET,
    GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};

use super::{
    GbaMachineArm7tdmiRecentDataLoad, GbaMachineArm7tdmiRecentDataStore, GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory, GbaMachineArm7tdmiWorkRamRegion, canonical_work_ram_address, format_instruction_context,
};

pub(super) fn format_optional_program_status_register_bits(program_status_register_bits: Option<u32>) -> String {
    match program_status_register_bits {
        Some(program_status_register_bits) => format!("0x{program_status_register_bits:08X}"),
        None => "unavailable".to_owned(),
    }
}

pub(super) fn format_work_ram_endpoint_address(bus_address: u32) -> String {
    if let Some(io_register_address) = format_io_register_address(bus_address) {
        return io_register_address;
    }

    let Some((region, canonical_address)) = canonical_work_ram_address(bus_address) else {
        return format!("0x{bus_address:08X}");
    };
    if bus_address == canonical_address {
        return format!("0x{bus_address:08X}");
    }

    let region_label = match region {
        GbaMachineArm7tdmiWorkRamRegion::Ewram => "ewram",
        GbaMachineArm7tdmiWorkRamRegion::Iwram => "iwram",
    };
    format!("0x{bus_address:08X} ({region_label}=0x{canonical_address:08X})")
}

pub(super) fn format_recent_data_load(data_load: &GbaMachineArm7tdmiRecentDataLoad) -> String {
    let width_label = match data_load.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "load8",
        Arm7tdmiMemoryAccessWidth::Halfword => "load16",
        Arm7tdmiMemoryAccessWidth::Word => "load32",
    };

    format!(
        "{:?} 0x{:08X}: {width_label} {} -> 0x{:08X}",
        data_load.execution_mode,
        data_load.instruction_address,
        format_work_ram_endpoint_address(data_load.address),
        data_load.value,
    )
}

pub(super) fn format_recent_data_store(data_store: &GbaMachineArm7tdmiRecentDataStore) -> String {
    let width_label = match data_store.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "store8",
        Arm7tdmiMemoryAccessWidth::Halfword => "store16",
        Arm7tdmiMemoryAccessWidth::Word => "store32",
    };

    format!(
        "{:?} 0x{:08X}: {width_label} {} <- 0x{:08X}",
        data_store.execution_mode,
        data_store.instruction_address,
        format_work_ram_endpoint_address(data_store.address),
        data_store.value,
    )
}

fn format_io_register_address(bus_address: u32) -> Option<String> {
    let register_offset = (0x0400_0000..0x0401_0000)
        .contains(&bus_address)
        .then(|| (bus_address - 0x0400_0000) as u16)?;
    let register_name = format_io_register_name(register_offset)
        .map(|register_name| format!("({register_name})"))
        .unwrap_or_else(|| format!("(io+0x{register_offset:04X})"));
    Some(format!("0x{bus_address:08X}{register_name}"))
}

fn format_io_register_name(register_offset: u16) -> Option<&'static str> {
    match register_offset {
        GBA_IO_REGISTER_DISPCNT_OFFSET => Some("DISPCNT"),
        GBA_IO_REGISTER_DISPSTAT_OFFSET => Some("DISPSTAT"),
        GBA_IO_REGISTER_VCOUNT_OFFSET => Some("VCOUNT"),
        GBA_IO_REGISTER_KEYINPUT_OFFSET => Some("KEYINPUT"),
        GBA_IO_REGISTER_KEYCNT_OFFSET => Some("KEYCNT"),
        GBA_IO_REGISTER_IE_OFFSET => Some("IE"),
        GBA_IO_REGISTER_IF_OFFSET => Some("IF"),
        GBA_IO_REGISTER_WAITCNT_OFFSET => Some("WAITCNT"),
        GBA_IO_REGISTER_IME_OFFSET => Some("IME"),
        GBA_IO_REGISTER_POSTFLG_OFFSET => Some("POSTFLG"),
        GBA_IO_REGISTER_HALTCNT_OFFSET => Some("HALTCNT"),
        _ => None,
    }
}

pub(super) fn format_arm7tdmi_data_load_alignment_detail(tracked_load: &GbaMachineArm7tdmiRecentDataLoad) -> Option<String> {
    let aligned_source_address = tracked_load.access_width.aligned_address(tracked_load.address);
    if aligned_source_address == tracked_load.address {
        return None;
    }

    let width_label = match tracked_load.access_width {
        Arm7tdmiMemoryAccessWidth::Byte => "load8",
        Arm7tdmiMemoryAccessWidth::Halfword => "load16",
        Arm7tdmiMemoryAccessWidth::Word => "load32",
    };
    let rotation_bits = tracked_load
        .access_width
        .load_rotation_bits(tracked_load.address);
    let raw_loaded_value = tracked_load.value.rotate_left(rotation_bits);

    Some(format!(
        "alignment detail: unaligned {width_label} at 0x{:08X} used aligned source 0x{aligned_source_address:08X}, raw 0x{raw_loaded_value:08X}, rotate-right {rotation_bits} -> 0x{:08X}",
        tracked_load.address, tracked_load.value,
    ))
}

pub(super) fn format_work_ram_address_list(canonical_addresses: &[u32]) -> String {
    canonical_addresses
        .iter()
        .map(|canonical_address| format!("0x{canonical_address:08X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn surrounding_word_window_addresses(
    center_address: u32,
    slot_count: usize,
) -> Vec<u32> {
    let aligned_center_address = center_address & !0b11;
    let half_window_slot_count = (slot_count / 2) as u32;
    let first_window_address = aligned_center_address.wrapping_sub(half_window_slot_count.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes()));

    (0..slot_count as u32)
        .map(|slot_index| first_window_address.wrapping_add(slot_index.wrapping_mul(ArmExecutionMode::Arm.instruction_width_bytes())))
        .collect()
}

pub(super) fn surrounding_instruction_window_addresses(
    execution_mode: ArmExecutionMode,
    center_instruction_address: u32,
    slot_count: usize,
) -> Vec<u32> {
    let instruction_width_bytes = execution_mode.instruction_width_bytes();
    let half_window_slot_count = (slot_count / 2) as u32;
    let first_window_address = center_instruction_address.wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));

    (0..slot_count as u32)
        .map(|slot_index| first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes)))
        .collect()
}

pub(super) fn format_recent_general_register_write(register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite) -> String {
    let opcode_width_hex_digits = match register_write.execution_mode {
        ArmExecutionMode::Arm => 8,
        ArmExecutionMode::Thumb => 4,
    };

    format!(
        "{}: 0x{:0opcode_width_hex_digits$X} r{} 0x{:08X} -> 0x{:08X}",
        format_instruction_context(
            register_write.execution_mode,
            register_write.instruction_address,
            register_write.software_interrupt,
        ),
        register_write.opcode_bits,
        register_write.register_index,
        register_write.previous_value,
        register_write.current_value,
    )
}

impl GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    pub(super) fn format_for_error(&self) -> String {
        let mut register_writes = self.entries().peekable();
        if register_writes.peek().is_none() {
            return "recent general register writes: none".to_owned();
        }

        let mut formatted_history = String::from("recent general register writes:");
        for register_write in register_writes {
            formatted_history.push_str(&format!("\n  {}", format_recent_general_register_write(register_write)));
        }

        formatted_history
    }
}

pub(super) fn format_arm7tdmi_register_snapshot(register_file: &ArmRegisterFile) -> String {
    let mut formatted_register_snapshot = String::from("registers:");

    for register_index in 0..ARM_GENERAL_REGISTER_COUNT {
        match register_file.read_register(register_index) {
            Ok(register_value) => formatted_register_snapshot.push_str(&format!(" r{register_index}=0x{register_value:08X}")),
            Err(error) => formatted_register_snapshot.push_str(&format!(" r{register_index}=<error:{}>", error.message())),
        }
    }

    formatted_register_snapshot.push_str(&format!(" cpsr=0x{:08X}", register_file.program_status_register().bits()));
    match register_file.saved_program_status_register() {
        Ok(saved_program_status_register) => {
            formatted_register_snapshot.push_str(&format!(" spsr=0x{:08X}", saved_program_status_register.bits()));
        }
        Err(_) => formatted_register_snapshot.push_str(" spsr=unavailable"),
    }

    formatted_register_snapshot
}
