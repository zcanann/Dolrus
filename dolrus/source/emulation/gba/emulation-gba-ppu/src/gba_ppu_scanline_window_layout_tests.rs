use emulation_gba_io::{GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaIoRegisterBank, GbaWindowAxis, GbaWindowControlRegion, GbaWindowId};

use crate::{GbaPpuController, GbaPpuScanlineWindowLayout};

#[test]
fn resolves_scanline_window_segments_with_win0_priority_over_win1() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x6000)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Horizontal, 0x14DC)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x3264)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x1F2A)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0015)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let window_layout = ppu_controller
        .prepare_scanline_window_layout(&register_bank)
        .unwrap();

    assert_eq!(window_layout.scanline(), 20);
    assert_eq!(window_layout.segment_count(), 5);

    let segments = window_layout.segments();
    assert_eq!(segments[0].start_pixel(), 0);
    assert_eq!(segments[0].end_pixel(), 20);
    assert_eq!(segments[0].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(segments[0].control().raw_value(), 0x15);

    assert_eq!(segments[1].start_pixel(), 20);
    assert_eq!(segments[1].end_pixel(), 50);
    assert_eq!(segments[1].control_region(), GbaWindowControlRegion::Window1);
    assert_eq!(segments[1].control().raw_value(), 0x1F);

    assert_eq!(segments[2].start_pixel(), 50);
    assert_eq!(segments[2].end_pixel(), 100);
    assert_eq!(segments[2].control_region(), GbaWindowControlRegion::Window0);
    assert_eq!(segments[2].control().raw_value(), 0x2A);

    assert_eq!(segments[3].start_pixel(), 100);
    assert_eq!(segments[3].end_pixel(), 220);
    assert_eq!(segments[3].control_region(), GbaWindowControlRegion::Window1);
    assert_eq!(segments[3].control().raw_value(), 0x1F);

    assert_eq!(segments[4].start_pixel(), 220);
    assert_eq!(segments[4].end_pixel(), 240);
    assert_eq!(segments[4].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(segments[4].control().raw_value(), 0x15);

    assert_eq!(
        window_layout
            .segment_containing_pixel(49)
            .unwrap()
            .control_region(),
        GbaWindowControlRegion::Window1
    );
    assert_eq!(
        window_layout
            .segment_containing_pixel(50)
            .unwrap()
            .control_region(),
        GbaWindowControlRegion::Window0
    );
    assert_eq!(
        window_layout
            .segment_containing_pixel(219)
            .unwrap()
            .control_region(),
        GbaWindowControlRegion::Window1
    );
    assert_eq!(
        window_layout
            .segment_containing_pixel(220)
            .unwrap()
            .control_region(),
        GbaWindowControlRegion::OutsideWindow
    );
}

#[test]
fn resolves_wrapping_window_ranges_into_edge_segments() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x4000)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Horizontal, 0xDC14)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window1, GbaWindowAxis::Vertical, 0x0A1E)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WININ_OFFSET, 0x1F00)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0015)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let window_layout = GbaPpuScanlineWindowLayout::from_register_bank(&register_bank);
    let segments = window_layout.segments();

    assert_eq!(window_layout.segment_count(), 3);
    assert_eq!(segments[0].start_pixel(), 0);
    assert_eq!(segments[0].end_pixel(), 20);
    assert_eq!(segments[0].control_region(), GbaWindowControlRegion::Window1);
    assert_eq!(segments[1].start_pixel(), 20);
    assert_eq!(segments[1].end_pixel(), 220);
    assert_eq!(segments[1].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(segments[2].start_pixel(), 220);
    assert_eq!(segments[2].end_pixel(), 240);
    assert_eq!(segments[2].control_region(), GbaWindowControlRegion::Window1);
}

#[test]
fn uses_outside_window_control_across_the_scanline_when_enabled_windows_are_inactive() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x6000)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Horizontal, 0x3264)
        .unwrap();
    ppu_controller
        .write_window_bounds(&mut register_bank, GbaWindowId::Window0, GbaWindowAxis::Vertical, 0x3240)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x002A)
        .unwrap();
    register_bank.set_vertical_count_value(20);

    let scanline_preparation = ppu_controller.prepare_scanline(&register_bank).unwrap();
    let window_layout = scanline_preparation.resolve_window_layout();

    assert_eq!(window_layout.segment_count(), 1);
    assert_eq!(window_layout.segments()[0].start_pixel(), 0);
    assert_eq!(window_layout.segments()[0].end_pixel(), 240);
    assert_eq!(window_layout.segments()[0].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(window_layout.segments()[0].control().raw_value(), 0x2A);
}

#[test]
fn falls_back_to_full_visibility_segment_when_windowing_is_disabled() {
    let ppu_controller = GbaPpuController::new();
    let mut register_bank = GbaIoRegisterBank::new();

    ppu_controller
        .write_display_control(&mut register_bank, 0x1F00)
        .unwrap();
    ppu_controller
        .write_window_control_register(&mut register_bank, GBA_IO_REGISTER_WINOUT_OFFSET, 0x0000)
        .unwrap();

    let window_layout = ppu_controller
        .prepare_scanline_window_layout(&register_bank)
        .unwrap();

    assert_eq!(window_layout.segment_count(), 1);
    assert_eq!(window_layout.segments()[0].start_pixel(), 0);
    assert_eq!(window_layout.segments()[0].end_pixel(), 240);
    assert_eq!(window_layout.segments()[0].control_region(), GbaWindowControlRegion::OutsideWindow);
    assert_eq!(window_layout.segments()[0].control().raw_value(), 0x3F);
    assert!(window_layout.segment_containing_pixel(239).is_some());
    assert!(window_layout.segment_containing_pixel(240).is_none());
}
