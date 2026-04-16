use common_errors::DolrusError;

use crate::GcWiiExecutableDolImage;

pub fn stage_gc_wii_main_dol_payload<WriteBytes>(
    machine_name: &str,
    main_dol_image: &GcWiiExecutableDolImage,
    staged_entry_point_address: u32,
    mut write_bytes: WriteBytes,
) -> Result<(), DolrusError>
where
    WriteBytes: FnMut(u32, &[u8]) -> Result<(), DolrusError>,
{
    if staged_entry_point_address != main_dol_image.entry_point_address() {
        return Err(DolrusError::new(format!(
            "{machine_name} boot-dol entry point 0x{staged_entry_point_address:08X} does not match the typed main DOL entry point 0x{:08X}",
            main_dol_image.entry_point_address()
        )));
    }

    for section in main_dol_image.sections() {
        write_bytes(section.load_address(), section.bytes())?;
    }

    let bss_byte_count = main_dol_bss_byte_count_as_usize(machine_name, main_dol_image)?;
    if bss_byte_count != 0 {
        let zero_bytes = vec![0; bss_byte_count];
        write_bytes(main_dol_image.bss_start_address(), &zero_bytes)?;
    }

    Ok(())
}

pub fn validate_gc_wii_staged_main_dol_payload<ReadBytes>(
    machine_name: &str,
    main_dol_image: &GcWiiExecutableDolImage,
    mut read_bytes: ReadBytes,
) -> Result<(), DolrusError>
where
    ReadBytes: FnMut(u32, usize) -> Result<Vec<u8>, DolrusError>,
{
    for section in main_dol_image.sections() {
        let staged_section_bytes = read_bytes(section.load_address(), section.byte_count())?;
        if let Some((byte_offset, staged_byte, expected_byte)) = find_first_byte_difference(&staged_section_bytes, section.bytes()) {
            let byte_address = checked_byte_address(machine_name, section.load_address(), byte_offset, "section byte")?;
            return Err(DolrusError::new(format!(
                "{machine_name} staged main DOL section byte at 0x{byte_address:08X} has 0x{staged_byte:02X} but the retained typed image has 0x{expected_byte:02X}"
            )));
        }
    }

    let bss_byte_count = main_dol_bss_byte_count_as_usize(machine_name, main_dol_image)?;
    if bss_byte_count != 0 {
        let staged_bss_bytes = read_bytes(main_dol_image.bss_start_address(), bss_byte_count)?;
        if let Some((byte_offset, staged_byte)) = find_first_non_zero_byte(&staged_bss_bytes) {
            let byte_address = checked_byte_address(machine_name, main_dol_image.bss_start_address(), byte_offset, "bss byte")?;
            return Err(DolrusError::new(format!(
                "{machine_name} staged main DOL bss byte at 0x{byte_address:08X} has 0x{staged_byte:02X} instead of 0x00"
            )));
        }
    }

    Ok(())
}

fn main_dol_bss_byte_count_as_usize(
    machine_name: &str,
    main_dol_image: &GcWiiExecutableDolImage,
) -> Result<usize, DolrusError> {
    usize::try_from(main_dol_image.bss_byte_count()).map_err(|_| {
        DolrusError::new(format!(
            "{machine_name} could not represent main DOL bss byte count {} as host usize",
            main_dol_image.bss_byte_count()
        ))
    })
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

fn find_first_non_zero_byte(bytes: &[u8]) -> Option<(usize, u8)> {
    bytes
        .iter()
        .enumerate()
        .find_map(|(byte_offset, &byte_value)| (byte_value != 0).then_some((byte_offset, byte_value)))
}

fn checked_byte_address(
    machine_name: &str,
    start_address: u32,
    byte_offset: usize,
    context: &str,
) -> Result<u32, DolrusError> {
    let byte_offset = u32::try_from(byte_offset).map_err(|_| DolrusError::new(format!("{machine_name} {context} offset {byte_offset} does not fit in u32")))?;
    start_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("{machine_name} {context} address overflowed from 0x{start_address:08X}")))
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;

    use super::{stage_gc_wii_main_dol_payload, validate_gc_wii_staged_main_dol_payload};
    use crate::GcWiiExecutableDolImage;

    const TEST_MACHINE_NAME: &str = "test machine";
    const TEST_MEM1_BASE_ADDRESS: u32 = 0x8000_0000;
    const TEST_MEM1_BYTE_COUNT: usize = 0x0180_0000;

    #[test]
    fn stages_gc_wii_main_dol_sections_and_zeroes_bss() {
        let main_dol_image = build_sample_main_dol_image();
        let mut main_ram = vec![0xA5; TEST_MEM1_BYTE_COUNT];

        stage_gc_wii_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, main_dol_image.entry_point_address(), |address, bytes| {
            write_main_ram_bytes(&mut main_ram, address, bytes)
        })
        .unwrap();

        assert_eq!(read_main_ram_bytes(&main_ram, 0x8000_3100, 0x28).unwrap(), build_sample_text_section_bytes());
        assert_eq!(read_main_ram_bytes(&main_ram, 0x8000_3200, 6).unwrap(), [0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        assert_eq!(read_main_ram_bytes(&main_ram, 0x8000_4000, 0x30).unwrap(), vec![0; 0x30]);
    }

    #[test]
    fn rejects_main_dol_entry_point_drift_during_staging() {
        let main_dol_image = build_sample_main_dol_image();
        let mut main_ram = vec![0xA5; TEST_MEM1_BYTE_COUNT];

        let staging_error = stage_gc_wii_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, 0x8000_3400, |address, bytes| {
            write_main_ram_bytes(&mut main_ram, address, bytes)
        })
        .unwrap_err();

        assert_eq!(
            staging_error.message(),
            "test machine boot-dol entry point 0x80003400 does not match the typed main DOL entry point 0x80003100"
        );
    }

    #[test]
    fn validates_matching_staged_main_dol_payload() {
        let main_dol_image = build_sample_main_dol_image();
        let mut main_ram = vec![0xA5; TEST_MEM1_BYTE_COUNT];

        stage_gc_wii_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, main_dol_image.entry_point_address(), |address, bytes| {
            write_main_ram_bytes(&mut main_ram, address, bytes)
        })
        .unwrap();

        validate_gc_wii_staged_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, |address, byte_count| {
            Ok(read_main_ram_bytes(&main_ram, address, byte_count)?.to_vec())
        })
        .unwrap();
    }

    #[test]
    fn rejects_first_mismatched_staged_main_dol_section_byte() {
        let main_dol_image = build_sample_main_dol_image();
        let mut main_ram = vec![0xA5; TEST_MEM1_BYTE_COUNT];

        stage_gc_wii_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, main_dol_image.entry_point_address(), |address, bytes| {
            write_main_ram_bytes(&mut main_ram, address, bytes)
        })
        .unwrap();
        write_main_ram_bytes(&mut main_ram, 0x8000_3100, &[0x60]).unwrap();

        let validation_error = validate_gc_wii_staged_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, |address, byte_count| {
            Ok(read_main_ram_bytes(&main_ram, address, byte_count)?.to_vec())
        })
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine staged main DOL section byte at 0x80003100 has 0x60 but the retained typed image has 0x3C"
        );
    }

    #[test]
    fn rejects_first_non_zero_staged_main_dol_bss_byte() {
        let main_dol_image = build_sample_main_dol_image();
        let mut main_ram = vec![0xA5; TEST_MEM1_BYTE_COUNT];

        stage_gc_wii_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, main_dol_image.entry_point_address(), |address, bytes| {
            write_main_ram_bytes(&mut main_ram, address, bytes)
        })
        .unwrap();
        write_main_ram_bytes(&mut main_ram, 0x8000_4000, &[0xA5]).unwrap();

        let validation_error = validate_gc_wii_staged_main_dol_payload(TEST_MACHINE_NAME, &main_dol_image, |address, byte_count| {
            Ok(read_main_ram_bytes(&main_ram, address, byte_count)?.to_vec())
        })
        .unwrap_err();

        assert_eq!(
            validation_error.message(),
            "test machine staged main DOL bss byte at 0x80004000 has 0xA5 instead of 0x00"
        );
    }

    fn build_sample_main_dol_image() -> GcWiiExecutableDolImage {
        GcWiiExecutableDolImage::parse(&build_sample_dol_bytes()).unwrap()
    }

    fn build_sample_dol_bytes() -> Vec<u8> {
        let mut dol_bytes = vec![0; 0x12E];
        write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
        write_big_endian_u32(&mut dol_bytes, 0x1C, 0x128);
        write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
        write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
        write_big_endian_u32(&mut dol_bytes, 0x90, 0x28);
        write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
        write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_4000);
        write_big_endian_u32(&mut dol_bytes, 0xDC, 0x30);
        write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
        dol_bytes[0x100..0x128].copy_from_slice(&build_sample_text_section_bytes());
        dol_bytes[0x128..0x12E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        dol_bytes
    }

    fn build_sample_text_section_bytes() -> [u8; 0x28] {
        let mut text_section_bytes = [0; 0x28];
        write_instruction_word(&mut text_section_bytes, 0x00, 0x3C20_816F);
        write_instruction_word(&mut text_section_bytes, 0x04, 0x6021_FFF0);
        write_instruction_word(&mut text_section_bytes, 0x08, 0x3861_0010);
        write_instruction_word(&mut text_section_bytes, 0x0C, 0x6464_0001);
        write_instruction_word(&mut text_section_bytes, 0x10, 0x6084_2345);
        write_instruction_word(&mut text_section_bytes, 0x14, 0x3CC0_8000);
        write_instruction_word(&mut text_section_bytes, 0x18, 0x60C6_3200);
        write_instruction_word(&mut text_section_bytes, 0x1C, 0x9086_0000);
        write_instruction_word(&mut text_section_bytes, 0x20, 0x80E6_0000);
        write_instruction_word(&mut text_section_bytes, 0x24, 0x4800_0000);
        text_section_bytes
    }

    fn write_big_endian_u32(
        destination_bytes: &mut [u8],
        offset: usize,
        value: u32,
    ) {
        destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn write_instruction_word(
        destination_bytes: &mut [u8],
        offset: usize,
        instruction_word: u32,
    ) {
        write_big_endian_u32(destination_bytes, offset, instruction_word);
    }

    fn write_main_ram_bytes(
        main_ram: &mut [u8],
        address: u32,
        source_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let start_offset = main_ram_offset(address)?;
        let end_offset = start_offset
            .checked_add(source_bytes.len())
            .ok_or_else(|| DolrusError::new(format!("test machine main RAM byte range starting at 0x{address:08X} overflowed")))?;
        if end_offset > main_ram.len() {
            return Err(DolrusError::new(format!(
                "test machine main RAM byte range 0x{address:08X}..0x{:08X} exceeds the synthetic MEM1 length",
                u64::from(address) + source_bytes.len() as u64
            )));
        }
        main_ram[start_offset..end_offset].copy_from_slice(source_bytes);
        Ok(())
    }

    fn read_main_ram_bytes(
        main_ram: &[u8],
        address: u32,
        byte_count: usize,
    ) -> Result<Vec<u8>, DolrusError> {
        let start_offset = main_ram_offset(address)?;
        let end_offset = start_offset
            .checked_add(byte_count)
            .ok_or_else(|| DolrusError::new(format!("test machine main RAM byte range starting at 0x{address:08X} overflowed")))?;
        if end_offset > main_ram.len() {
            return Err(DolrusError::new(format!(
                "test machine main RAM byte range 0x{address:08X}..0x{:08X} exceeds the synthetic MEM1 length",
                u64::from(address) + byte_count as u64
            )));
        }
        Ok(main_ram[start_offset..end_offset].to_vec())
    }

    fn main_ram_offset(address: u32) -> Result<usize, DolrusError> {
        if address < TEST_MEM1_BASE_ADDRESS {
            return Err(DolrusError::new(format!(
                "test machine main RAM address 0x{address:08X} is below the synthetic MEM1 base"
            )));
        }

        usize::try_from(address - TEST_MEM1_BASE_ADDRESS)
            .map_err(|_| DolrusError::new(format!("test machine main RAM address 0x{address:08X} does not fit in usize")))
    }
}
