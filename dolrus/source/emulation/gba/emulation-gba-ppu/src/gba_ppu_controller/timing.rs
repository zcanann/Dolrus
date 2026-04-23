use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{GBA_IO_REGISTER_DISPSTAT_OFFSET, GbaAffineBackgroundId, GbaIoRegisterBank};

use super::{GBA_PPU_TOTAL_SCANLINE_COUNT, GBA_PPU_VISIBLE_SCANLINE_COUNT, GbaPpuController, background_supports_affine_scanline_state};
use crate::{GbaPpuDisplayStatus, GbaPpuStepOutcome};

impl GbaPpuController {
    pub const fn cycles_until_next_phase_edge(&self) -> u32 {
        self.remaining_phase_cycle_count
    }

    pub fn advance_cycles_without_phase_edge(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<(), DolrusError> {
        if elapsed_cycles > self.remaining_phase_cycle_count {
            return Err(DolrusError::new(format!(
                "GBA PPU eventless stepping cannot advance {elapsed_cycles} cycles when the next phase edge is only {} cycles away",
                self.remaining_phase_cycle_count
            )));
        }

        self.remaining_phase_cycle_count -= elapsed_cycles;
        Ok(())
    }

    pub fn read_display_status(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuDisplayStatus, DolrusError> {
        let raw_display_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET))?;
        Ok(GbaPpuDisplayStatus::new(raw_display_status))
    }

    pub fn step(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        mut elapsed_cycles: u32,
    ) -> Result<GbaPpuStepOutcome, DolrusError> {
        let mut step_outcome = GbaPpuStepOutcome::default();

        while elapsed_cycles != 0 {
            let consumed_cycle_count = elapsed_cycles.min(self.remaining_phase_cycle_count);
            self.remaining_phase_cycle_count -= consumed_cycle_count;
            elapsed_cycles -= consumed_cycle_count;

            if self.remaining_phase_cycle_count != 0 {
                continue;
            }

            match self.phase {
                super::GbaPpuHorizontalPhase::HBlank => self.enter_hdraw(register_bank, &mut step_outcome)?,
                super::GbaPpuHorizontalPhase::HDraw => self.enter_hblank(register_bank, &mut step_outcome)?,
            }

            self.phase = self.phase.next();
            self.remaining_phase_cycle_count = self.phase.cycle_count();
        }

        Ok(step_outcome)
    }

    pub fn service_due_phase_edge(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<GbaPpuStepOutcome, DolrusError> {
        if self.remaining_phase_cycle_count != 0 {
            return Err(DolrusError::new(format!(
                "GBA PPU cannot service an immediate phase edge while {} cycles remain in the current phase",
                self.remaining_phase_cycle_count
            )));
        }

        let mut step_outcome = GbaPpuStepOutcome::default();
        match self.phase {
            super::GbaPpuHorizontalPhase::HBlank => self.enter_hdraw(register_bank, &mut step_outcome)?,
            super::GbaPpuHorizontalPhase::HDraw => self.enter_hblank(register_bank, &mut step_outcome)?,
        }

        self.phase = self.phase.next();
        self.remaining_phase_cycle_count = self.phase.cycle_count();
        Ok(step_outcome)
    }

    pub fn write_display_status(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        display_status_value: u16,
    ) -> Result<GbaPpuDisplayStatus, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), display_status_value)?;

        let written_display_status = self.read_display_status(register_bank)?;
        let display_status = self.apply_current_vcounter_match(register_bank, written_display_status);
        if display_status.vcounter_irq_enabled() && !written_display_status.vcounter_matched() && display_status.vcounter_matched() {
            request_interrupt(register_bank, GbaInterruptKind::VCounter);
        }

        register_bank.set_display_status_value(display_status.raw_value());
        Ok(display_status)
    }

    fn apply_current_vcounter_match(
        &self,
        register_bank: &GbaIoRegisterBank,
        display_status: GbaPpuDisplayStatus,
    ) -> GbaPpuDisplayStatus {
        display_status.with_vcounter_matched(register_bank.vertical_count() == display_status.vcount_setting())
    }

    fn enter_hblank(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        step_outcome: &mut GbaPpuStepOutcome,
    ) -> Result<(), DolrusError> {
        let display_status = self.read_display_status(register_bank)?.with_in_hblank(true);
        register_bank.set_display_status_value(display_status.raw_value());
        step_outcome.record_hblank_start();

        if register_bank.vertical_count() < GBA_PPU_VISIBLE_SCANLINE_COUNT && display_status.hblank_irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::HBlank);
        }

        Ok(())
    }

    fn enter_hdraw(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        step_outcome: &mut GbaPpuStepOutcome,
    ) -> Result<(), DolrusError> {
        let previous_vertical_count = register_bank.vertical_count();
        let next_vertical_count = (previous_vertical_count + 1) % GBA_PPU_TOTAL_SCANLINE_COUNT;
        register_bank.set_vertical_count_value(next_vertical_count);
        self.advance_affine_background_state_for_next_scanline(register_bank, previous_vertical_count, next_vertical_count);

        let mut display_status = self.read_display_status(register_bank)?.with_in_hblank(false);
        let vcounter_previously_matched = display_status.vcounter_matched();
        display_status = self.apply_current_vcounter_match(register_bank, display_status);

        if display_status.vcounter_matched() && !vcounter_previously_matched {
            step_outcome.record_vcounter_match();
            if display_status.vcounter_irq_enabled() {
                request_interrupt(register_bank, GbaInterruptKind::VCounter);
            }
        }

        if next_vertical_count == GBA_PPU_VISIBLE_SCANLINE_COUNT {
            display_status = display_status.with_in_vblank(true);
            step_outcome.record_vblank_entry();
            if display_status.vblank_irq_enabled() {
                request_interrupt(register_bank, GbaInterruptKind::VBlank);
            }
        } else if next_vertical_count == GBA_PPU_TOTAL_SCANLINE_COUNT - 1 {
            display_status = display_status.with_in_vblank(false);
            step_outcome.record_vblank_exit();
        } else if next_vertical_count == 0 {
            step_outcome.record_frame_start();
        }

        register_bank.set_display_status_value(display_status.raw_value());
        Ok(())
    }

    fn advance_affine_background_state_for_next_scanline(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        previous_vertical_count: u16,
        next_vertical_count: u16,
    ) {
        if next_vertical_count == 0 {
            self.reload_affine_background_state(register_bank, GbaAffineBackgroundId::Background2);
            self.reload_affine_background_state(register_bank, GbaAffineBackgroundId::Background3);
            return;
        }

        if previous_vertical_count >= GBA_PPU_VISIBLE_SCANLINE_COUNT {
            return;
        }

        let display_control = register_bank.display_control_register();
        if display_control.background_2_enabled() && background_supports_affine_scanline_state(display_control, GbaAffineBackgroundId::Background2) {
            self.affine_background_2_state
                .advance_to_next_scanline(register_bank, GbaAffineBackgroundId::Background2);
        }
        if display_control.background_3_enabled() && background_supports_affine_scanline_state(display_control, GbaAffineBackgroundId::Background3) {
            self.affine_background_3_state
                .advance_to_next_scanline(register_bank, GbaAffineBackgroundId::Background3);
        }
    }
}
