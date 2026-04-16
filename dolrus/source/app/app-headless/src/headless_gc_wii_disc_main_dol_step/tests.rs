use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use emulation_common_disc::DISC_HEADER_REQUIRED_BYTE_COUNT;
use emulation_wii_loader::wii_synthetic_disc_fixture::{WiiEncryptedPartitionBootMetadataFixture, build_wii_disc_bytes};
use serde_json::Value;

use super::{HeadlessGcWiiDiscMainDolStepRequest, step_gc_wii_disc_main_dol_and_format_output};

#[test]
fn steps_gamecube_direct_disc_media_through_the_staged_main_dol_entry_path() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-step");
    let disc_file_path = temporary_directory.join("zelda.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string()).with_main_dol_instruction_count(18),
    )
    .unwrap();

    assert!(formatted_output.contains("Dolrus headless GC/Wii disc main-DOL step completed."));
    assert!(formatted_output.contains("format=GameCubeOpticalDisc"));
    assert!(
        formatted_output.contains(
            "gamecube boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=18 main-dol-trace-instructions=0 main-dol-read-capture-limit=0 main-dol-write-capture-limit=0 main-dol-capture-address-range=none"
        )
    );
    assert!(formatted_output.contains("gamecube main-dol entry=0x80003100 launch-pc=0x80003100 executed-instructions=18 stop-reason=budget-exhausted"));
    assert!(formatted_output.contains("gamecube final pc=0x00000000 lr=0x00000000"));
    assert!(formatted_output.contains("gamecube registers r1=0x816FFFF0 r2=0x00000000 r3=0x81700002 r4=0x81712345 r6=0x80003204 r12=0x00000000"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn steps_wii_disc_media_through_the_staged_main_dol_entry_path_when_common_keys_are_available() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-step");
    let disc_file_path = temporary_directory.join("galaxy.iso");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(18),
    )
    .unwrap();

    assert!(formatted_output.contains("format=WiiOpticalDisc"));
    assert!(formatted_output.contains(
        "wii boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=18 main-dol-trace-instructions=0 main-dol-read-capture-limit=0 main-dol-write-capture-limit=0 main-dol-capture-address-range=none"
    ));
    assert!(formatted_output.contains("wii decrypted-data available=yes common-key-indexes=1"));
    assert!(formatted_output.contains("wii main-dol entry=0x80003100 launch-pc=0x80003100 executed-instructions=18 stop-reason=budget-exhausted"));
    assert!(formatted_output.contains("wii final pc=0x00000000 lr=0x00000000"));
    assert!(formatted_output.contains("wii registers r1=0x816FFFF0 r3=0x81700002 r4=0x81712345 r6=0x80003204 r12=0x00000000"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn traces_the_first_gamecube_main_dol_instructions_when_requested() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-trace");
    let disc_file_path = temporary_directory.join("trace.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_main_dol_instruction_count(5)
            .with_main_dol_trace_instruction_count(3),
    )
    .unwrap();

    assert!(formatted_output.contains(
        "gamecube boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=5 main-dol-trace-instructions=3 main-dol-read-capture-limit=0 main-dol-write-capture-limit=0 main-dol-capture-address-range=none"
    ));
    assert!(formatted_output.contains("gamecube instruction-trace requested=3 captured=3"));
    assert!(formatted_output.contains("gamecube instruction-trace step=0 pc=0x80003100 instruction=0x7D8802A6 next-pc=0x80003104 lr=0x00000000"));
    assert!(formatted_output.contains("gamecube instruction-trace step=1 pc=0x80003104 instruction=0x3C20816F next-pc=0x80003108 lr=0x00000000"));
    assert!(formatted_output.contains("gamecube instruction-trace step=2 pc=0x80003108 instruction=0x6021FFF0 next-pc=0x8000310C lr=0x00000000"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn traces_the_first_wii_main_dol_instructions_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-trace");
    let disc_file_path = temporary_directory.join("trace.iso");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(4)
            .with_main_dol_trace_instruction_count(2),
    )
    .unwrap();

    assert!(formatted_output.contains(
        "wii boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=4 main-dol-trace-instructions=2 main-dol-read-capture-limit=0 main-dol-write-capture-limit=0 main-dol-capture-address-range=none"
    ));
    assert!(formatted_output.contains("wii instruction-trace requested=2 captured=2"));
    assert!(formatted_output.contains("wii instruction-trace step=0 pc=0x80003100 instruction=0x7D8802A6 next-pc=0x80003104 lr=0x00000000"));
    assert!(formatted_output.contains("wii instruction-trace step=1 pc=0x80003104 instruction=0x3C20816F next-pc=0x80003108 lr=0x00000000"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn captures_the_first_gamecube_main_dol_mem1_reads_when_requested() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-read-capture");
    let disc_file_path = temporary_directory.join("reads.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_main_dol_instruction_count(18)
            .with_main_dol_read_capture_limit(3),
    )
    .unwrap();

    assert!(formatted_output.contains("gamecube main-ram-read-capture requested=3 captured=3"));
    assert!(formatted_output.contains("gamecube main-ram-read step=10 address=0x80003200 width-bytes=4 value=0x81712345"));
    assert!(formatted_output.contains("gamecube main-ram-read step=12 address=0x80003204 width-bytes=1 value=0x24"));
    assert!(formatted_output.contains("gamecube main-ram-read step=14 address=0x80003204 width-bytes=2 value=0x2424"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn captures_the_first_wii_main_dol_mem1_reads_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-read-capture");
    let disc_file_path = temporary_directory.join("reads.iso");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(18)
            .with_main_dol_read_capture_limit(3),
    )
    .unwrap();

    assert!(formatted_output.contains("wii main-ram-read-capture requested=3 captured=3"));
    assert!(formatted_output.contains("wii main-ram-read step=10 address=0x80003200 width-bytes=4 value=0x81712345"));
    assert!(formatted_output.contains("wii main-ram-read step=12 address=0x80003204 width-bytes=1 value=0x24"));
    assert!(formatted_output.contains("wii main-ram-read step=14 address=0x80003204 width-bytes=2 value=0x2424"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn captures_the_first_gamecube_main_dol_mem1_writes_when_requested() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-write-capture");
    let disc_file_path = temporary_directory.join("writes.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_main_dol_instruction_count(18)
            .with_main_dol_write_capture_limit(2),
    )
    .unwrap();

    assert!(formatted_output.contains("gamecube main-ram-write-capture requested=2 captured=2"));
    assert!(formatted_output.contains("gamecube main-ram-write step=8 address=0x80003200 width-bytes=4 value=0x81712345"));
    assert!(formatted_output.contains("gamecube main-ram-write step=13 address=0x80003205 width-bytes=1 value=0x24"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn captures_the_first_wii_main_dol_mem1_writes_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-write-capture");
    let disc_file_path = temporary_directory.join("writes.iso");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(18)
            .with_main_dol_write_capture_limit(2),
    )
    .unwrap();

    assert!(formatted_output.contains("wii main-ram-write-capture requested=2 captured=2"));
    assert!(formatted_output.contains("wii main-ram-write step=8 address=0x80003200 width-bytes=4 value=0x81712345"));
    assert!(formatted_output.contains("wii main-ram-write step=13 address=0x80003205 width-bytes=1 value=0x24"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn filters_gamecube_main_dol_mem1_captures_to_the_requested_address_range() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-range-filter");
    let disc_file_path = temporary_directory.join("range-filter.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_main_dol_instruction_count(18)
            .with_main_dol_read_capture_limit(3)
            .with_main_dol_write_capture_limit(3)
            .with_main_dol_capture_address_range(0x8000_3204, 0x8000_3206),
    )
    .unwrap();

    assert!(formatted_output.contains(
        "gamecube boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=18 main-dol-trace-instructions=0 main-dol-read-capture-limit=3 main-dol-write-capture-limit=3 main-dol-capture-address-range=[0x80003204, 0x80003206)"
    ));
    assert!(formatted_output.contains("gamecube main-ram-read-capture requested=3 captured=2"));
    assert!(formatted_output.contains("gamecube main-ram-read step=12 address=0x80003204 width-bytes=1 value=0x24"));
    assert!(formatted_output.contains("gamecube main-ram-read step=14 address=0x80003204 width-bytes=2 value=0x2424"));
    assert!(!formatted_output.contains("gamecube main-ram-read step=10 address=0x80003200 width-bytes=4 value=0x81712345"));
    assert!(formatted_output.contains("gamecube main-ram-write-capture requested=3 captured=1"));
    assert!(formatted_output.contains("gamecube main-ram-write step=13 address=0x80003205 width-bytes=1 value=0x24"));
    assert!(!formatted_output.contains("gamecube main-ram-write step=8 address=0x80003200 width-bytes=4 value=0x81712345"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn writes_a_gamecube_launch_capture_json_artifact_when_requested() {
    let temporary_directory = create_temporary_media_directory("gc-main-dol-capture");
    let disc_file_path = temporary_directory.join("capture.gcm");
    let launch_capture_file_path = temporary_directory.join("captures").join("launch.json");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_main_dol_instruction_count(18)
            .with_main_dol_trace_instruction_count(2)
            .with_main_dol_read_capture_limit(3)
            .with_launch_capture_json_file_path(launch_capture_file_path.display().to_string()),
    )
    .unwrap();
    let launch_capture_json: Value = serde_json::from_str(&fs::read_to_string(&launch_capture_file_path).unwrap()).unwrap();

    assert!(formatted_output.contains(&format!("\nlaunch-capture-output path={} format=json", launch_capture_file_path.display())));
    assert_eq!(launch_capture_json["captureFormatVersion"], 3);
    assert_eq!(launch_capture_json["consoleName"], "GameCube");
    assert_eq!(launch_capture_json["discFilePath"], disc_file_path.display().to_string());
    assert_eq!(launch_capture_json["boot"]["mainDolInstructionCount"], 18);
    assert_eq!(launch_capture_json["boot"]["mainDolReadCaptureLimit"], 3);
    assert_eq!(launch_capture_json["boot"]["mainDolWriteCaptureLimit"], 0);
    assert_eq!(launch_capture_json["launch"]["instructionTraceRequestedCount"], 2);
    assert_eq!(launch_capture_json["launch"]["instructionTraceCapturedCount"], 2);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureRequestedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureCapturedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["stepIndex"], 10);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["addressHex"], "0x80003200");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["byteWidth"], 4);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["valueHex"], "0x81712345");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["stepIndex"], 12);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["byteWidth"], 1);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["valueHex"], "0x24");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["stepIndex"], 14);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["byteWidth"], 2);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["valueHex"], "0x2424");
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureRequestedCount"], 0);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureCapturedCount"], 0);
    assert_eq!(launch_capture_json["launch"]["instructionTrace"][0]["programCounterHex"], "0x80003100");
    assert_eq!(launch_capture_json["launch"]["finalState"]["registers"][0]["name"], "r1");
    assert_eq!(launch_capture_json["gamecube"]["iplProvided"], false);
    assert!(launch_capture_json.get("wii").is_none());

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn writes_filtered_wii_launch_capture_json_artifact_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-range-capture");
    let disc_file_path = temporary_directory.join("range-capture.iso");
    let launch_capture_file_path = temporary_directory.join("captures").join("launch.json");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(18)
            .with_main_dol_read_capture_limit(3)
            .with_main_dol_write_capture_limit(3)
            .with_main_dol_capture_address_range(0x8000_3204, 0x8000_3206)
            .with_launch_capture_json_file_path(launch_capture_file_path.display().to_string()),
    )
    .unwrap();
    let launch_capture_json: Value = serde_json::from_str(&fs::read_to_string(&launch_capture_file_path).unwrap()).unwrap();

    assert!(formatted_output.contains(
        "wii boot=OpticalDisc max-apploader-callback-instructions=256 main-dol-instructions=18 main-dol-trace-instructions=0 main-dol-read-capture-limit=3 main-dol-write-capture-limit=3 main-dol-capture-address-range=[0x80003204, 0x80003206)"
    ));
    assert_eq!(launch_capture_json["captureFormatVersion"], 3);
    assert_eq!(launch_capture_json["boot"]["mainDolCaptureAddressRangeStartHex"], "0x80003204");
    assert_eq!(launch_capture_json["boot"]["mainDolCaptureAddressRangeEndExclusiveHex"], "0x80003206");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureRequestedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureCapturedCount"], 2);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["stepIndex"], 12);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["byteWidth"], 1);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["stepIndex"], 14);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["byteWidth"], 2);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureRequestedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureCapturedCount"], 1);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCapture"][0]["stepIndex"], 13);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCapture"][0]["addressHex"], "0x80003205");
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCapture"][0]["byteWidth"], 1);

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn writes_a_wii_launch_capture_json_artifact_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-main-dol-capture");
    let disc_file_path = temporary_directory.join("capture.iso");
    let launch_capture_file_path = temporary_directory.join("captures").join("launch.json");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = step_gc_wii_disc_main_dol_and_format_output(
        &HeadlessGcWiiDiscMainDolStepRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_main_dol_instruction_count(18)
            .with_main_dol_read_capture_limit(3)
            .with_launch_capture_json_file_path(launch_capture_file_path.display().to_string()),
    )
    .unwrap();
    let launch_capture_json: Value = serde_json::from_str(&fs::read_to_string(&launch_capture_file_path).unwrap()).unwrap();

    assert!(formatted_output.contains(&format!("\nlaunch-capture-output path={} format=json", launch_capture_file_path.display())));
    assert_eq!(launch_capture_json["captureFormatVersion"], 3);
    assert_eq!(launch_capture_json["consoleName"], "Wii");
    assert_eq!(launch_capture_json["wii"]["decryptedDataAvailable"], true);
    assert_eq!(launch_capture_json["wii"]["commonKeyIndexes"][0], 1);
    assert_eq!(launch_capture_json["wii"]["dataPartition"]["partitionOffsetHex"], "0x00050000");
    assert_eq!(launch_capture_json["wii"]["dataPartition"]["titleIdHex"], "0x10000524D4745");
    assert_eq!(launch_capture_json["launch"]["runOutcome"]["executedInstructionCount"], 18);
    assert_eq!(launch_capture_json["boot"]["mainDolReadCaptureLimit"], 3);
    assert_eq!(launch_capture_json["boot"]["mainDolWriteCaptureLimit"], 0);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureRequestedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCaptureCapturedCount"], 3);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["stepIndex"], 10);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["addressHex"], "0x80003200");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["byteWidth"], 4);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][0]["valueHex"], "0x81712345");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["stepIndex"], 12);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["byteWidth"], 1);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][1]["valueHex"], "0x24");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["stepIndex"], 14);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["addressHex"], "0x80003204");
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["byteWidth"], 2);
    assert_eq!(launch_capture_json["launch"]["mainRamReadCapture"][2]["valueHex"], "0x2424");
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureRequestedCount"], 0);
    assert_eq!(launch_capture_json["launch"]["mainRamWriteCaptureCapturedCount"], 0);
    assert_eq!(launch_capture_json["launch"]["finalState"]["machineState"]["privilegeLevel"], "supervisor");
    assert!(launch_capture_json.get("gamecube").is_none());

    fs::remove_dir_all(&temporary_directory).unwrap();
}

fn create_temporary_media_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!(
        "dolrus-app-headless-gc-wii-main-dol-step-{test_name}-{}-{unique_suffix}",
        std::process::id()
    ));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }
    fs::create_dir_all(&temporary_directory).unwrap();

    temporary_directory
}

fn build_gamecube_disc_bytes(
    disc_id_bytes: [u8; 6],
    game_title_text: &str,
) -> Vec<u8> {
    let mut disc_bytes = vec![0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
    disc_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
    disc_bytes[0x06] = 1;
    disc_bytes[0x07] = 2;
    disc_bytes[0x08] = 1;
    disc_bytes[0x09] = 4;
    disc_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
    let game_title_bytes = game_title_text.as_bytes();
    disc_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
    write_gamecube_boot_metadata(&mut disc_bytes);
    disc_bytes
}

fn write_gamecube_boot_metadata(disc_bytes: &mut Vec<u8>) {
    let main_dol_bytes = build_sample_main_dol_bytes();
    let apploader_total_byte_count = 0x18A0usize;
    let required_disc_byte_count = (0x2440 + apploader_total_byte_count)
        .max(0x4000 + 0x500)
        .max(0x3000 + main_dol_bytes.len());
    if disc_bytes.len() < required_disc_byte_count {
        disc_bytes.resize(required_disc_byte_count, 0);
    }

    disc_bytes[0x440..0x2440].copy_from_slice(&build_sample_bi2_bytes());
    write_big_endian_u32(disc_bytes, 0x420, 0x3000);
    write_big_endian_u32(disc_bytes, 0x424, 0x4000);
    write_big_endian_u32(disc_bytes, 0x428, 0x500);
    write_big_endian_u32(disc_bytes, 0x42C, 0x900);
    disc_bytes[0x2440..0x2450].copy_from_slice(&[
        b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
    ]);
    write_big_endian_u32(disc_bytes, 0x2450, 0x8120_0000);
    write_big_endian_u32(disc_bytes, 0x2454, 0x1800);
    write_big_endian_u32(disc_bytes, 0x2458, 0x80);
    write_synthetic_apploader_body_bytes(disc_bytes, 0x2460, 0x1800, 0x80);
    disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
}

fn build_sample_bi2_bytes() -> [u8; 0x2000] {
    let mut bi2_bytes = [0u8; 0x2000];
    for bi2_byte_index in 0..bi2_bytes.len() {
        bi2_bytes[bi2_byte_index] = (bi2_byte_index % u8::MAX as usize) as u8;
    }
    write_big_endian_u32(&mut bi2_bytes, 0x00, 0x20);
    write_big_endian_u32(&mut bi2_bytes, 0x04, 0x0180_0000);
    write_big_endian_u32(&mut bi2_bytes, 0x08, 0x100);
    write_big_endian_u32(&mut bi2_bytes, 0x0C, 1);
    write_big_endian_u32(&mut bi2_bytes, 0x18, 1);
    bi2_bytes
}

fn build_sample_main_dol_bytes() -> Vec<u8> {
    let mut dol_bytes = vec![0; 0x14E];
    write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
    write_big_endian_u32(&mut dol_bytes, 0x1C, 0x148);
    write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
    write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
    write_big_endian_u32(&mut dol_bytes, 0x90, 0x48);
    write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
    write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_3300);
    write_big_endian_u32(&mut dol_bytes, 0xDC, 0x20);
    write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
    dol_bytes[0x100..0x148].copy_from_slice(&build_sample_text_section_bytes());
    dol_bytes[0x148..0x14E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    dol_bytes
}

fn build_sample_text_section_bytes() -> [u8; 0x48] {
    let mut text_section_bytes = [0; 0x48];
    for (instruction_offset, instruction_word) in [
        (0x00usize, 0x7D88_02A6u32),
        (0x04, 0x3C20_816F),
        (0x08, 0x6021_FFF0),
        (0x0C, 0x3861_0010),
        (0x10, 0x6464_0001),
        (0x14, 0x6084_2345),
        (0x18, 0x3CC0_8000),
        (0x1C, 0x60C6_31FC),
        (0x20, 0x9486_0004),
        (0x24, 0x3906_FFFC),
        (0x28, 0x84E8_0004),
        (0x2C, 0x7CCB_3378),
        (0x30, 0x8D2B_0004),
        (0x34, 0x9D2B_0001),
        (0x38, 0xA546_0004),
        (0x3C, 0xB543_0002),
        (0x40, 0x7D88_03A6),
        (0x44, 0x4E80_0020),
    ] {
        write_big_endian_u32(&mut text_section_bytes, instruction_offset, instruction_word);
    }
    text_section_bytes
}

fn write_synthetic_apploader_body_bytes(
    disc_bytes: &mut [u8],
    apploader_code_offset: usize,
    apploader_code_size_bytes: usize,
    apploader_trailer_size_bytes: usize,
) {
    for apploader_code_byte_index in 0..apploader_code_size_bytes {
        disc_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
    }

    for (instruction_offset, instruction_word) in [
        (0x00usize, 0x3CE0_8120u32),
        (0x04, 0x60E7_0040),
        (0x08, 0x3D00_8120),
        (0x0C, 0x6108_0060),
        (0x10, 0x3D20_8120),
        (0x14, 0x6129_00A0),
        (0x18, 0x90E3_0000),
        (0x1C, 0x9104_0000),
        (0x20, 0x9125_0000),
        (0x24, 0x4E80_0020),
        (0x40, 0x4E80_0020),
        (0x60, 0x3CC0_8000),
        (0x64, 0x60C6_3100),
        (0x68, 0x90C3_0000),
        (0x6C, 0x38E0_0030),
        (0x70, 0x90E4_0000),
        (0x74, 0x3900_0C00),
        (0x78, 0x9105_0000),
        (0x7C, 0x3D20_8000),
        (0x80, 0x6129_3104),
        (0x84, 0x3D40_8120),
        (0x88, 0x614A_0098),
        (0x8C, 0x9149_0000),
        (0x90, 0x3860_0001),
        (0x94, 0x4E80_0020),
        (0x98, 0x3860_0000),
        (0x9C, 0x4E80_0020),
        (0xA0, 0x3C60_8000),
        (0xA4, 0x6063_3100),
        (0xA8, 0x4E80_0020),
    ] {
        write_big_endian_u32(disc_bytes, apploader_code_offset + instruction_offset, instruction_word);
    }

    let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
    for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
        disc_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
    }
}

fn write_big_endian_u32(
    destination_bytes: &mut [u8],
    offset: usize,
    value: u32,
) {
    destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}
