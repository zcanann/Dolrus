use common_errors::DolrusError;
use emulation_wii_loader::WiiProgramLoadReport;

use super::wii_machine_bootstrap_file_system_table::WiiMachineBootstrapFileSystemTableLayout;
use crate::wii_main_ram::WiiMainRam;

pub(super) const WII_MACHINE_MEM1_SIZE_BYTES: u32 = 0x0180_0000;
pub(super) const WII_MACHINE_DISC_ID_ADDRESS: u32 = 0x8000_0000;
pub(super) const WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS: u32 = 0x8000_0020;
pub(super) const WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE: u32 = 0x0D15_EA5E;
pub(super) const WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS: u32 = 0x8000_0024;
pub(super) const WII_MACHINE_BOOT_FLAGS_WORD_VALUE: u32 = 1;
pub(super) const WII_MACHINE_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_0028;
pub(super) const WII_MACHINE_BOARD_MODEL_WORD_ADDRESS: u32 = 0x8000_002C;
pub(super) const WII_MACHINE_RETAIL_BOARD_MODEL_WORD_VALUE: u32 = 0x23;
pub(super) const WII_MACHINE_ARENA_LOW_WORD_ADDRESS: u32 = 0x8000_0030;
pub(super) const WII_MACHINE_ARENA_LOW_WORD_VALUE: u32 = 0;
pub(super) const WII_MACHINE_ARENA_HIGH_WORD_ADDRESS: u32 = 0x8000_0034;
const WII_MACHINE_DEFAULT_ARENA_HIGH_WORD_VALUE: u32 = 0x817F_EC60;
pub(super) const WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS: u32 = 0x8000_0038;
pub(super) const WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS: u32 = 0x8000_003C;
pub(super) const WII_MACHINE_TV_MODE_WORD_ADDRESS: u32 = 0x8000_00CC;
pub(super) const WII_MACHINE_THREAD_INIT_WORD_ADDRESS: u32 = 0x8000_00E4;
pub(super) const WII_MACHINE_THREAD_INIT_WORD_VALUE: u32 = 0x8008_F7B8;
pub(super) const WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_00F0;
pub(super) const WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS: u32 = 0x8000_00F4;
pub(super) const WII_MACHINE_BOOT_PROGRAM_START_WORD_VALUE: u32 = 0x8179_B500;
pub(super) const WII_MACHINE_BUS_CLOCK_WORD_ADDRESS: u32 = 0x8000_00F8;
pub(super) const WII_MACHINE_BUS_CLOCK_WORD_VALUE: u32 = 0x0E7B_E2C0;
pub(super) const WII_MACHINE_CPU_CLOCK_WORD_ADDRESS: u32 = 0x8000_00FC;
pub(super) const WII_MACHINE_CPU_CLOCK_WORD_VALUE: u32 = 0x2B73_A840;
pub(super) const WII_MACHINE_EXI_WORD_0_ADDRESS: u32 = 0x8000_30C0;
pub(super) const WII_MACHINE_EXI_WORD_1_ADDRESS: u32 = 0x8000_30C4;
pub(super) const WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS: u32 = 0x8000_30D8;
pub(super) const WII_MACHINE_UNKNOWN_BOOT_WORD_VALUE: u32 = u32::MAX;
pub(super) const WII_MACHINE_TIME_WORD_ADDRESS: u32 = 0x8000_30DC;
pub(super) const WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS: u32 = 0x8000_30E0;
pub(super) const WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS: u32 = 0x8000_30E6;
pub(super) const WII_MACHINE_DEBUG_CONSOLE_TYPE_HALFWORD_VALUE: u16 = 0x8201;
pub(super) const WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS: u32 = 0x8000_30F0;
pub(super) const WII_MACHINE_OS_INIT_BYTE_ADDRESS: u32 = 0x8000_315C;
pub(super) const WII_MACHINE_OS_INIT_BYTE_VALUE: u8 = 0x80;
pub(super) const WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS: u32 = 0x8000_315E;
pub(super) const WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_VALUE: u16 = 0x0113;
pub(super) const WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS: u32 = 0x8000_3180;
pub(super) const WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS: u32 = 0x8000_3184;
const WII_MACHINE_GAME_ID_POINTER_WORD_VALUE: u32 = 0x8000_0000;
pub(super) const WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS: u32 = 0x8000_3194;
const WII_MACHINE_DATA_PARTITION_TYPE_WORD_VALUE: u32 = 0;
pub(super) const WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS: u32 = 0x8000_3198;

/// Seeds the fixed Wii low-memory state that early BS2/apploader startup expects.
pub(super) fn seed_bootstrap_low_memory_state(
    main_ram: &mut WiiMainRam,
    load_report: &WiiProgramLoadReport,
    fst_layout: Option<WiiMachineBootstrapFileSystemTableLayout>,
) -> Result<(), DolrusError> {
    let disc_header = load_report.disc_load_report().disc_header();
    let data_partition_word_offset = u32::try_from(load_report.data_partition_metadata().partition_offset_bytes() >> 2).map_err(|_| {
        DolrusError::new(format!(
            "wii machine could not represent data partition word offset {} as u32",
            load_report.data_partition_metadata().partition_offset_bytes() >> 2
        ))
    })?;
    let arena_high_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::destination_address)
        .unwrap_or(WII_MACHINE_DEFAULT_ARENA_HIGH_WORD_VALUE);
    let file_system_table_start_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::destination_address)
        .unwrap_or(0);
    let file_system_table_maximum_size_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::maximum_size_bytes)
        .unwrap_or(0);

    main_ram.write_bytes(WII_MACHINE_DISC_ID_ADDRESS, disc_header.disc_id_bytes())?;
    main_ram.write_bytes(WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS, &disc_header.disc_id_bytes()[..4])?;

    for (address, value) in [
        (
            WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS,
            WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE,
        ),
        (WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS, WII_MACHINE_BOOT_FLAGS_WORD_VALUE),
        (WII_MACHINE_MEM1_SIZE_WORD_ADDRESS, WII_MACHINE_MEM1_SIZE_BYTES),
        (WII_MACHINE_BOARD_MODEL_WORD_ADDRESS, WII_MACHINE_RETAIL_BOARD_MODEL_WORD_VALUE),
        (WII_MACHINE_ARENA_LOW_WORD_ADDRESS, WII_MACHINE_ARENA_LOW_WORD_VALUE),
        (WII_MACHINE_ARENA_HIGH_WORD_ADDRESS, arena_high_word_value),
        (WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS, file_system_table_start_word_value),
        (
            WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS,
            file_system_table_maximum_size_word_value,
        ),
        (
            WII_MACHINE_TV_MODE_WORD_ADDRESS,
            if is_pal_region_code(load_report.disc_identity().region_code()) {
                1
            } else {
                0
            },
        ),
        (WII_MACHINE_THREAD_INIT_WORD_ADDRESS, WII_MACHINE_THREAD_INIT_WORD_VALUE),
        (WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS, WII_MACHINE_MEM1_SIZE_BYTES),
        (WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS, WII_MACHINE_BOOT_PROGRAM_START_WORD_VALUE),
        (WII_MACHINE_BUS_CLOCK_WORD_ADDRESS, WII_MACHINE_BUS_CLOCK_WORD_VALUE),
        (WII_MACHINE_CPU_CLOCK_WORD_ADDRESS, WII_MACHINE_CPU_CLOCK_WORD_VALUE),
        (WII_MACHINE_EXI_WORD_0_ADDRESS, 0),
        (WII_MACHINE_EXI_WORD_1_ADDRESS, 0),
        (WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS, WII_MACHINE_UNKNOWN_BOOT_WORD_VALUE),
        (WII_MACHINE_TIME_WORD_ADDRESS, 0),
        (WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS, 0),
        (WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS, WII_MACHINE_GAME_ID_POINTER_WORD_VALUE),
        (WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS, WII_MACHINE_DATA_PARTITION_TYPE_WORD_VALUE),
        (WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS, data_partition_word_offset),
    ] {
        main_ram.write_u32(address, value)?;
    }

    main_ram.write_u16(WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS, 0)?;
    main_ram.write_u16(WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS, WII_MACHINE_DEBUG_CONSOLE_TYPE_HALFWORD_VALUE)?;
    main_ram.write_u8(WII_MACHINE_OS_INIT_BYTE_ADDRESS, WII_MACHINE_OS_INIT_BYTE_VALUE)?;
    main_ram.write_u16(
        WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS,
        WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_VALUE,
    )?;

    Ok(())
}

const fn is_pal_region_code(region_code: char) -> bool {
    matches!(region_code, 'A' | 'E')
}
