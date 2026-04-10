use common_errors::DolrusError;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};

pub(crate) fn collect_machine_media_snapshot(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<HeadlessGbaLinkedSessionMachineMediaSnapshot, DolrusError> {
    Ok(HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        linked_session_driver.current_machine_load_report(console_index)?,
        linked_session_driver.machine_media_provenance(console_index)?,
        linked_session_driver
            .machine_cartridge_rom_source_path(console_index)?
            .map(ToOwned::to_owned),
    )
    .with_display_state(Some(
        linked_session_driver
            .linked_session()
            .machine(console_index)?
            .display_state()?,
    ))
    .with_runtime_state(Some(
        linked_session_driver
            .linked_session()
            .machine(console_index)?
            .runtime_state()?,
    ))
    .with_cartridge_hardware_snapshot(collect_machine_cartridge_hardware_snapshot(linked_session_driver, console_index)?))
}

pub(crate) fn collect_machine_cartridge_hardware_snapshot(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>, DolrusError> {
    let machine = linked_session_driver.linked_session().machine(console_index)?;

    if machine.cartridge_header()?.is_none() {
        return Ok(None);
    }

    let provisioned_rtc_gpio = machine.cartridge_provisioned_rtc_gpio()?;
    let provisioned_e_reader = machine.cartridge_provisioned_e_reader()?;
    let provisioned_light_sensor = machine.cartridge_provisioned_light_sensor()?;
    let provisioned_gyro_sensor = machine.cartridge_provisioned_gyro_sensor()?;
    let provisioned_rumble = machine.cartridge_provisioned_rumble()?;
    let provisioned_tilt_sensor = machine.cartridge_provisioned_tilt_sensor()?;
    let e_reader_scan_status = machine.cartridge_e_reader_scan_status()?;
    let e_reader_scan_enabled = e_reader_scan_status.is_some_and(|scan_status| scan_status.scan_enabled());
    let e_reader_scan_x = e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_x());
    let e_reader_scan_y = e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_y());
    let e_reader_configured_scan_height = e_reader_scan_status.map_or(0, |scan_status| scan_status.configured_scan_height());
    let e_reader_current_scanline_block_loaded = e_reader_scan_status.is_some_and(|scan_status| scan_status.current_scanline_block_loaded());
    let e_reader_activated_scan_card_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.activated_scan_card_count());
    let e_reader_queued_scan_card_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.queued_scan_card_count());
    let e_reader_active_scan_card_scanline_block_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.active_scan_card_scanline_block_count());
    let e_reader_remaining_scanline_block_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.remaining_scanline_block_count());
    let rumble_active = machine.cartridge_rumble_active()?;
    let rtc_control = machine.cartridge_rtc_control()?;
    let rtc_time_bytes = machine.cartridge_rtc_time_bytes()?;
    let light_sensor_luminance_level = machine.cartridge_light_sensor_luminance_level()?;
    let gyro_sensor_sample = machine.cartridge_gyro_sensor_sample()?;
    let tilt_sensor_sample_levels = machine.cartridge_tilt_sensor_sample_levels()?;

    if !provisioned_rtc_gpio
        && !provisioned_e_reader
        && !provisioned_light_sensor
        && !provisioned_gyro_sensor
        && !provisioned_rumble
        && !provisioned_tilt_sensor
        && !e_reader_scan_enabled
        && e_reader_scan_x == 0
        && e_reader_scan_y == 0
        && e_reader_configured_scan_height == 0
        && !e_reader_current_scanline_block_loaded
        && e_reader_activated_scan_card_count == 0
        && e_reader_queued_scan_card_count == 0
        && e_reader_active_scan_card_scanline_block_count == 0
        && e_reader_remaining_scanline_block_count == 0
        && !rumble_active
        && rtc_control.is_none()
        && rtc_time_bytes.is_none()
        && light_sensor_luminance_level.is_none()
        && gyro_sensor_sample.is_none()
        && tilt_sensor_sample_levels.is_none()
    {
        return Ok(None);
    }

    Ok(Some(
        HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            provisioned_rtc_gpio,
            provisioned_e_reader,
            provisioned_light_sensor,
            provisioned_gyro_sensor,
            provisioned_rumble,
            provisioned_tilt_sensor,
            e_reader_scan_enabled,
            e_reader_scan_x,
            e_reader_scan_y,
            e_reader_configured_scan_height,
            e_reader_current_scanline_block_loaded,
            e_reader_activated_scan_card_count,
            e_reader_queued_scan_card_count,
            e_reader_active_scan_card_scanline_block_count,
            e_reader_remaining_scanline_block_count,
            rumble_active,
        )
        .with_rtc_state(rtc_control, rtc_time_bytes)
        .with_light_sensor_luminance_level(light_sensor_luminance_level)
        .with_gyro_sensor_sample(gyro_sensor_sample)
        .with_tilt_sensor_sample_levels(tilt_sensor_sample_levels),
    ))
}
