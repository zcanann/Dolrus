use common_errors::DolrusError;

use super::GameCubeMachine;

impl GameCubeMachine {
    pub(crate) fn validate_retained_ipl_bootstrap_state(&self) -> Result<(), DolrusError> {
        let Some(retained_handoff_state) = self.retained_ipl_apploader_handoff_state.as_ref() else {
            return Ok(());
        };

        validate_retained_block_bytes(
            self.main_ram.read_bytes(
                retained_handoff_state.boot_header_block().main_ram_address(),
                retained_handoff_state.boot_header_block().bytes().len(),
            )?,
            retained_handoff_state.boot_header_block().bytes(),
            retained_handoff_state.boot_header_block().main_ram_address(),
            "IPL boot header",
        )?;
        validate_retained_block_bytes(
            self.main_ram.read_bytes(
                retained_handoff_state.bi2_block().main_ram_address(),
                retained_handoff_state.bi2_block().bytes().len(),
            )?,
            retained_handoff_state.bi2_block().bytes(),
            retained_handoff_state.bi2_block().main_ram_address(),
            "IPL BI2",
        )?;

        for retained_low_memory_word in retained_handoff_state.low_memory_words().iter().copied() {
            let actual_word_value = self
                .main_ram
                .read_u32(retained_low_memory_word.main_ram_address())?;
            if actual_word_value != retained_low_memory_word.word_value() {
                let label = describe_ipl_low_memory_word(retained_low_memory_word.main_ram_address());
                return Err(DolrusError::new(format!(
                    "gamecube machine retained IPL {label} word at 0x{:08X} has 0x{actual_word_value:08X} instead of 0x{:08X}",
                    retained_low_memory_word.main_ram_address(),
                    retained_low_memory_word.word_value(),
                )));
            }
        }

        Ok(())
    }
}

fn validate_retained_block_bytes(
    actual_bytes: &[u8],
    expected_bytes: &[u8],
    start_address: u32,
    label: &str,
) -> Result<(), DolrusError> {
    if let Some((byte_offset, actual_byte, expected_byte)) = find_first_byte_difference(actual_bytes, expected_bytes) {
        let byte_address = checked_byte_address(start_address, byte_offset, label)?;
        return Err(DolrusError::new(format!(
            "gamecube machine retained {label} byte at 0x{byte_address:08X} has 0x{actual_byte:02X} but the retained typed handoff expects 0x{expected_byte:02X}"
        )));
    }

    Ok(())
}

fn find_first_byte_difference(
    actual_bytes: &[u8],
    expected_bytes: &[u8],
) -> Option<(usize, u8, u8)> {
    actual_bytes
        .iter()
        .zip(expected_bytes.iter())
        .enumerate()
        .find_map(|(byte_offset, (&actual_byte, &expected_byte))| (actual_byte != expected_byte).then_some((byte_offset, actual_byte, expected_byte)))
}

fn checked_byte_address(
    start_address: u32,
    byte_offset: usize,
    context: &str,
) -> Result<u32, DolrusError> {
    let byte_offset =
        u32::try_from(byte_offset).map_err(|_| DolrusError::new(format!("gamecube machine {context} byte offset {byte_offset} does not fit in u32")))?;
    start_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("gamecube machine {context} byte address overflowed from 0x{start_address:08X}")))
}

fn describe_ipl_low_memory_word(address: u32) -> &'static str {
    match address {
        0x8000_0020 => "booted-from-bootrom magic",
        0x8000_0028 => "main RAM size",
        0x8000_002C => "console type",
        0x8000_00CC => "TV mode",
        0x8000_00D0 => "ARAM size",
        0x8000_00F0 => "simulated main RAM size",
        0x8000_00F4 => "BI2 location",
        0x8000_00F8 => "bus clock",
        0x8000_00FC => "cpu clock",
        0x8000_0300 => "DSI handler",
        0x8000_0800 => "FPU handler",
        0x8000_0C00 => "syscall handler",
        _ => "low-memory",
    }
}
