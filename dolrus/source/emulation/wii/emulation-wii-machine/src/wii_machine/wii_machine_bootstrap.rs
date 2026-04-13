use common_errors::DolrusError;
use emulation_wii_loader::WiiProgramLoadReport;

use super::WiiMachine;
use crate::{WiiMachineApploaderBootstrapSurface, WiiMachineBroadwayBootState, wii_main_ram::WiiMainRam};

const WII_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION: u32 = 0x4E80_0020;
const WII_MACHINE_MEM1_SIZE_BYTES: u32 = 0x0180_0000;
const WII_MACHINE_DISC_ID_ADDRESS: u32 = 0x8000_0000;
const WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS: u32 = 0x8000_0020;
const WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_VALUE: u32 = 0x0D15_EA5E;
const WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS: u32 = 0x8000_0024;
const WII_MACHINE_BOOT_FLAGS_WORD_VALUE: u32 = 1;
const WII_MACHINE_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_0028;
const WII_MACHINE_BOARD_MODEL_WORD_ADDRESS: u32 = 0x8000_002C;
const WII_MACHINE_RETAIL_BOARD_MODEL_WORD_VALUE: u32 = 0x23;
const WII_MACHINE_BOOT_STATUS_WORD_ADDRESS: u32 = 0x8000_0030;
const WII_MACHINE_BOOT_STATUS_WORD_VALUE: u32 = 0;
const WII_MACHINE_ARENA_LO_WORD_ADDRESS: u32 = 0x8000_0034;
const WII_MACHINE_ARENA_LO_WORD_VALUE: u32 = 0x817F_EC60;
const WII_MACHINE_TV_MODE_WORD_ADDRESS: u32 = 0x8000_00CC;
const WII_MACHINE_THREAD_INIT_WORD_ADDRESS: u32 = 0x8000_00E4;
const WII_MACHINE_THREAD_INIT_WORD_VALUE: u32 = 0x8008_F7B8;
const WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS: u32 = 0x8000_00F0;
const WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS: u32 = 0x8000_00F4;
const WII_MACHINE_BOOT_PROGRAM_START_WORD_VALUE: u32 = 0x8179_B500;
const WII_MACHINE_BUS_CLOCK_WORD_ADDRESS: u32 = 0x8000_00F8;
const WII_MACHINE_BUS_CLOCK_WORD_VALUE: u32 = 0x0E7B_E2C0;
const WII_MACHINE_CPU_CLOCK_WORD_ADDRESS: u32 = 0x8000_00FC;
const WII_MACHINE_CPU_CLOCK_WORD_VALUE: u32 = 0x2B73_A840;
const WII_MACHINE_EXI_WORD_0_ADDRESS: u32 = 0x8000_30C0;
const WII_MACHINE_EXI_WORD_1_ADDRESS: u32 = 0x8000_30C4;
const WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS: u32 = 0x8000_30D8;
const WII_MACHINE_UNKNOWN_BOOT_WORD_VALUE: u32 = u32::MAX;
const WII_MACHINE_TIME_WORD_ADDRESS: u32 = 0x8000_30DC;
const WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS: u32 = 0x8000_30E0;
const WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS: u32 = 0x8000_30E6;
const WII_MACHINE_DEBUG_CONSOLE_TYPE_HALFWORD_VALUE: u16 = 0x8201;
const WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS: u32 = 0x8000_30F0;
const WII_MACHINE_OS_INIT_BYTE_ADDRESS: u32 = 0x8000_315C;
const WII_MACHINE_OS_INIT_BYTE_VALUE: u8 = 0x80;
const WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS: u32 = 0x8000_315E;
const WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_VALUE: u16 = 0x0113;
const WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS: u32 = 0x8000_3180;
const WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS: u32 = 0x8000_3184;
const WII_MACHINE_GAME_ID_POINTER_WORD_VALUE: u32 = 0x8000_0000;
const WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS: u32 = 0x8000_3194;
const WII_MACHINE_DATA_PARTITION_TYPE_WORD_VALUE: u32 = 0;
const WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS: u32 = 0x8000_3198;

impl WiiMachine {
    /// Builds the first Wii machine bootstrap state from a load report with decrypted apploader bytes.
    pub fn from_program_load_report(load_report: &WiiProgramLoadReport) -> Result<Self, DolrusError> {
        let apploader_bootstrap_image = load_report
            .apploader_bootstrap_image()
            .ok_or_else(|| DolrusError::new("wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"))?;

        let apploader_bootstrap_surface = WiiMachineApploaderBootstrapSurface::new();
        let mut main_ram = WiiMainRam::new();
        seed_bootstrap_low_memory_state(&mut main_ram, load_report)?;
        seed_apploader_bootstrap_surface(&mut main_ram, apploader_bootstrap_surface)?;
        main_ram.write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;

        let mut broadway_boot_state = WiiMachineBroadwayBootState::new(load_report.cpu_model());
        broadway_boot_state.begin_apploader_entry(apploader_bootstrap_surface, apploader_bootstrap_image.entry_point_address());

        Ok(Self {
            apploader_bootstrap_surface,
            broadway_boot_state,
            main_ram,
        })
    }

    #[cfg(test)]
    pub(crate) const fn apploader_bootstrap_surface(&self) -> WiiMachineApploaderBootstrapSurface {
        self.apploader_bootstrap_surface
    }
}

fn seed_apploader_bootstrap_surface(
    main_ram: &mut WiiMainRam,
    apploader_bootstrap_surface: WiiMachineApploaderBootstrapSurface,
) -> Result<(), DolrusError> {
    // Seed the fixed callback surfaces that the first apploader entry call will populate later.
    for callback_table_address in [
        apploader_bootstrap_surface.init_function_pointer_address(),
        apploader_bootstrap_surface.main_function_pointer_address(),
        apploader_bootstrap_surface.close_function_pointer_address(),
        apploader_bootstrap_surface.transfer_target_pointer_address(),
        apploader_bootstrap_surface.transfer_length_pointer_address(),
        apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
    ] {
        main_ram.write_u32(callback_table_address, 0)?;
    }
    main_ram.write_u32(
        apploader_bootstrap_surface.report_stub_address(),
        WII_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION,
    )?;

    Ok(())
}

fn seed_bootstrap_low_memory_state(
    main_ram: &mut WiiMainRam,
    load_report: &WiiProgramLoadReport,
) -> Result<(), DolrusError> {
    let disc_header = load_report.disc_load_report().disc_header();
    let data_partition_word_offset = u32::try_from(load_report.data_partition_metadata().partition_offset_bytes() >> 2).map_err(|_| {
        DolrusError::new(format!(
            "wii machine could not represent data partition word offset {} as u32",
            load_report.data_partition_metadata().partition_offset_bytes() >> 2
        ))
    })?;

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
        (WII_MACHINE_BOOT_STATUS_WORD_ADDRESS, WII_MACHINE_BOOT_STATUS_WORD_VALUE),
        (WII_MACHINE_ARENA_LO_WORD_ADDRESS, WII_MACHINE_ARENA_LO_WORD_VALUE),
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
