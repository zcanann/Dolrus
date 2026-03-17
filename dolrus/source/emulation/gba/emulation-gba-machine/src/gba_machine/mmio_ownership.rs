use emulation_gba_dma::GbaDmaChannelId;
use emulation_gba_io::{
    GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
    GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_FIFO_A_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_HI_OFFSET,
    GBA_IO_REGISTER_FIFO_B_LO_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_MOSAIC_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET,
    GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
    GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET, GBA_IO_REGISTER_TM1CNT_LO_OFFSET,
    GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM2CNT_LO_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_TM3CNT_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET,
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaBackgroundId, GbaWindowId,
};

use super::mmio_addressing::GBA_IO_START_ADDRESS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineOwnedMmioHalfwordKind {
    Audio,
    Dma,
    Input,
    Ppu,
    Serial,
    Timer,
}

pub(super) fn machine_owned_mmio_halfword_kind(address: u32) -> Option<GbaMachineOwnedMmioHalfwordKind> {
    let register_offset = address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;

    machine_owned_mmio_halfword_kind_for_register_offset(register_offset)
}

pub(super) fn machine_owned_mmio_halfword_kind_for_register_offset(register_offset: u16) -> Option<GbaMachineOwnedMmioHalfwordKind> {
    if is_audio_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Audio)
    } else if is_dma_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Dma)
    } else if is_input_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Input)
    } else if is_ppu_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
    } else if is_serial_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Serial)
    } else if is_timer_mmio_register_offset(register_offset) {
        Some(GbaMachineOwnedMmioHalfwordKind::Timer)
    } else {
        None
    }
}

pub(super) fn audio_mmio_word_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_A_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_B_LO_OFFSET
    )
}

pub(super) fn dma_channel_id_for_register_offset(register_offset: u16) -> Option<GbaDmaChannelId> {
    GbaDmaChannelId::ALL.iter().copied().find(|channel_id| {
        let (source_lower_register_offset, source_upper_register_offset) = channel_id.source_register_offsets();
        let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();

        matches!(
            register_offset,
            offset
                if offset == source_lower_register_offset
                    || offset == source_upper_register_offset
                    || offset == destination_lower_register_offset
                    || offset == destination_upper_register_offset
                    || offset == channel_id.transfer_unit_count_register_offset()
                    || offset == channel_id.control_register_offset()
        )
    })
}

fn is_dma_mmio_register_offset(register_offset: u16) -> bool {
    dma_channel_id_for_register_offset(register_offset).is_some()
}

fn is_audio_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET
            | GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUND1CNT_X_OFFSET
            | GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET
            | GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET
            | GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUND3CNT_X_OFFSET
            | GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET
            | GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET
            | GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUNDCNT_X_OFFSET
            | GBA_IO_REGISTER_SOUNDBIAS_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET
            | GBA_IO_REGISTER_FIFO_A_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_A_HI_OFFSET
            | GBA_IO_REGISTER_FIFO_B_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_B_HI_OFFSET
    )
}

fn is_input_mmio_register_offset(register_offset: u16) -> bool {
    register_offset == GBA_IO_REGISTER_KEYCNT_OFFSET
}

fn is_ppu_mmio_register_offset(register_offset: u16) -> bool {
    matches!(register_offset, GBA_IO_REGISTER_DISPCNT_OFFSET | GBA_IO_REGISTER_DISPSTAT_OFFSET)
        || GbaBackgroundId::from_control_register_offset(register_offset).is_some()
        || GbaBackgroundId::from_offset_register_offset(register_offset).is_some()
        || GbaAffineBackgroundId::from_parameter_register_offset(register_offset).is_some()
        || GbaAffineBackgroundId::from_reference_register_offset(register_offset).is_some()
        || GbaWindowId::from_bounds_register_offset(register_offset).is_some()
        || matches!(
            register_offset,
            GBA_IO_REGISTER_WININ_OFFSET
                | GBA_IO_REGISTER_WINOUT_OFFSET
                | GBA_IO_REGISTER_MOSAIC_OFFSET
                | GBA_IO_REGISTER_BLDCNT_OFFSET
                | GBA_IO_REGISTER_BLDALPHA_OFFSET
                | GBA_IO_REGISTER_BLDY_OFFSET
        )
}

fn is_serial_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_RCNT_OFFSET
            | GBA_IO_REGISTER_SIOCNT_OFFSET
            | GBA_IO_REGISTER_SIODATA8_OFFSET
            | GBA_IO_REGISTER_SIODATA32_LO_OFFSET
            | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
            | GBA_IO_REGISTER_JOYCNT_OFFSET
            | GBA_IO_REGISTER_JOYSTAT_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET
    )
}

fn is_timer_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_TM0CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM0CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM1CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM1CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM2CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM2CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM3CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM3CNT_HI_OFFSET
    )
}

#[cfg(test)]
mod tests {
    use emulation_gba_io::{
        GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG3CNT_OFFSET,
        GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
        GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET,
        GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
        GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET,
        GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET,
    };

    use super::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind_for_register_offset};

    #[test]
    fn classifies_machine_owned_mmio_offsets_by_controller() {
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_FIFO_A_LO_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Audio)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Dma)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_KEYCNT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Input)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_JOYCNT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Serial)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_TM0CNT_HI_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Timer)
        );
    }

    #[test]
    fn recognizes_all_ppu_owned_display_register_offsets() {
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_DISPCNT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_DISPSTAT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG0CNT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG3CNT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG0HOFS_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG3VOFS_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG2PB_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BG3X_HI_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_WIN1H_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_WINOUT_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
        assert_eq!(
            machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_BLDALPHA_OFFSET),
            Some(GbaMachineOwnedMmioHalfwordKind::Ppu)
        );
    }

    #[test]
    fn leaves_detached_or_read_only_io_offsets_unowned() {
        assert_eq!(machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_KEYINPUT_OFFSET), None);
        assert_eq!(machine_owned_mmio_halfword_kind_for_register_offset(GBA_IO_REGISTER_WAITCNT_OFFSET), None);
    }
}
