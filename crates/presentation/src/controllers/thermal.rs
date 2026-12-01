use std::io::{self, BufRead, IsTerminal, Write};

use application::ports::Confirmation;
use domain::thermal::{ThermalOutcome, ThermalSample};

use crate::cli::ThermalAction;
use crate::composition;

#[derive(Debug)]
struct TerminalConfirmation {
    assume_yes: bool,
}

impl Confirmation for TerminalConfirmation {
    fn confirm(&self, question: &str) -> bool {
        println!("{question}");
        if self.assume_yes {
            println!("yes (--yes)");
            return true;
        }
        if !io::stdin().is_terminal() {
            println!("No terminal to answer: run `governance thermal --yes` to confirm.");
            return false;
        }
        print!("[y/N] ");
        let _ = io::stdout().flush();
        let mut answer = String::new();
        let _ = io::stdin().lock().read_line(&mut answer);
        matches!(answer.trim().to_lowercase().as_str(), "y" | "yes" | "s" | "sim")
    }
}

fn report(outcome: &ThermalOutcome) {
    match outcome {
        ThermalOutcome::NothingToDo(sample) => {
            println!("✅ Nothing to change: {}", sample.summary());
            if !sample.needs_performance_profile() {
                println!("The fans keep up with the temperature in the current profile.");
            }
        }
        ThermalOutcome::Declined(sample) => println!("Profile kept: {}", sample.summary()),
        ThermalOutcome::Switched { before, after } => print_switch(before, after),
    }
}

fn print_switch(before: &ThermalSample, after: &ThermalSample) {
    println!("\nWhat was fixed on this machine");
    println!("  before: {}", before.summary());
    println!("  after:  {}", after.summary());
    let fixed = before.needs_performance_profile() && !after.needs_performance_profile();
    println!(
        "  {}",
        if fixed {
            "✅ Fans now ramp up with the temperature. Revert any time: `governance thermal --set balanced`."
        } else {
            "Profile switched. The fans may need a few more seconds to settle; run `governance analyze` to confirm."
        }
    );
}

pub fn run(action: &ThermalAction) -> i32 {
    let use_case = composition::tune_thermal_profile();
    println!("Measuring temperature and fans for a few seconds...");
    let outcome = match action {
        ThermalAction::Tune { assume_yes } => use_case.execute(&TerminalConfirmation { assume_yes: *assume_yes }),
        ThermalAction::Set(profile) => use_case.force(profile),
    };
    match outcome {
        Ok(outcome) => {
            report(&outcome);
            0
        }
        Err(error) => {
            eprintln!("thermal: {error}");
            1
        }
    }
}
