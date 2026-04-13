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
pub(super) const WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS: u32 = 0x8000_3194;
pub(super) const WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS: u32 = 0x8000_3198;

/// Seeds the fixed Wii low-memory state that early BS2/apploader startup expects.
pub(super) fn seed_bootstrap_low_memory_state(
    main_ram: &mut WiiMainRam,
    load_report: &WiiProgramLoadReport,
    fst_layout: Option<WiiMachineBootstrapFileSystemTableLayout>,
) -> Result<(), DolrusError> {
    let disc_partition_handoff = load_report.bootstrap_disc_partition_handoff()?;
    let bootstrap_system_configuration = load_report.bootstrap_system_configuration();
    let arena_high_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::destination_address)
        .unwrap_or(WII_MACHINE_DEFAULT_ARENA_HIGH_WORD_VALUE);
    let file_system_table_start_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::destination_address)
        .unwrap_or(0);
    let file_system_table_maximum_size_word_value = fst_layout
        .map(WiiMachineBootstrapFileSystemTableLayout::maximum_size_bytes)
        .unwrap_or(0);

    main_ram.write_bytes(WII_MACHINE_DISC_ID_ADDRESS, &disc_partition_handoff.disc_id_bytes())?;
    main_ram.write_bytes(WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS, &disc_partition_handoff.running_game_id_bytes())?;

    for (address, value) in [
        (
            WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS,
            bootstrap_system_configuration.booted_from_bootrom_magic_word_value(),
        ),
        (WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS, bootstrap_system_configuration.boot_flags_word_value()),
        (WII_MACHINE_MEM1_SIZE_WORD_ADDRESS, bootstrap_system_configuration.mem1_size_bytes()),
        (WII_MACHINE_BOARD_MODEL_WORD_ADDRESS, bootstrap_system_configuration.board_model_word_value()),
        (WII_MACHINE_ARENA_LOW_WORD_ADDRESS, bootstrap_system_configuration.arena_low_word_value()),
        (WII_MACHINE_ARENA_HIGH_WORD_ADDRESS, arena_high_word_value),
        (WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS, file_system_table_start_word_value),
        (
            WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS,
            file_system_table_maximum_size_word_value,
        ),
        (WII_MACHINE_TV_MODE_WORD_ADDRESS, bootstrap_system_configuration.tv_mode_word_value()),
        (WII_MACHINE_THREAD_INIT_WORD_ADDRESS, bootstrap_system_configuration.thread_init_word_value()),
        (WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS, bootstrap_system_configuration.mem1_size_bytes()),
        (
            WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS,
            bootstrap_system_configuration.boot_program_start_word_value(),
        ),
        (WII_MACHINE_BUS_CLOCK_WORD_ADDRESS, bootstrap_system_configuration.bus_clock_word_value()),
        (WII_MACHINE_CPU_CLOCK_WORD_ADDRESS, bootstrap_system_configuration.cpu_clock_word_value()),
        (WII_MACHINE_EXI_WORD_0_ADDRESS, bootstrap_system_configuration.exi_word_0_value()),
        (WII_MACHINE_EXI_WORD_1_ADDRESS, bootstrap_system_configuration.exi_word_1_value()),
        (WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS, bootstrap_system_configuration.unknown_boot_word_value()),
        (WII_MACHINE_TIME_WORD_ADDRESS, bootstrap_system_configuration.time_word_value()),
        (
            WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS,
            bootstrap_system_configuration.apploader_state_word_value(),
        ),
        (WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS, disc_partition_handoff.game_id_pointer_address()),
        (WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS, disc_partition_handoff.partition_type_word_value()),
        (WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS, disc_partition_handoff.partition_word_offset()),
    ] {
        main_ram.write_u32(address, value)?;
    }

    main_ram.write_u16(WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS, bootstrap_system_configuration.pad_init_halfword_value())?;
    main_ram.write_u16(
        WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS,
        bootstrap_system_configuration.console_type_halfword_value(),
    )?;
    main_ram.write_u8(WII_MACHINE_OS_INIT_BYTE_ADDRESS, bootstrap_system_configuration.os_init_byte_value())?;
    main_ram.write_u16(
        WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS,
        bootstrap_system_configuration.boot_program_version_halfword_value(),
    )?;

    Ok(())
}
