use common_errors::DolrusError;

use crate::validate_gc_wii_mem1_range;

const GC_WII_EXECUTABLE_DOL_HEADER_BYTE_COUNT: usize = 0x100;
const GC_WII_EXECUTABLE_DOL_TEXT_SECTION_COUNT: usize = 7;
const GC_WII_EXECUTABLE_DOL_DATA_SECTION_COUNT: usize = 11;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GcWiiExecutableDolSectionKind {
    Text,
    Data,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiExecutableDolSection {
    kind: GcWiiExecutableDolSectionKind,
    load_address: u32,
    bytes: Vec<u8>,
}

impl GcWiiExecutableDolSection {
    fn new(
        kind: GcWiiExecutableDolSectionKind,
        load_address: u32,
        bytes: Vec<u8>,
    ) -> Self {
        Self { kind, load_address, bytes }
    }

    #[cfg(test)]
    pub(crate) const fn kind(&self) -> GcWiiExecutableDolSectionKind {
        self.kind
    }

    pub const fn load_address(&self) -> u32 {
        self.load_address
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiExecutableDolImage {
    sections: Vec<GcWiiExecutableDolSection>,
    bss_start_address: u32,
    bss_byte_count: u32,
    entry_point_address: u32,
    byte_count: usize,
}

impl GcWiiExecutableDolImage {
    pub fn parse(source_bytes: &[u8]) -> Result<Self, DolrusError> {
        if source_bytes.len() < GC_WII_EXECUTABLE_DOL_HEADER_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gc/wii executable DOL image requires at least {GC_WII_EXECUTABLE_DOL_HEADER_BYTE_COUNT} bytes but received {}",
                source_bytes.len()
            )));
        }

        let mut sections = Vec::new();
        let mut load_regions = Vec::new();
        let mut required_byte_count = GC_WII_EXECUTABLE_DOL_HEADER_BYTE_COUNT;

        for text_section_index in 0..GC_WII_EXECUTABLE_DOL_TEXT_SECTION_COUNT {
            let section_offset = read_big_endian_u32(source_bytes, text_section_index * 4)?;
            let load_address = read_big_endian_u32(source_bytes, 0x48 + (text_section_index * 4))?;
            let section_byte_count = read_big_endian_u32(source_bytes, 0x90 + (text_section_index * 4))?;
            if let Some((section, section_end_offset)) = parse_section(
                source_bytes,
                text_section_index,
                GcWiiExecutableDolSectionKind::Text,
                section_offset,
                load_address,
                section_byte_count,
            )? {
                register_load_region(&mut load_regions, format!("section {text_section_index}"), load_address, section_byte_count)?;
                required_byte_count = required_byte_count.max(section_end_offset);
                sections.push(section);
            }
        }

        for data_section_index in 0..GC_WII_EXECUTABLE_DOL_DATA_SECTION_COUNT {
            let section_offset = read_big_endian_u32(source_bytes, 0x1C + (data_section_index * 4))?;
            let load_address = read_big_endian_u32(source_bytes, 0x64 + (data_section_index * 4))?;
            let section_byte_count = read_big_endian_u32(source_bytes, 0xAC + (data_section_index * 4))?;
            if let Some((section, section_end_offset)) = parse_section(
                source_bytes,
                GC_WII_EXECUTABLE_DOL_TEXT_SECTION_COUNT + data_section_index,
                GcWiiExecutableDolSectionKind::Data,
                section_offset,
                load_address,
                section_byte_count,
            )? {
                register_load_region(
                    &mut load_regions,
                    format!("section {}", GC_WII_EXECUTABLE_DOL_TEXT_SECTION_COUNT + data_section_index),
                    load_address,
                    section_byte_count,
                )?;
                required_byte_count = required_byte_count.max(section_end_offset);
                sections.push(section);
            }
        }

        let bss_start_address = read_big_endian_u32(source_bytes, 0xD8)?;
        let bss_byte_count = read_big_endian_u32(source_bytes, 0xDC)?;
        register_load_region(&mut load_regions, String::from("bss"), bss_start_address, bss_byte_count)?;
        let entry_point_address = read_big_endian_u32(source_bytes, 0xE0)?;
        validate_entry_point_address(&sections, entry_point_address)?;

        Ok(Self {
            sections,
            bss_start_address,
            bss_byte_count,
            entry_point_address,
            byte_count: required_byte_count,
        })
    }

    pub fn sections(&self) -> &[GcWiiExecutableDolSection] {
        &self.sections
    }

    pub const fn bss_start_address(&self) -> u32 {
        self.bss_start_address
    }

    pub const fn bss_byte_count(&self) -> u32 {
        self.bss_byte_count
    }

    pub const fn entry_point_address(&self) -> u32 {
        self.entry_point_address
    }

    pub const fn byte_count(&self) -> usize {
        self.byte_count
    }
}

fn parse_section(
    source_bytes: &[u8],
    section_index: usize,
    kind: GcWiiExecutableDolSectionKind,
    section_offset: u32,
    load_address: u32,
    section_byte_count: u32,
) -> Result<Option<(GcWiiExecutableDolSection, usize)>, DolrusError> {
    if section_byte_count == 0 {
        return Ok(None);
    }

    let section_start_offset = usize::try_from(section_offset).map_err(|_| {
        DolrusError::new(format!(
            "gc/wii executable DOL image section {section_index} offset {section_offset} does not fit in host usize"
        ))
    })?;
    let section_byte_count = usize::try_from(section_byte_count).map_err(|_| {
        DolrusError::new(format!(
            "gc/wii executable DOL image section {section_index} byte count does not fit in host usize"
        ))
    })?;
    let section_end_offset = section_start_offset
        .checked_add(section_byte_count)
        .ok_or_else(|| DolrusError::new(format!("gc/wii executable DOL image section {section_index} byte range overflowed")))?;
    if section_end_offset > source_bytes.len() {
        return Err(DolrusError::new(format!(
            "gc/wii executable DOL image section {section_index} byte range {section_start_offset}..{section_end_offset} exceeds source length {}",
            source_bytes.len()
        )));
    }

    Ok(Some((
        GcWiiExecutableDolSection::new(kind, load_address, source_bytes[section_start_offset..section_end_offset].to_vec()),
        section_end_offset,
    )))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GcWiiExecutableDolLoadRegion {
    label: String,
    start_address: u32,
    exclusive_end_address: u64,
}

impl GcWiiExecutableDolLoadRegion {
    fn new(
        label: String,
        start_address: u32,
        byte_count: u32,
    ) -> Result<Self, DolrusError> {
        let exclusive_end_address = u64::from(start_address) + u64::from(byte_count);
        if exclusive_end_address > (u64::from(u32::MAX) + 1) {
            return Err(DolrusError::new(format!(
                "gc/wii executable DOL image {label} load range starting at 0x{start_address:08X} with {byte_count} bytes overflowed the 32-bit address space"
            )));
        }

        Ok(Self {
            label,
            start_address,
            exclusive_end_address,
        })
    }

    fn overlaps(
        &self,
        other: &Self,
    ) -> bool {
        u64::from(self.start_address) < other.exclusive_end_address && u64::from(other.start_address) < self.exclusive_end_address
    }
}

fn register_load_region(
    load_regions: &mut Vec<GcWiiExecutableDolLoadRegion>,
    label: String,
    start_address: u32,
    byte_count: u32,
) -> Result<(), DolrusError> {
    if byte_count == 0 {
        return Ok(());
    }

    let load_region = GcWiiExecutableDolLoadRegion::new(label, start_address, byte_count)?;
    validate_gc_wii_mem1_range(
        "gc/wii executable DOL image",
        &load_region.label,
        load_region.start_address,
        load_region.exclusive_end_address,
    )?;
    if let Some(overlapping_region) = load_regions
        .iter()
        .find(|existing_region| existing_region.overlaps(&load_region))
    {
        return Err(DolrusError::new(format!(
            "gc/wii executable DOL image {} load range 0x{:08X}..0x{:08X} overlaps {} load range 0x{:08X}..0x{:08X}",
            load_region.label,
            u64::from(load_region.start_address),
            load_region.exclusive_end_address,
            overlapping_region.label,
            u64::from(overlapping_region.start_address),
            overlapping_region.exclusive_end_address,
        )));
    }

    load_regions.push(load_region);
    Ok(())
}

fn validate_entry_point_address(
    sections: &[GcWiiExecutableDolSection],
    entry_point_address: u32,
) -> Result<(), DolrusError> {
    let entry_point_address = u64::from(entry_point_address);
    if sections.iter().any(|section| {
        let section_start_address = u64::from(section.load_address());
        let section_exclusive_end_address = section_start_address + section.byte_count() as u64;
        entry_point_address >= section_start_address && entry_point_address < section_exclusive_end_address
    }) {
        return Ok(());
    }

    let loaded_section_ranges = if sections.is_empty() {
        String::from("none")
    } else {
        sections
            .iter()
            .map(|section| {
                let section_start_address = u64::from(section.load_address());
                let section_exclusive_end_address = section_start_address + section.byte_count() as u64;
                format!("0x{section_start_address:08X}..0x{section_exclusive_end_address:08X}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };

    Err(DolrusError::new(format!(
        "gc/wii executable DOL image entry point 0x{entry_point_address:08X} falls outside loaded section ranges {loaded_section_ranges}"
    )))
}

fn read_big_endian_u32(
    source_bytes: &[u8],
    offset: usize,
) -> Result<u32, DolrusError> {
    let end_offset = offset
        .checked_add(4)
        .ok_or_else(|| DolrusError::new(format!("gc/wii executable DOL image header offset {offset} overflowed")))?;
    let word_bytes = source_bytes.get(offset..end_offset).ok_or_else(|| {
        DolrusError::new(format!(
            "gc/wii executable DOL image header byte range {offset}..{end_offset} exceeds source length {}",
            source_bytes.len()
        ))
    })?;
    let mut fixed_word_bytes = [0; 4];
    fixed_word_bytes.copy_from_slice(word_bytes);
    Ok(u32::from_be_bytes(fixed_word_bytes))
}

#[cfg(test)]
mod tests {
    use super::{GcWiiExecutableDolImage, GcWiiExecutableDolSectionKind};

    #[test]
    fn parses_text_and_data_sections_from_dol_bytes() {
        let dol_bytes = build_sample_dol_bytes();

        let dol_image = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap();

        assert_eq!(dol_image.sections().len(), 2);
        assert_eq!(dol_image.sections()[0].kind(), GcWiiExecutableDolSectionKind::Text);
        assert_eq!(dol_image.sections()[0].load_address(), 0x8000_3100);
        assert_eq!(dol_image.sections()[0].bytes(), &build_sample_text_section_bytes());
        assert_eq!(dol_image.sections()[1].kind(), GcWiiExecutableDolSectionKind::Data);
        assert_eq!(dol_image.sections()[1].load_address(), 0x8000_3200);
        assert_eq!(dol_image.sections()[1].bytes(), &[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        assert_eq!(dol_image.bss_start_address(), 0x8000_4000);
        assert_eq!(dol_image.bss_byte_count(), 0x30);
        assert_eq!(dol_image.entry_point_address(), 0x8000_3100);
        assert_eq!(dol_image.byte_count(), 0x12E);
    }

    #[test]
    fn rejects_dol_headers_smaller_than_the_required_fixed_header() {
        let parse_error = GcWiiExecutableDolImage::parse(&vec![0; 0x80]).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image requires at least 256 bytes but received 128"
        );
    }

    #[test]
    fn rejects_section_ranges_that_extend_past_the_source_bytes() {
        let mut dol_bytes = build_sample_dol_bytes();
        dol_bytes.truncate(0x110);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image section 0 byte range 256..296 exceeds source length 272"
        );
    }

    #[test]
    fn rejects_section_load_ranges_that_overflow_the_u32_address_space() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0x48, 0xFFFF_FFF0);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image section 0 load range starting at 0xFFFFFFF0 with 40 bytes overflowed the 32-bit address space"
        );
    }

    #[test]
    fn rejects_section_load_ranges_that_start_before_mem1() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0x48, 0x7FFF_FFFC);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image section 0 load range 0x7FFFFFFC..0x80000024 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    #[test]
    fn rejects_bss_ranges_that_extend_past_mem1() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0xD8, 0x817F_FFF0);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image bss load range 0x817FFFF0..0x81800020 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    #[test]
    fn rejects_overlapping_loaded_sections() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3110);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image section 7 load range 0x80003110..0x80003116 overlaps section 0 load range 0x80003100..0x80003128"
        );
    }

    #[test]
    fn rejects_bss_ranges_that_overlap_loaded_sections() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_3118);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image bss load range 0x80003118..0x80003148 overlaps section 0 load range 0x80003100..0x80003128"
        );
    }

    #[test]
    fn accepts_entry_points_inside_a_loaded_data_section() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3202);

        let dol_image = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap();

        assert_eq!(dol_image.entry_point_address(), 0x8000_3202);
    }

    #[test]
    fn rejects_entry_points_outside_loaded_sections() {
        let mut dol_bytes = build_sample_dol_bytes();
        write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3128);

        let parse_error = GcWiiExecutableDolImage::parse(&dol_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gc/wii executable DOL image entry point 0x80003128 falls outside loaded section ranges 0x80003100..0x80003128, 0x80003200..0x80003206"
        );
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
}
