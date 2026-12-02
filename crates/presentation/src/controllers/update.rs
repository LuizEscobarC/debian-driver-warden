use std::path::Path;
use std::rc::Rc;

use application::ports::{Clock, ProgressLog};
use application::use_cases::{Remediation, Simulation};
use domain::update::{UpdateOptions, UpdateOutcome};
use infrastructure::clock::LocalClock;
use infrastructure::privileges::Privileges;
use infrastructure::update::ConsoleFileLog;

use crate::{composition, markdown};

const LOG_DIRECTORY: &str = "/var/log/debian-driver-warden";

fn print_simulation(simulation: &Simulation, options: &UpdateOptions, log: &dyn ProgressLog) {
    log.step("SIMULATION: nothing will change (use --apply)");
    log.step("Plan");
    simulation.plan.steps().iter().for_each(|step| log.note(step.description()));
    log.step("Packages that would be upgraded (local apt cache)");
    if simulation.upgradable.is_empty() {
        log.note("none");
    }
    simulation.upgradable.iter().for_each(|line| log.note(line));
    if simulation.context.nvidia_gpu_present {
        log.step("NVIDIA driver");
        log.note(if simulation.context.nvidia_driver_installed {
            "nvidia-driver already installed"
        } else {
            "nvidia-driver would be installed"
        });
        let installed = simulation.context.nvidia_flavor_installed.map_or_else(|| "none".to_owned(), |f| f.to_string());
        log.note(&format!("kernel module: {installed}"));
        if let Some(target) = simulation.context.flavor_switch(options) {
            log.note(&format!(
                "would switch to the {target}: install {}, remove {} (reboot required)",
                target.kernel_package(),
                target.other().kernel_package()
            ));
        }
    }
    let context = &simulation.context;
    if !context.missing_workstation_packages.is_empty() || !context.repositories_to_add.is_empty() {
        log.step("Development workstation");
        context
            .repositories_to_add
            .iter()
            .for_each(|r| log.note(&format!("repository {} would be added (key {})", r.name, r.fingerprint)));
        if !context.missing_workstation_packages.is_empty() {
            log.note(&format!("would install: {}", context.missing_workstation_packages.join(" ")));
        }
    }
    log.step("Firmware (fwupd)");
    simulation.pending_firmware.iter().for_each(|line| log.note(line));
}

fn print_diagnosis(remediation: &Remediation, log: &dyn ProgressLog) {
    log.step("What was fixed on this machine");
    markdown::change_lines(&remediation.changes).iter().for_each(|line| log.note(line));
    log.note(&format!("Current status: {}", markdown::status_line(remediation.report.status())));
    if remediation.outcome.reboot_required() {
        log.note("Some fixes only take effect after the reboot: run `governance analyze` afterwards to confirm them.");
    }
}

fn print_outcome(outcome: &UpdateOutcome, log: &dyn ProgressLog) {
    log.step("Done");
    if outcome.reboot_required() {
        log.alert("REBOOT the computer to finish.");
    }
    if let Some(password) = outcome.mok_password() {
        println!(
            "\n  ┌──────────────────────────────────────────────────────────┐\n  │ At reboot the blue \"Perform MOK management\" screen shows: │\n  │   Enroll MOK → Continue → Yes → password: {password}       │\n  │ Do NOT choose \"Continue boot\" or the driver won't load.   │\n  └──────────────────────────────────────────────────────────┘"
        );
    }
}

fn simulate(options: &UpdateOptions) -> i32 {
    let log = ConsoleFileLog::console();
    let use_case = composition::update_system(Rc::new(ConsoleFileLog::console()));
    match use_case.simulate(options) {
        Ok(simulation) => {
            print_simulation(&simulation, options, &log);
            0
        }
        Err(error) => {
            log.alert(&error.to_string());
            1
        }
    }
}

fn apply(options: &UpdateOptions) -> i32 {
    let log = match ConsoleFileLog::with_file(Path::new(LOG_DIRECTORY), &LocalClock.stamp()) {
        Ok(log) => Rc::new(log),
        Err(error) => {
            eprintln!("could not create the log in {LOG_DIRECTORY}: {error}");
            return 1;
        }
    };
    if let Some(path) = log.path() {
        log.step(&format!("Start: {} · log at {}", LocalClock.iso_8601(), path.display()));
    }
    let use_case = composition::remediate_system(Rc::clone(&log) as Rc<dyn ProgressLog>);
    log.step("Diagnosing the machine before the update");
    match use_case.execute(options) {
        Ok(remediation) => {
            print_diagnosis(&remediation, log.as_ref());
            print_outcome(&remediation.outcome, log.as_ref());
            0
        }
        Err(error) => {
            log.alert(&format!("Update aborted: {error}"));
            1
        }
    }
}

pub fn run(options: UpdateOptions, original_args: &[String]) -> i32 {
    if !options.apply {
        return simulate(&options);
    }
    let privileges = Privileges;
    if !privileges.is_root() {
        let error = privileges.reexecute_as_root(original_args);
        eprintln!("could not elevate privileges: {error}");
        return 1;
    }
    apply(&options)
}
