use common_errors::DolrusError;

pub const GBA_CARTRIDGE_HEADER_BYTE_COUNT: usize = 0x00C0;

const GBA_HEADER_ENTRY_START_INDEX: usize = 0x0000;
const GBA_HEADER_TITLE_START_INDEX: usize = 0x00A0;
const GBA_HEADER_GAME_CODE_START_INDEX: usize = 0x00AC;
const GBA_HEADER_MAKER_CODE_START_INDEX: usize = 0x00B0;
const GBA_HEADER_FIXED_VALUE_INDEX: usize = 0x00B2;
const GBA_HEADER_MAIN_UNIT_CODE_INDEX: usize = 0x00B3;
const GBA_HEADER_DEVICE_TYPE_INDEX: usize = 0x00B4;
const GBA_HEADER_RESERVED_AREA_START_INDEX: usize = 0x00B5;
const GBA_HEADER_SOFTWARE_VERSION_INDEX: usize = 0x00BC;
const GBA_HEADER_COMPLEMENT_CHECK_INDEX: usize = 0x00BD;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaCartridgeHeader {
    entry_instruction: u32,
    game_title: [u8; 12],
    game_code: [u8; 4],
    maker_code: [u8; 2],
    fixed_value: u8,
    main_unit_code: u8,
    device_type: u8,
    reserved_area: [u8; 7],
    software_version: u8,
    complement_check: u8,
}

impl GbaCartridgeHeader {
    pub fn from_rom_bytes(rom_bytes: &[u8]) -> Result<Self, DolrusError> {
        ensure_header_bytes_available(rom_bytes)?;

        Ok(Self {
            entry_instruction: u32::from_le_bytes(read_header_array(rom_bytes, GBA_HEADER_ENTRY_START_INDEX)),
            game_title: read_header_array(rom_bytes, GBA_HEADER_TITLE_START_INDEX),
            game_code: read_header_array(rom_bytes, GBA_HEADER_GAME_CODE_START_INDEX),
            maker_code: read_header_array(rom_bytes, GBA_HEADER_MAKER_CODE_START_INDEX),
            fixed_value: rom_bytes[GBA_HEADER_FIXED_VALUE_INDEX],
            main_unit_code: rom_bytes[GBA_HEADER_MAIN_UNIT_CODE_INDEX],
            device_type: rom_bytes[GBA_HEADER_DEVICE_TYPE_INDEX],
            reserved_area: read_header_array(rom_bytes, GBA_HEADER_RESERVED_AREA_START_INDEX),
            software_version: rom_bytes[GBA_HEADER_SOFTWARE_VERSION_INDEX],
            complement_check: rom_bytes[GBA_HEADER_COMPLEMENT_CHECK_INDEX],
        })
    }

    pub fn compute_checksum_from_rom_bytes(rom_bytes: &[u8]) -> Result<u8, DolrusError> {
        ensure_header_bytes_available(rom_bytes)?;
        Ok(compute_complement_check(rom_bytes))
    }

    pub const fn entry_instruction(&self) -> u32 {
        self.entry_instruction
    }

    pub const fn game_title(&self) -> &[u8; 12] {
        &self.game_title
    }

    pub fn game_title_text(&self) -> String {
        ascii_field_text(&self.game_title)
    }

    pub const fn game_code(&self) -> &[u8; 4] {
        &self.game_code
    }

    pub fn game_code_text(&self) -> String {
        ascii_field_text(&self.game_code)
    }

    pub const fn maker_code(&self) -> &[u8; 2] {
        &self.maker_code
    }

    pub fn maker_code_text(&self) -> String {
        ascii_field_text(&self.maker_code)
    }

    pub const fn fixed_value(&self) -> u8 {
        self.fixed_value
    }

    pub const fn main_unit_code(&self) -> u8 {
        self.main_unit_code
    }

    pub const fn device_type(&self) -> u8 {
        self.device_type
    }

    pub const fn reserved_area(&self) -> &[u8; 7] {
        &self.reserved_area
    }

    pub const fn software_version(&self) -> u8 {
        self.software_version
    }

    pub const fn complement_check(&self) -> u8 {
        self.complement_check
    }

    pub fn computed_complement_check(&self) -> u8 {
        let mut header_bytes = [0u8; GBA_CARTRIDGE_HEADER_BYTE_COUNT];
        header_bytes[GBA_HEADER_TITLE_START_INDEX..GBA_HEADER_TITLE_START_INDEX + self.game_title.len()].copy_from_slice(&self.game_title);
        header_bytes[GBA_HEADER_GAME_CODE_START_INDEX..GBA_HEADER_GAME_CODE_START_INDEX + self.game_code.len()].copy_from_slice(&self.game_code);
        header_bytes[GBA_HEADER_MAKER_CODE_START_INDEX..GBA_HEADER_MAKER_CODE_START_INDEX + self.maker_code.len()].copy_from_slice(&self.maker_code);
        header_bytes[GBA_HEADER_FIXED_VALUE_INDEX] = self.fixed_value;
        header_bytes[GBA_HEADER_MAIN_UNIT_CODE_INDEX] = self.main_unit_code;
        header_bytes[GBA_HEADER_DEVICE_TYPE_INDEX] = self.device_type;
        header_bytes[GBA_HEADER_RESERVED_AREA_START_INDEX..GBA_HEADER_RESERVED_AREA_START_INDEX + self.reserved_area.len()]
            .copy_from_slice(&self.reserved_area);
        header_bytes[GBA_HEADER_SOFTWARE_VERSION_INDEX] = self.software_version;

        compute_complement_check(&header_bytes)
    }

    pub fn has_valid_complement_check(&self) -> bool {
        self.complement_check == self.computed_complement_check()
    }
}

fn ensure_header_bytes_available(rom_bytes: &[u8]) -> Result<(), DolrusError> {
    if rom_bytes.len() < GBA_CARTRIDGE_HEADER_BYTE_COUNT {
        return Err(DolrusError::new(format!(
            "gba cartridge header requires at least {GBA_CARTRIDGE_HEADER_BYTE_COUNT} bytes but received {}",
            rom_bytes.len()
        )));
    }

    Ok(())
}

fn compute_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[GBA_HEADER_TITLE_START_INDEX..=GBA_HEADER_SOFTWARE_VERSION_INDEX]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn read_header_array<const BYTE_COUNT: usize>(
    rom_bytes: &[u8],
    start_index: usize,
) -> [u8; BYTE_COUNT] {
    let mut header_bytes = [0u8; BYTE_COUNT];
    header_bytes.copy_from_slice(&rom_bytes[start_index..start_index + BYTE_COUNT]);
    header_bytes
}

fn ascii_field_text(field_bytes: &[u8]) -> String {
    let text_byte_count = field_bytes
        .iter()
        .position(|byte_value| *byte_value == 0)
        .unwrap_or(field_bytes.len());

    String::from_utf8_lossy(&field_bytes[..text_byte_count]).into_owned()
}
