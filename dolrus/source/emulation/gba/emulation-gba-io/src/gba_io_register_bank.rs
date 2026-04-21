use crate::gba_io_register_bank_write_rules::{
    GBA_IO_DISPSTAT_MASK, GBA_IO_INTERRUPT_MASK, GBA_IO_KEYINPUT_MASK, GBA_IO_POSTFLG_MASK, GBA_IO_RCNT_MASK, GBA_IO_SERIAL_CONTROL_MASK, GBA_IO_VCOUNT_MASK,
};
use crate::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET,
    GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GBA_IO_REGISTER_WINDOW_BYTE_COUNT,
};
use crate::{
    GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint, GbaBackgroundControl, GbaBackgroundId, GbaBackgroundOffset,
    GbaBackgroundOffsetAxis, GbaBlendAlphaCoefficients, GbaBlendControl, GbaBrightnessCoefficient, GbaDisplayControl, GbaMosaicControl, GbaWaitstateControl,
    GbaWindowAxis, GbaWindowBounds, GbaWindowControl, GbaWindowControlRegion, GbaWindowId,
};

const GBA_IO_SKIP_BIOS_VCOUNT_VALUE: u16 = 0x007E;
const GBA_IO_SOUNDCNT_X_MASTER_ENABLE_LOW_BYTE_MASK: u8 = 0x80;
const GBA_IO_SOUNDCNT_X_STATUS_MASK: u8 = 0x0F;
const GBA_IO_DEFAULT_EWRAM_HALFWORD_WAITSTATE_CYCLES: u8 = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaIoRegisterBank {
    pub(crate) bytes: [u8; GBA_IO_REGISTER_WINDOW_BYTE_COUNT],
    ewram_halfword_waitstate_cycles: u8,
    interrupt_control_state_generation: u32,
    waitstate_timing_generation: u32,
    waitstate_control_register: GbaWaitstateControl,
}

impl Default for GbaIoRegisterBank {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaIoRegisterBank {
    pub fn new() -> Self {
        let mut register_bank = Self {
            bytes: [0; GBA_IO_REGISTER_WINDOW_BYTE_COUNT],
            ewram_halfword_waitstate_cycles: GBA_IO_DEFAULT_EWRAM_HALFWORD_WAITSTATE_CYCLES,
            interrupt_control_state_generation: 0,
            waitstate_timing_generation: 0,
            waitstate_control_register: GbaWaitstateControl::new(0),
        };

        register_bank.reset_to_power_on_defaults();
        register_bank
    }

    pub fn background_control_register(
        &self,
        background_id: GbaBackgroundId,
    ) -> GbaBackgroundControl {
        GbaBackgroundControl::new(self.read_halfword_unchecked(background_id.control_register_offset()))
    }

    pub fn background_offset_register(
        &self,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
    ) -> GbaBackgroundOffset {
        GbaBackgroundOffset::new(self.read_halfword_unchecked(background_id.offset_register_offset(axis)))
    }

    pub fn affine_background_parameter_register(
        &self,
        background_id: GbaAffineBackgroundId,
        component: GbaAffineBackgroundParameterComponent,
    ) -> GbaAffineBackgroundParameter {
        GbaAffineBackgroundParameter::new(self.read_halfword_unchecked(background_id.parameter_register_offset(component)))
    }

    pub fn affine_background_reference_register(
        &self,
        background_id: GbaAffineBackgroundId,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> GbaAffineBackgroundReferencePoint {
        let lower_halfword = self.read_halfword_unchecked(background_id.reference_register_offset(axis, GbaAffineBackgroundReferenceHalfword::Low));
        let upper_halfword = self.read_halfword_unchecked(background_id.reference_register_offset(axis, GbaAffineBackgroundReferenceHalfword::High));

        GbaAffineBackgroundReferencePoint::new(u32::from(lower_halfword) | (u32::from(upper_halfword) << 16))
    }

    pub fn display_control_register(&self) -> GbaDisplayControl {
        GbaDisplayControl::new(self.read_halfword_unchecked(GBA_IO_REGISTER_DISPCNT_OFFSET))
    }

    pub fn window_bounds_register(
        &self,
        window_id: GbaWindowId,
        axis: GbaWindowAxis,
    ) -> GbaWindowBounds {
        GbaWindowBounds::new(self.read_halfword_unchecked(window_id.bounds_register_offset(axis)))
    }

    pub fn window_control_register(
        &self,
        region: GbaWindowControlRegion,
    ) -> GbaWindowControl {
        let raw_register_value = self.read_halfword_unchecked(region.register_offset());
        GbaWindowControl::new((raw_register_value >> region.bit_shift()) as u8)
    }

    pub fn mosaic_control_register(&self) -> GbaMosaicControl {
        GbaMosaicControl::new(self.read_halfword_unchecked(crate::GBA_IO_REGISTER_MOSAIC_OFFSET))
    }

    pub fn blend_control_register(&self) -> GbaBlendControl {
        GbaBlendControl::new(self.read_halfword_unchecked(crate::GBA_IO_REGISTER_BLDCNT_OFFSET))
    }

    pub fn blend_alpha_coefficients_register(&self) -> GbaBlendAlphaCoefficients {
        GbaBlendAlphaCoefficients::new(self.read_halfword_unchecked(crate::GBA_IO_REGISTER_BLDALPHA_OFFSET))
    }

    pub fn brightness_coefficient_register(&self) -> GbaBrightnessCoefficient {
        GbaBrightnessCoefficient::new(self.read_halfword_unchecked(crate::GBA_IO_REGISTER_BLDY_OFFSET))
    }

    pub fn display_status(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_DISPSTAT_OFFSET)
    }

    pub fn interrupt_enable(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IE_OFFSET)
    }

    pub fn interrupt_request(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IF_OFFSET)
    }

    pub fn interrupt_control_state_generation(&self) -> u32 {
        self.interrupt_control_state_generation
    }

    pub fn key_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_KEYCNT_OFFSET)
    }

    pub fn key_input(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_KEYINPUT_OFFSET)
    }

    pub fn mode_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_RCNT_OFFSET)
    }

    pub fn master_interrupt_enable(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IME_OFFSET)
    }

    pub fn post_boot_flag(&self) -> u8 {
        self.read_byte_unchecked(GBA_IO_REGISTER_POSTFLG_OFFSET)
    }

    pub fn request_interrupts(
        &mut self,
        interrupt_mask: u16,
    ) {
        let requested_interrupts = self.interrupt_request() | (interrupt_mask & GBA_IO_INTERRUPT_MASK);
        self.write_halfword_unchecked(GBA_IO_REGISTER_IF_OFFSET, requested_interrupts);
    }

    pub fn serial_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_SIOCNT_OFFSET)
    }

    pub fn sound_enable_status_mask(&self) -> u8 {
        self.read_byte_unchecked(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET) & GBA_IO_SOUNDCNT_X_STATUS_MASK
    }

    pub fn set_sound_enable_status_mask(
        &mut self,
        status_mask: u8,
    ) {
        let preserved_master_enable = self.read_byte_unchecked(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET) & GBA_IO_SOUNDCNT_X_MASTER_ENABLE_LOW_BYTE_MASK;
        self.write_byte_unchecked(
            GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
            preserved_master_enable | (status_mask & GBA_IO_SOUNDCNT_X_STATUS_MASK),
        );
    }

    pub fn mark_skipped_bios_boot(&mut self) {
        self.set_vertical_count_value(GBA_IO_SKIP_BIOS_VCOUNT_VALUE);
        self.write_byte_unchecked(GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_POSTFLG_MASK);
    }

    pub fn set_key_input_register_value(
        &mut self,
        key_input_register_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_KEYINPUT_OFFSET, key_input_register_value & GBA_IO_KEYINPUT_MASK);
    }

    pub fn set_display_status_value(
        &mut self,
        display_status_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_DISPSTAT_OFFSET, display_status_value & GBA_IO_DISPSTAT_MASK);
    }

    pub fn set_mode_control_register_value(
        &mut self,
        mode_control_register_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_RCNT_OFFSET, mode_control_register_value & GBA_IO_RCNT_MASK);
    }

    pub fn set_serial_control_register_value(
        &mut self,
        serial_control_register_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_SIOCNT_OFFSET, serial_control_register_value & GBA_IO_SERIAL_CONTROL_MASK);
    }

    pub fn set_vertical_count_value(
        &mut self,
        vertical_count_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_VCOUNT_OFFSET, vertical_count_value & GBA_IO_VCOUNT_MASK);
    }

    pub fn vertical_count(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_VCOUNT_OFFSET)
    }

    pub fn waitstate_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_WAITCNT_OFFSET)
    }

    pub fn waitstate_control_register(&self) -> GbaWaitstateControl {
        self.waitstate_control_register
    }

    pub fn waitstate_timing_generation(&self) -> u32 {
        self.waitstate_timing_generation
    }

    pub fn ewram_halfword_waitstate_cycles(&self) -> u8 {
        self.ewram_halfword_waitstate_cycles
    }

    pub fn ewram_word_waitstate_cycles(&self) -> u8 {
        self.ewram_halfword_waitstate_cycles
            .saturating_mul(2)
            .saturating_add(1)
    }

    pub(crate) fn update_ewram_waitstate_cycles_from_internal_exwait_high_byte(
        &mut self,
        internal_exwait_high_byte: u8,
    ) {
        if let Some(waitstate_cycles) = ewram_waitstate_halfword_cycles_from_internal_high_byte(internal_exwait_high_byte) {
            if self.ewram_halfword_waitstate_cycles != waitstate_cycles {
                self.ewram_halfword_waitstate_cycles = waitstate_cycles;
                self.mark_waitstate_timing_state_changed();
            }
        }
    }

    pub(crate) fn mark_interrupt_control_state_changed(&mut self) {
        self.interrupt_control_state_generation = self.interrupt_control_state_generation.wrapping_add(1);
    }

    pub(crate) fn reset_interrupt_control_state_generation(&mut self) {
        self.interrupt_control_state_generation = 0;
    }

    pub(crate) fn mark_waitstate_timing_state_changed(&mut self) {
        self.waitstate_timing_generation = self.waitstate_timing_generation.wrapping_add(1);
    }

    pub(crate) fn reset_waitstate_timing_generation(&mut self) {
        self.waitstate_timing_generation = 0;
    }

    pub(crate) fn refresh_waitstate_control_register(&mut self) {
        let refreshed_waitstate_control = GbaWaitstateControl::new(self.read_halfword_unchecked(GBA_IO_REGISTER_WAITCNT_OFFSET));
        if self.waitstate_control_register != refreshed_waitstate_control {
            self.waitstate_control_register = refreshed_waitstate_control;
            self.mark_waitstate_timing_state_changed();
        }
    }
}

const fn ewram_waitstate_halfword_cycles_from_internal_high_byte(internal_exwait_high_byte: u8) -> Option<u8> {
    let waitstate_cycles = 15u8.saturating_sub(internal_exwait_high_byte & 0x0F);
    if waitstate_cycles == 0 { None } else { Some(waitstate_cycles) }
}
