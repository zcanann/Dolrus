use common_errors::DolrusError;
use emulation_common_loader::GcWiiReservedMem1Region;

use crate::GameCubeIplApploaderHandoffState;

const GAMECUBE_BOOTSTRAP_APPLOADER_REPORT_SURFACE_START_ADDRESS: u32 = 0x8130_0000;
const GAMECUBE_BOOTSTRAP_APPLOADER_REPORT_SURFACE_BYTE_COUNT: u32 = 0x10;

pub fn build_gamecube_bootstrap_mem1_reservations(
    ipl_apploader_handoff_state: Option<&GameCubeIplApploaderHandoffState>
) -> Result<Vec<GcWiiReservedMem1Region>, DolrusError> {
    let mut reserved_regions = vec![GcWiiReservedMem1Region::new(
        "retained apploader report surface",
        GAMECUBE_BOOTSTRAP_APPLOADER_REPORT_SURFACE_START_ADDRESS,
        GAMECUBE_BOOTSTRAP_APPLOADER_REPORT_SURFACE_BYTE_COUNT,
    )];

    let Some(ipl_apploader_handoff_state) = ipl_apploader_handoff_state else {
        return Ok(reserved_regions);
    };

    let boot_header_byte_count = u32::try_from(ipl_apploader_handoff_state.boot_header_block().bytes().len()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube bootstrap reservation builder could not represent retained IPL boot header size {} as u32",
            ipl_apploader_handoff_state.boot_header_block().bytes().len()
        ))
    })?;
    let bi2_byte_count = u32::try_from(ipl_apploader_handoff_state.bi2_block().bytes().len()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube bootstrap reservation builder could not represent retained IPL BI2 size {} as u32",
            ipl_apploader_handoff_state.bi2_block().bytes().len()
        ))
    })?;
    reserved_regions.push(GcWiiReservedMem1Region::new(
        "retained IPL boot header",
        ipl_apploader_handoff_state
            .boot_header_block()
            .main_ram_address(),
        boot_header_byte_count,
    ));
    reserved_regions.push(GcWiiReservedMem1Region::new(
        "retained IPL BI2",
        ipl_apploader_handoff_state.bi2_block().main_ram_address(),
        bi2_byte_count,
    ));
    for retained_low_memory_word in ipl_apploader_handoff_state.low_memory_words().iter().copied() {
        reserved_regions.push(GcWiiReservedMem1Region::new(
            format!("retained IPL low-memory word at 0x{:08X}", retained_low_memory_word.main_ram_address()),
            retained_low_memory_word.main_ram_address(),
            4,
        ));
    }

    Ok(reserved_regions)
}

#[cfg(test)]
mod tests {
    use super::build_gamecube_bootstrap_mem1_reservations;
    use crate::{GameCubeIplApploaderHandoffState, GameCubeIplBi2Block, GameCubeIplBootHeaderBlock};

    #[test]
    fn builds_the_default_report_surface_reservation_without_ipl_handoff_state() {
        let reserved_regions = build_gamecube_bootstrap_mem1_reservations(None).unwrap();

        assert_eq!(reserved_regions.len(), 1);
        assert_eq!(
            reserved_regions,
            vec![emulation_common_loader::GcWiiReservedMem1Region::new(
                "retained apploader report surface",
                0x8130_0000,
                0x10
            )]
        );
    }

    #[test]
    fn adds_ipl_retained_bootstrap_reservations_when_handoff_state_is_present() {
        let handoff_state = GameCubeIplApploaderHandoffState::from_disc_region_code_and_blocks(
            'E',
            GameCubeIplBootHeaderBlock::new([
                b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
            ]),
            {
                let mut bi2_bytes = [0u8; 0x2000];
                bi2_bytes[0x04..0x08].copy_from_slice(&0x0180_0000u32.to_be_bytes());
                GameCubeIplBi2Block::new(bi2_bytes)
            },
        );

        let reserved_regions = build_gamecube_bootstrap_mem1_reservations(Some(&handoff_state)).unwrap();

        assert_eq!(
            reserved_regions[0],
            emulation_common_loader::GcWiiReservedMem1Region::new("retained apploader report surface", 0x8130_0000, 0x10)
        );
        assert_eq!(
            reserved_regions[1],
            emulation_common_loader::GcWiiReservedMem1Region::new("retained IPL boot header", 0x8000_0000, 0x20)
        );
        assert_eq!(
            reserved_regions[2],
            emulation_common_loader::GcWiiReservedMem1Region::new("retained IPL BI2", 0x817F_DF80, 0x2000)
        );
        assert_eq!(
            reserved_regions[3],
            emulation_common_loader::GcWiiReservedMem1Region::new("retained IPL low-memory word at 0x80000020", 0x8000_0020, 4)
        );
        assert_eq!(
            reserved_regions.last().unwrap(),
            &emulation_common_loader::GcWiiReservedMem1Region::new("retained IPL low-memory word at 0x80000C00", 0x8000_0C00, 4)
        );
        assert_eq!(reserved_regions.len(), 15);
    }
}
