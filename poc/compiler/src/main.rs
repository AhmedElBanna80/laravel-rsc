//! `rust-rsc-jsx-compiler file.rsx [ClientName...]` prints the generated Rust.
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: rust-rsc-jsx-compiler file.rsx [ClientComponent...]");
        return ExitCode::FAILURE;
    };
    let result = std::fs::read_to_string(&path)
        .map_err(|e| format!("{path}: {e}"))
        .and_then(|s| rust_rsc_jsx_compiler::compile(&s, &args.collect()).map_err(|e| format!("{path}:{e}")));
    match result {
        Ok(code) => {
            print!("{code}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
