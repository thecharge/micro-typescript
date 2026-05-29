//! `mtsc-emu [--trace] <file.ts>` — compile and run an MTSC-TS program on the
//! host emulator, printing console output and the result (SYS-SPEC §8, §10).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut trace = false;
    let mut path = None;
    for a in &args {
        if a == "--trace" {
            trace = true;
        } else {
            path = Some(a.clone());
        }
    }
    let Some(path) = path else {
        eprintln!("usage: mtsc-emu [--trace] <file.ts>");
        return ExitCode::FAILURE;
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    match mtsc_emu::run_source(&src) {
        Ok(r) => {
            for line in &r.console {
                println!("{line}");
            }
            if let Some(t) = &r.trap {
                eprintln!("trap: {t}");
                return ExitCode::FAILURE;
            }
            match r.result {
                Some(n) => {
                    println!("=> {}", mtsc_emu::format_console(&mtsc_hal::ConsoleVal::Num(n)))
                }
                None => println!("=> undefined"),
            }
            if trace {
                eprintln!(
                    "[ops={}] [hal_calls={:?}] [gpio={:?}]",
                    r.ops, r.hal_calls, r.gpio_writes
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
