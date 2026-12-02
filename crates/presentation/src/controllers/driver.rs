use application::use_cases::DriverAdvice;
use domain::driver::DriverDecision;

use crate::composition;

const UNKNOWN_EXIT_CODE: i32 = 3;

fn recommendation(decision: &DriverDecision) -> (String, Option<&'static str>) {
    match decision {
        DriverDecision::NoGpu => ("No NVIDIA GPU found: nothing to install.".to_owned(), None),
        DriverDecision::Install { package } => (
            format!("Install {package} from the Debian repositories."),
            Some("governance update --apply"),
        ),
        DriverDecision::PatchAcpiNotify { reason } => (
            format!("Serialize ACPI notifications in the driver: {reason}."),
            Some("governance update --apply --nvidia-acpi-patch"),
        ),
        DriverDecision::Keep { reason } => (format!("Keep the current driver: {reason}."), None),
        DriverDecision::Unknown { reason } => (format!("The rules do not cover this case: {reason}."), None),
    }
}

fn print_inference(advice: &DriverAdvice, asked: bool) {
    let Some(brief) = &advice.brief else {
        return;
    };
    match &advice.answer {
        Some(Ok(answer)) => println!("\nClaude's analysis:\n{answer}"),
        Some(Err(error)) => println!("\nClaude could not be consulted: {error}\n\nBrief to hand to Claude Code:\n\n{brief}"),
        None if asked => println!("\nThe claude CLI is not installed. Brief to hand to Claude Code:\n\n{brief}"),
        None => println!("\nRun `governance driver --ask` to consult Claude, or hand it this brief:\n\n{brief}"),
    }
}

pub fn run(ask: bool) -> i32 {
    let advice = composition::advise_driver().execute(ask);
    advice.facts.lines().iter().for_each(|line| println!("{line}"));
    let (text, command) = recommendation(&advice.decision);
    println!("\nRecommendation: {text}");
    if advice.facts.disabled {
        println!("The driver is currently disabled; add --nvidia-on to load it again.");
    }
    if let Some(command) = command {
        println!("Run: {command}");
    }
    print_inference(&advice, ask);
    if advice.brief.is_some() { UNKNOWN_EXIT_CODE } else { 0 }
}
