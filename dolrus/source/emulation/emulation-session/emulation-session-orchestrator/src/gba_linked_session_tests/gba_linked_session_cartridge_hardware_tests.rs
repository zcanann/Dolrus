use super::gba_linked_session_test_support::*;

#[test]
fn set_machine_cartridge_light_sensor_luminance_level_supports_loader_provisioned_boktai_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-light-sensor-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(115);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"BOKTAI TEST\0", b"U3IE", None);

            let load_report = session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            assert!(
                load_report
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_light_sensor()
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_light_sensor());

            session
                .set_machine_cartridge_light_sensor_luminance_level(1, 3)
                .unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_gyro_sensor_sample_supports_loader_provisioned_gyro_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-gyro-sensor-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(116);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"GYRO TEST\0\0\0", b"RZWE", None);

            let load_report = session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            assert!(
                load_report
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_gyro_sensor()
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_gyro_sensor());

            session
                .set_machine_cartridge_gyro_sensor_sample(1, 0x0ABC)
                .unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_tilt_sensor_sample_levels_supports_loader_provisioned_tilt_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-tilt-sensor-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(117);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"TILT TEST\0\0\0", b"KYGE", None);

            let load_report = session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            assert!(
                load_report
                    .cartridge_metadata()
                    .unwrap()
                    .provisioned_tilt_sensor()
            );
            let cartridge_hardware_state = session
                .machine(1)
                .unwrap()
                .cartridge_hardware_state()
                .unwrap()
                .unwrap();
            assert!(cartridge_hardware_state.provisioned_tilt_sensor());

            session
                .set_machine_cartridge_tilt_sensor_sample_levels(1, 0x0345, 0x0678)
                .unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_light_sensor_luminance_level_rejects_non_light_sensor_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-light-sensor-missing-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(118);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"PLAIN CART\0\0", b"PLN1", Some((0x0120, b"SRAM_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let set_error = session
                .set_machine_cartridge_light_sensor_luminance_level(1, 3)
                .unwrap_err();

            assert_eq!(set_error.message(), "gba cartridge light-sensor luminance requires a provisioned light sensor");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_gyro_sensor_sample_rejects_non_gyro_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-gyro-sensor-missing-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(119);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"PLAIN CART\0\0", b"PLN1", Some((0x0120, b"SRAM_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let set_error = session
                .set_machine_cartridge_gyro_sensor_sample(1, 0x0ABC)
                .unwrap_err();

            assert_eq!(set_error.message(), "gba cartridge gyro-sensor sample requires a provisioned gyro sensor");
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_machine_cartridge_tilt_sensor_sample_levels_rejects_non_tilt_cartridges() {
    std::thread::Builder::new()
        .name("emulation-session-cartridge-tilt-sensor-missing-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(120);
            let mut session = GbaLinkedSession::new(session_id, 2).unwrap();
            let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000, b"PLAIN CART\0\0", b"PLN1", Some((0x0120, b"SRAM_V")));

            session
                .load_machine_program(1, GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes))
                .unwrap();

            let set_error = session
                .set_machine_cartridge_tilt_sensor_sample_levels(1, 0x0345, 0x0678)
                .unwrap_err();

            assert_eq!(set_error.message(), "gba cartridge tilt-sensor sample levels require a provisioned tilt sensor");
        })
        .unwrap()
        .join()
        .unwrap();
}
