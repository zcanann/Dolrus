const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const POST_EVENT_EDGE_CYCLE_COUNT: u32 = 3;

mod machine_interrupt_audio_dma_irq_delay_integration_tests;
mod machine_interrupt_cpu_irq_control_integration_tests;
#[path = "machine_interrupt_game_pak_integration_tests.rs"]
mod machine_interrupt_game_pak_integration_tests;
mod machine_interrupt_irq_delivery_delay_integration_tests;
mod machine_interrupt_no_bios_irq_integration_tests;
mod machine_interrupt_serial_irq_delay_integration_tests;
