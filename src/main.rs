use std::{env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() == Some("--version".as_ref()) && args.next().is_none() {
        println!("tenon {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    eprintln!("M0: only `tenon --version` is available; the runtime is not implemented.");
    ExitCode::from(2)
}
