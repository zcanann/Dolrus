use common_errors::DolrusError;

use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramLoadStep {
    console_index: usize,
    session_step_index: usize,
    load_request: HeadlessOwnedGbaProgramLoadRequest,
}

impl HeadlessGbaLinkedSessionProgramLoadStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        load_request: HeadlessOwnedGbaProgramLoadRequest,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            load_request,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn load_request(&self) -> &HeadlessOwnedGbaProgramLoadRequest {
        &self.load_request
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep {
    console_index: usize,
    session_step_index: usize,
    cartridge_save_bytes: Option<Vec<u8>>,
    queued_e_reader_scan_card_bytes: Vec<Vec<u8>>,
    light_sensor_luminance_level: Option<u8>,
    gyro_sensor_sample: Option<u16>,
    tilt_sensor_sample_levels: Option<(u16, u16)>,
    e_reader_scan_enabled: Option<bool>,
    e_reader_scan_height: Option<u16>,
    advance_e_reader_scanline: bool,
    reset_e_reader: bool,
}

impl HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
        cartridge_save_bytes: Option<Vec<u8>>,
        queued_e_reader_scan_card_bytes: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
            cartridge_save_bytes,
            queued_e_reader_scan_card_bytes,
            light_sensor_luminance_level: None,
            gyro_sensor_sample: None,
            tilt_sensor_sample_levels: None,
            e_reader_scan_enabled: None,
            e_reader_scan_height: None,
            advance_e_reader_scanline: false,
            reset_e_reader: false,
        }
    }

    pub fn with_light_sensor_luminance_level(
        mut self,
        light_sensor_luminance_level: u8,
    ) -> Self {
        self.light_sensor_luminance_level = Some(light_sensor_luminance_level);
        self
    }

    pub fn with_gyro_sensor_sample(
        mut self,
        gyro_sensor_sample: u16,
    ) -> Self {
        self.gyro_sensor_sample = Some(gyro_sensor_sample);
        self
    }

    pub fn with_tilt_sensor_sample_levels(
        mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Self {
        self.tilt_sensor_sample_levels = Some((x_sample, y_sample));
        self
    }

    pub fn with_e_reader_scan_enabled(
        mut self,
        scan_enabled: bool,
    ) -> Self {
        self.e_reader_scan_enabled = Some(scan_enabled);
        self
    }

    pub fn with_e_reader_scan_height(
        mut self,
        scan_height: u16,
    ) -> Self {
        self.e_reader_scan_height = Some(scan_height);
        self
    }

    pub fn with_e_reader_scanline_advance(mut self) -> Self {
        self.advance_e_reader_scanline = true;
        self
    }

    pub fn with_e_reader_reset(mut self) -> Self {
        self.reset_e_reader = true;
        self
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub fn cartridge_save_bytes(&self) -> Option<&[u8]> {
        self.cartridge_save_bytes.as_deref()
    }

    pub fn queued_e_reader_scan_card_bytes(&self) -> &[Vec<u8>] {
        &self.queued_e_reader_scan_card_bytes
    }

    pub fn has_cartridge_media_updates(&self) -> bool {
        self.cartridge_save_bytes.is_some() || !self.queued_e_reader_scan_card_bytes.is_empty()
    }

    pub const fn light_sensor_luminance_level(&self) -> Option<u8> {
        self.light_sensor_luminance_level
    }

    pub const fn gyro_sensor_sample(&self) -> Option<u16> {
        self.gyro_sensor_sample
    }

    pub const fn tilt_sensor_sample_levels(&self) -> Option<(u16, u16)> {
        self.tilt_sensor_sample_levels
    }

    pub const fn e_reader_scan_enabled(&self) -> Option<bool> {
        self.e_reader_scan_enabled
    }

    pub const fn e_reader_scan_height(&self) -> Option<u16> {
        self.e_reader_scan_height
    }

    pub const fn advances_e_reader_scanline(&self) -> bool {
        self.advance_e_reader_scanline
    }

    pub const fn resets_e_reader(&self) -> bool {
        self.reset_e_reader
    }

    pub const fn has_cartridge_hardware_updates(&self) -> bool {
        self.light_sensor_luminance_level.is_some()
            || self.gyro_sensor_sample.is_some()
            || self.tilt_sensor_sample_levels.is_some()
            || self.e_reader_scan_enabled.is_some()
            || self.e_reader_scan_height.is_some()
            || self.advance_e_reader_scanline
            || self.reset_e_reader
    }

    pub const fn targets_e_reader_hardware(&self) -> bool {
        self.e_reader_scan_enabled.is_some() || self.e_reader_scan_height.is_some() || self.advance_e_reader_scanline || self.reset_e_reader
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramClearStep {
    console_index: usize,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionProgramClearStep {
    pub const fn new(
        console_index: usize,
        session_step_index: usize,
    ) -> Self {
        Self {
            console_index,
            session_step_index,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionProgramUpdateStep {
    Load(HeadlessGbaLinkedSessionProgramLoadStep),
    UpdateCartridgeState(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep),
    Clear(HeadlessGbaLinkedSessionProgramClearStep),
}

impl From<HeadlessGbaLinkedSessionProgramLoadStep> for HeadlessGbaLinkedSessionProgramUpdateStep {
    fn from(program_load_step: HeadlessGbaLinkedSessionProgramLoadStep) -> Self {
        Self::Load(program_load_step)
    }
}

impl From<HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep> for HeadlessGbaLinkedSessionProgramUpdateStep {
    fn from(program_update_cartridge_state_step: HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep) -> Self {
        Self::UpdateCartridgeState(program_update_cartridge_state_step)
    }
}

impl From<HeadlessGbaLinkedSessionProgramClearStep> for HeadlessGbaLinkedSessionProgramUpdateStep {
    fn from(program_clear_step: HeadlessGbaLinkedSessionProgramClearStep) -> Self {
        Self::Clear(program_clear_step)
    }
}

impl HeadlessGbaLinkedSessionProgramUpdateStep {
    pub const fn console_index(&self) -> usize {
        match self {
            Self::Load(program_load_step) => program_load_step.console_index(),
            Self::UpdateCartridgeState(program_update_cartridge_state_step) => program_update_cartridge_state_step.console_index(),
            Self::Clear(program_clear_step) => program_clear_step.console_index(),
        }
    }

    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::Load(program_load_step) => program_load_step.session_step_index(),
            Self::UpdateCartridgeState(program_update_cartridge_state_step) => program_update_cartridge_state_step.session_step_index(),
            Self::Clear(program_clear_step) => program_clear_step.session_step_index(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionProgramUpdateScript {
    program_update_steps: Vec<HeadlessGbaLinkedSessionProgramUpdateStep>,
}

impl HeadlessGbaLinkedSessionProgramUpdateScript {
    pub fn with_program_update_step(
        mut self,
        program_update_step: HeadlessGbaLinkedSessionProgramUpdateStep,
    ) -> Result<Self, DolrusError> {
        if self
            .program_update_steps
            .iter()
            .any(|existing_program_update_step| {
                existing_program_update_step.console_index() == program_update_step.console_index()
                    && existing_program_update_step.session_step_index() == program_update_step.session_step_index()
            })
        {
            return Err(DolrusError::new(format!(
                "app-headless already has a program update for GBA console {} at session step {}",
                program_update_step.console_index(),
                program_update_step.session_step_index()
            )));
        }

        self.program_update_steps.push(program_update_step);
        self.program_update_steps
            .sort_by_key(|program_update_step| (program_update_step.session_step_index(), program_update_step.console_index()));

        Ok(self)
    }

    pub fn has_program_update_steps(&self) -> bool {
        !self.program_update_steps.is_empty()
    }

    pub fn highest_configured_console_index(&self) -> Option<usize> {
        self.program_update_steps
            .iter()
            .map(HeadlessGbaLinkedSessionProgramUpdateStep::console_index)
            .max()
    }

    pub fn program_update_steps(&self) -> &[HeadlessGbaLinkedSessionProgramUpdateStep] {
        &self.program_update_steps
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HeadlessGbaLinkedSessionProgramClearStep, HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
        HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;

    #[test]
    fn with_program_update_step_orders_updates_by_session_step_then_console() {
        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
            .with_program_update_step(program_load_step(1, 2))
            .unwrap()
            .with_program_update_step(program_clear_step(0, 1))
            .unwrap()
            .with_program_update_step(program_load_step(0, 2))
            .unwrap();

        assert_eq!(
            program_update_script.program_update_steps(),
            &[
                program_clear_step(0, 1),
                program_load_step(0, 2),
                program_load_step(1, 2)
            ]
        );
        assert_eq!(program_update_script.highest_configured_console_index(), Some(1));
    }

    #[test]
    fn with_program_update_step_rejects_duplicate_console_and_step_pairs() {
        let error = HeadlessGbaLinkedSessionProgramUpdateScript::default()
            .with_program_update_step(program_load_step(0, 1))
            .unwrap()
            .with_program_update_step(program_clear_step(0, 1))
            .unwrap_err();

        assert_eq!(error.message(), "app-headless already has a program update for GBA console 0 at session step 1");
    }

    fn program_load_step(
        console_index: usize,
        session_step_index: usize,
    ) -> HeadlessGbaLinkedSessionProgramUpdateStep {
        HeadlessGbaLinkedSessionProgramLoadStep::new(
            console_index,
            session_step_index,
            HeadlessOwnedGbaProgramLoadRequest::from_multiboot_ewram_payload_bytes(vec![0x01, 0x02, 0x03, 0x04]),
        )
        .into()
    }

    fn program_clear_step(
        console_index: usize,
        session_step_index: usize,
    ) -> HeadlessGbaLinkedSessionProgramUpdateStep {
        HeadlessGbaLinkedSessionProgramClearStep::new(console_index, session_step_index).into()
    }

    fn program_queue_step(
        console_index: usize,
        session_step_index: usize,
    ) -> HeadlessGbaLinkedSessionProgramUpdateStep {
        HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(console_index, session_step_index, None, vec![vec![0x12, 0x34]]).into()
    }

    #[test]
    fn with_program_update_step_accepts_existing_cartridge_state_update_steps() {
        let program_update_script = HeadlessGbaLinkedSessionProgramUpdateScript::default()
            .with_program_update_step(program_queue_step(0, 1))
            .unwrap();

        assert_eq!(program_update_script.program_update_steps(), &[program_queue_step(0, 1)]);
    }

    #[test]
    fn cartridge_state_update_steps_can_carry_sensor_and_e_reader_mutations() {
        let program_update_step = HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 1, None, Vec::new())
            .with_light_sensor_luminance_level(3)
            .with_gyro_sensor_sample(0x0ABC)
            .with_tilt_sensor_sample_levels(0x0345, 0x0678)
            .with_e_reader_scan_enabled(true)
            .with_e_reader_scan_height(14)
            .with_e_reader_scanline_advance()
            .with_e_reader_reset();

        assert_eq!(program_update_step.light_sensor_luminance_level(), Some(3));
        assert_eq!(program_update_step.gyro_sensor_sample(), Some(0x0ABC));
        assert_eq!(program_update_step.tilt_sensor_sample_levels(), Some((0x0345, 0x0678)));
        assert_eq!(program_update_step.e_reader_scan_enabled(), Some(true));
        assert_eq!(program_update_step.e_reader_scan_height(), Some(14));
        assert!(program_update_step.advances_e_reader_scanline());
        assert!(program_update_step.resets_e_reader());
        assert!(!program_update_step.has_cartridge_media_updates());
        assert!(program_update_step.has_cartridge_hardware_updates());
        assert!(program_update_step.targets_e_reader_hardware());
    }

    #[test]
    fn cartridge_state_update_steps_report_media_updates_when_save_or_scan_cards_change() {
        let save_update_step = HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 1, Some(vec![0xAA]), Vec::new());
        let scan_card_update_step = HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 1, None, vec![vec![0x12, 0x34]]);

        assert!(save_update_step.has_cartridge_media_updates());
        assert!(!save_update_step.targets_e_reader_hardware());
        assert!(scan_card_update_step.has_cartridge_media_updates());
    }
}
