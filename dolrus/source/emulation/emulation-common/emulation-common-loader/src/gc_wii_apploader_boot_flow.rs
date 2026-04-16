use common_errors::DolrusError;

/// Executes the shared GC/Wii apploader callback sequence through close and then stages the main DOL payload.
pub fn boot_gc_wii_main_dol_from_apploader<
    Machine,
    ExecuteCurrentApploaderCallbackUntilReturn,
    BeginApploaderInitCall,
    BeginApploaderMainCall,
    CompleteApploaderMainCall,
    CompleteApploaderCloseCall,
    StageMainDol,
>(
    machine_name: &str,
    current_phase_name: &str,
    in_entry_phase: bool,
    maximum_instruction_count: u64,
    machine: &mut Machine,
    mut execute_current_apploader_callback_from_main_ram_until_return: ExecuteCurrentApploaderCallbackUntilReturn,
    mut begin_apploader_init_call: BeginApploaderInitCall,
    mut begin_apploader_main_call: BeginApploaderMainCall,
    mut complete_apploader_main_call: CompleteApploaderMainCall,
    mut complete_apploader_close_call: CompleteApploaderCloseCall,
    mut stage_main_dol: StageMainDol,
) -> Result<(), DolrusError>
where
    ExecuteCurrentApploaderCallbackUntilReturn: FnMut(&mut Machine, u64) -> Result<(), DolrusError>,
    BeginApploaderInitCall: FnMut(&mut Machine) -> Result<(), DolrusError>,
    BeginApploaderMainCall: FnMut(&mut Machine) -> Result<(), DolrusError>,
    CompleteApploaderMainCall: FnMut(&mut Machine) -> Result<bool, DolrusError>,
    CompleteApploaderCloseCall: FnMut(&mut Machine) -> Result<(), DolrusError>,
    StageMainDol: FnMut(&mut Machine) -> Result<(), DolrusError>,
{
    if !in_entry_phase {
        return Err(DolrusError::new(format!(
            "{machine_name} can only boot the main DOL from the entry phase but the current phase is {current_phase_name}"
        )));
    }

    execute_current_apploader_callback_from_main_ram_until_return(machine, maximum_instruction_count)?;
    begin_apploader_init_call(machine)?;
    execute_current_apploader_callback_from_main_ram_until_return(machine, maximum_instruction_count)?;
    begin_apploader_main_call(machine)?;

    loop {
        execute_current_apploader_callback_from_main_ram_until_return(machine, maximum_instruction_count)?;
        if complete_apploader_main_call(machine)? {
            break;
        }
    }

    execute_current_apploader_callback_from_main_ram_until_return(machine, maximum_instruction_count)?;
    complete_apploader_close_call(machine)?;
    stage_main_dol(machine)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::boot_gc_wii_main_dol_from_apploader;
    use common_errors::DolrusError;

    #[test]
    fn rejects_booting_the_main_dol_outside_the_entry_phase() {
        let mut machine = ();
        let boot_error = boot_gc_wii_main_dol_from_apploader(
            "gamecube machine",
            "main",
            false,
            64,
            &mut machine,
            |_, _| unreachable!(),
            |_| unreachable!(),
            |_| unreachable!(),
            |_| unreachable!(),
            |_| unreachable!(),
            |_| unreachable!(),
        )
        .unwrap_err();

        assert_eq!(
            boot_error.message(),
            "gamecube machine can only boot the main DOL from the entry phase but the current phase is main"
        );
    }

    #[test]
    fn executes_the_shared_apploader_boot_flow_until_the_close_transition() {
        let execute_call_count = Cell::new(0u32);
        let complete_main_call_count = Cell::new(0u32);
        let step_log = RefCell::new(Vec::<&'static str>::new());
        let mut machine = ();

        boot_gc_wii_main_dol_from_apploader(
            "wii machine",
            "entry",
            true,
            32,
            &mut machine,
            |_, instruction_count| {
                assert_eq!(instruction_count, 32);
                let next_execute_call_count = execute_call_count.get() + 1;
                execute_call_count.set(next_execute_call_count);
                step_log.borrow_mut().push(match next_execute_call_count {
                    1 => "execute-entry",
                    2 => "execute-init",
                    3 => "execute-main-1",
                    4 => "execute-main-2",
                    5 => "execute-close",
                    _ => "execute-extra",
                });
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("begin-init");
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("begin-main");
                Ok(())
            },
            |_| {
                let next_complete_main_call_count = complete_main_call_count.get() + 1;
                complete_main_call_count.set(next_complete_main_call_count);
                step_log.borrow_mut().push(match next_complete_main_call_count {
                    1 => "complete-main-1",
                    2 => "complete-main-2",
                    _ => "complete-main-extra",
                });
                Ok(next_complete_main_call_count == 2)
            },
            |_| {
                step_log.borrow_mut().push("complete-close");
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("stage-main-dol");
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(execute_call_count.get(), 5);
        assert_eq!(complete_main_call_count.get(), 2);
        assert_eq!(
            *step_log.borrow(),
            vec![
                "execute-entry",
                "begin-init",
                "execute-init",
                "begin-main",
                "execute-main-1",
                "complete-main-1",
                "execute-main-2",
                "complete-main-2",
                "execute-close",
                "complete-close",
                "stage-main-dol",
            ]
        );
    }

    #[test]
    fn propagates_close_completion_errors_without_staging_the_main_dol() {
        let execute_call_count = Cell::new(0u32);
        let stage_main_dol_call_count = Cell::new(0u32);
        let step_log = RefCell::new(Vec::<&'static str>::new());
        let mut machine = ();

        let boot_error = boot_gc_wii_main_dol_from_apploader(
            "wii machine",
            "entry",
            true,
            12,
            &mut machine,
            |_, _| {
                execute_call_count.set(execute_call_count.get() + 1);
                step_log.borrow_mut().push("execute");
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("begin-init");
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("begin-main");
                Ok(())
            },
            |_| {
                step_log.borrow_mut().push("complete-main");
                Ok(true)
            },
            |_| {
                step_log.borrow_mut().push("complete-close");
                Err(DolrusError::new("close completion failed"))
            },
            |_| {
                stage_main_dol_call_count.set(stage_main_dol_call_count.get() + 1);
                step_log.borrow_mut().push("stage-main-dol");
                Ok(())
            },
        )
        .unwrap_err();

        assert_eq!(boot_error.message(), "close completion failed");
        assert_eq!(execute_call_count.get(), 4);
        assert_eq!(stage_main_dol_call_count.get(), 0);
        assert_eq!(
            *step_log.borrow(),
            vec![
                "execute",
                "begin-init",
                "execute",
                "begin-main",
                "execute",
                "complete-main",
                "execute",
                "complete-close",
            ]
        );
    }
}
