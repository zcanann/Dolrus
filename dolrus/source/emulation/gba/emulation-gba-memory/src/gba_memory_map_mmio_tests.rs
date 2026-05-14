use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, GBA_IO_REGISTER_DMA3DAD_LO_OFFSET,
    GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};

use crate::{GbaMemoryMap, GbaMemoryMapDirectSafeLoadSurface};

#[test]
fn routes_the_mmio_window_through_the_gba_io_register_bank() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0080
    );

    memory_map
        .store(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword, 0xFFFF)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x3FFF
    );
}

#[test]
fn routes_hidden_mmio_addresses_through_the_gba_io_register_bank_without_bus_failures() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0410, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );

    memory_map
        .store(0x0400_0410, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0410, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
}

#[test]
fn ignores_cpu_writes_beyond_the_addressable_mmio_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0401_0000, Arm7tdmiMemoryAccessWidth::Byte, 0x12)
        .unwrap();
    memory_map
        .store(0x0401_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x3456)
        .unwrap();
    memory_map
        .store(0x0401_0000, Arm7tdmiMemoryAccessWidth::Word, 0x789A_BCDE)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0080
    );
}

#[test]
fn returns_zero_for_cpu_reads_beyond_the_addressable_mmio_window() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(
        memory_map
            .load(0x0401_0000, Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0x00
    );
    assert_eq!(
        memory_map
            .load(0x0401_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(
        memory_map
            .load(0x0401_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
}

#[test]
fn routes_hidden_exwaitcnt_halfword_stores_through_the_io_register_bank() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0400_0802, Arm7tdmiMemoryAccessWidth::Halfword, 0x0C00)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0802, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0C00
    );
    memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
            assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
            Ok(())
        })
        .unwrap();
}

#[test]
fn routes_hidden_exwaitcnt_word_stores_as_two_halfword_io_writes() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(0x0400_0800, Arm7tdmiMemoryAccessWidth::Word, 0x0C00_ABCD)
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0800, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0C00_0020
    );
    memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.ewram_halfword_waitstate_cycles(), 3);
            assert_eq!(register_bank.ewram_word_waitstate_cycles(), 7);
            Ok(())
        })
        .unwrap();
}

#[test]
fn preserves_read_only_mmio_registers_when_accessed_through_the_memory_map() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map
        .store(
            0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET),
            Arm7tdmiMemoryAccessWidth::Halfword,
            0x0000,
        )
        .unwrap();

    assert_eq!(
        memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x03FF
    );
}

#[test]
fn exposes_only_narrow_side_effect_free_mmio_load_surfaces() {
    let mut memory_map = GbaMemoryMap::new().unwrap();
    memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DISPSTAT_OFFSET, 0x0036);
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, 0xBEEF);
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, 0xCAFE);
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_VCOUNT_OFFSET, 0x00A5);
            register_bank.set_key_input_register_value(0x02F7);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x1234)?;
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_IF_OFFSET, 0x00F0);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0xFFFF)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0xFFFF)?;
            register_bank.write_visible_readback_halfword(GBA_IO_REGISTER_TM0CNT_HI_OFFSET, 0x0080);
            Ok(())
        })
        .unwrap();

    let vcount_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let vcount_byte_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), Arm7tdmiMemoryAccessWidth::Byte)
        .unwrap();
    let vcount_high_byte_surface = memory_map
        .direct_safe_load_surface(0x0400_0001 + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), Arm7tdmiMemoryAccessWidth::Byte)
        .unwrap();
    let dispstat_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let waitcnt_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let ime_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IME_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let ie_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let if_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IF_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let keyinput_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let sound_psg_mix_control_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let sound_psg_mix_control_low_byte_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Byte)
        .unwrap();
    let sound_psg_mix_control_high_byte_surface = memory_map
        .direct_safe_load_surface(0x0400_0001 + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Byte)
        .unwrap();
    let timer_control_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let dma_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    let dma_word_surface = memory_map
        .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(vcount_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(vcount_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x00A5
    );
    assert_eq!(
        vcount_byte_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoByte {
            local_address: GBA_IO_REGISTER_VCOUNT_OFFSET,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(vcount_byte_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0xA5
    );
    assert_eq!(
        vcount_high_byte_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoByte {
            local_address: GBA_IO_REGISTER_VCOUNT_OFFSET + 1,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(vcount_high_byte_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0x00
    );
    assert_eq!(dispstat_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(dispstat_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0036
    );
    assert_eq!(waitcnt_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(waitcnt_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x4014
    );
    assert_eq!(ime_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(ime_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0001
    );
    assert_eq!(ie_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(ie_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x1234
    );
    assert_eq!(if_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(if_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x00F0
    );
    assert_eq!(keyinput_surface, Some(GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword));
    assert_eq!(
        memory_map
            .load_direct_safe_value(keyinput_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x02F7
    );
    assert_eq!(
        sound_psg_mix_control_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlHalfword)
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(sound_psg_mix_control_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0xFF77
    );
    assert_eq!(
        sound_psg_mix_control_low_byte_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte {
            local_address: GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(sound_psg_mix_control_low_byte_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0x77
    );
    assert_eq!(
        sound_psg_mix_control_high_byte_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte {
            local_address: GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET + 1,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(sound_psg_mix_control_high_byte_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap(),
        0xFF
    );
    assert_eq!(
        timer_control_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoTimerControlHalfword {
            local_address: GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(timer_control_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0080
    );
    assert_eq!(
        dma_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword {
            local_address: GBA_IO_REGISTER_DMA3DAD_LO_OFFSET,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(dma_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0xBEEF
    );
    assert_eq!(
        dma_word_surface,
        Some(GbaMemoryMapDirectSafeLoadSurface::IoDmaWord {
            local_address: GBA_IO_REGISTER_DMA3DAD_LO_OFFSET,
        })
    );
    assert_eq!(
        memory_map
            .load_direct_safe_value(dma_word_surface.unwrap(), Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0xCAFE_BEEF
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IME_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_IF_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), Arm7tdmiMemoryAccessWidth::Byte,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET), Arm7tdmiMemoryAccessWidth::Word,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_TM0CNT_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword,)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap()
            .is_none()
    );
    assert!(
        memory_map
            .direct_safe_load_surface(0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), Arm7tdmiMemoryAccessWidth::Byte)
            .unwrap()
            .is_none()
    );
}
