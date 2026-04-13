use common_errors::DolrusError;
use emulation_gamecube_loader::{GameCubeBootPath, GameCubeProgramLoadReport};

use super::GameCubeMachine;
use crate::{GameCubeMachineApploaderBootstrapSurface, GameCubeMachineGekkoBootPhase, GameCubeMachineGekkoBootState, gamecube_main_ram::GameCubeMainRam};

const GAMECUBE_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION: u32 = 0x4E80_0020;
const GAMECUBE_MACHINE_DIRECT_DISC_STACK_POINTER: u32 = 0x816F_FFF0;
const GAMECUBE_MACHINE_DIRECT_DISC_SMALL_DATA_AREA2_BASE: u32 = 0;
const GAMECUBE_MACHINE_DIRECT_DISC_SMALL_DATA_AREA_BASE: u32 = 0;

impl GameCubeMachine {
    /// Builds the first direct-disc GameCube machine bootstrap state from a typed load report.
    pub fn from_program_load_report(load_report: &GameCubeProgramLoadReport) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = GameCubeMachineApploaderBootstrapSurface::new();
        let mut main_ram = GameCubeMainRam::new();
        let mut gekko_boot_state = GameCubeMachineGekkoBootState::new(load_report.cpu_model());
        match load_report.boot_path() {
            GameCubeBootPath::OpticalDisc => {
                seed_apploader_bootstrap_surface(&mut main_ram, apploader_bootstrap_surface)?;
                let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
                main_ram.write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;
                gekko_boot_state.begin_apploader_entry(apploader_bootstrap_surface, apploader_bootstrap_image.entry_point_address());
            }
            GameCubeBootPath::IplThenOpticalDisc => {
                let ipl_bootstrap_image = load_report
                    .ipl_bootstrap_image()
                    .ok_or_else(|| DolrusError::new("gamecube machine requires an IPL bootstrap image in the load report before IPL boot can begin"))?;
                main_ram.write_bytes(ipl_bootstrap_image.load_address(), ipl_bootstrap_image.bytes())?;
                gekko_boot_state.begin_ipl(ipl_bootstrap_image.entry_point_address());
            }
        }

        Ok(Self {
            apploader_bootstrap_surface,
            apploader_entry_function_table: None,
            expected_machine_state_register: load_report.cpu_model().default_machine_state_register,
            expected_stack_pointer_register_value: GAMECUBE_MACHINE_DIRECT_DISC_STACK_POINTER,
            expected_small_data_area2_base_register_value: GAMECUBE_MACHINE_DIRECT_DISC_SMALL_DATA_AREA2_BASE,
            expected_small_data_area_base_register_value: GAMECUBE_MACHINE_DIRECT_DISC_SMALL_DATA_AREA_BASE,
            gekko_boot_state,
            retained_ipl_apploader_handoff_state: load_report.ipl_apploader_handoff_state().cloned(),
            main_dol_image: load_report.main_dol_image().clone(),
            main_ram,
        })
    }

    /// Stages the apploader entry boundary after an IPL-backed boot reaches the BS2 handoff point.
    pub fn begin_apploader_entry_from_ipl_load_report(
        &mut self,
        load_report: &GameCubeProgramLoadReport,
    ) -> Result<(), DolrusError> {
        if self.gekko_boot_state.boot_phase() != GameCubeMachineGekkoBootPhase::Ipl {
            return Err(DolrusError::new(format!(
                "gamecube machine can only begin the apploader entry handoff from the ipl phase but the current phase is {}",
                self.gekko_boot_state.boot_phase().as_str()
            )));
        }

        seed_apploader_bootstrap_surface(&mut self.main_ram, self.apploader_bootstrap_surface)?;
        let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
        let ipl_apploader_handoff_state = load_report.ipl_apploader_handoff_state().ok_or_else(|| {
            DolrusError::new(
                "gamecube machine requires an IPL apploader handoff state in the load report before IPL boot can begin the apploader entry handoff",
            )
        })?;
        self.main_ram.write_bytes(
            ipl_apploader_handoff_state
                .boot_header_block()
                .main_ram_address(),
            ipl_apploader_handoff_state.boot_header_block().bytes(),
        )?;
        self.main_ram.write_bytes(
            ipl_apploader_handoff_state.bi2_block().main_ram_address(),
            ipl_apploader_handoff_state.bi2_block().bytes(),
        )?;
        for low_memory_word in ipl_apploader_handoff_state.low_memory_words().iter().copied() {
            self.main_ram
                .write_u32(low_memory_word.main_ram_address(), low_memory_word.word_value())?;
        }
        self.main_ram
            .write_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.bytes())?;
        self.apploader_entry_function_table = None;
        self.expected_stack_pointer_register_value = ipl_apploader_handoff_state.stack_pointer_register_value();
        self.expected_small_data_area2_base_register_value = ipl_apploader_handoff_state.small_data_area2_base_register_value();
        self.expected_small_data_area_base_register_value = ipl_apploader_handoff_state.small_data_area_base_register_value();
        self.retained_ipl_apploader_handoff_state = Some(ipl_apploader_handoff_state.clone());
        self.gekko_boot_state.begin_apploader_entry_from_ipl_handoff(
            self.apploader_bootstrap_surface,
            ipl_apploader_handoff_state,
            apploader_bootstrap_image.entry_point_address(),
        );

        Ok(())
    }

    #[cfg(test)]
    pub(crate) const fn apploader_bootstrap_surface(&self) -> GameCubeMachineApploaderBootstrapSurface {
        self.apploader_bootstrap_surface
    }
}

fn seed_apploader_bootstrap_surface(
    main_ram: &mut GameCubeMainRam,
    apploader_bootstrap_surface: GameCubeMachineApploaderBootstrapSurface,
) -> Result<(), DolrusError> {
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
        GAMECUBE_MACHINE_APPLOADER_REPORT_STUB_BLR_INSTRUCTION,
    )?;

    Ok(())
}
