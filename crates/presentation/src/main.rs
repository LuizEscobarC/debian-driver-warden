mod cli;
mod composition;
mod controllers;
mod markdown;
mod project;

use std::process::ExitCode;

use cli::Command;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match cli::parse(&args) {
        Ok(Command::Analyze(options)) => controllers::analyze::run(&options),
        Ok(Command::Update(options)) => controllers::update::run(options, &args),
        Ok(Command::Driver { ask }) => controllers::driver::run(ask),
        Ok(Command::Guard) => controllers::hooks::guard(),
        Ok(Command::Audit) => controllers::hooks::audit(),
        Ok(Command::Schedule(action)) => controllers::schedule::run(action),
        Ok(Command::Thermal(action)) => controllers::thermal::run(&action),
        Ok(Command::Keyboard(color)) => controllers::keyboard::run(color, &args),
        Ok(Command::Help) => {
            println!("{}", cli::USAGE);
            0
        }
        Err(message) => {
            eprintln!("{message}\n\n{}", cli::USAGE);
            64
        }
    };
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
