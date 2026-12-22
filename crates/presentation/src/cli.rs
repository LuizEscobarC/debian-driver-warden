use std::path::PathBuf;

use domain::keyboard::RgbColor;
use domain::shared::NvidiaFlavor;
use domain::update::{NvidiaToggle, UpdateOptions};

pub const USAGE: &str = "governance — driver, firmware and update governance for Debian 13

USAGE:
    governance analyze [--output FILE | --directory DIR] [--notify]
    governance update [--apply] [--firmware] [--no-nvidia] [--no-workstation]
                      [--nvidia-open | --nvidia-proprietary] [--nvidia-off | --nvidia-on]
                      [--nvidia-acpi-patch]
    governance guard        PreToolUse hook (reads the Claude Code JSON event on stdin)
    governance audit        PostToolUse hook (reads the Claude Code JSON event on stdin)
    governance driver [--ask]   identify the right NVIDIA driver; --ask consults Claude on unknown cases
    governance thermal [--yes] [--set PROFILE]
    governance keyboard [--color RRGGBB]   light the RGB keyboard (default ff0000) and keep it after reboot
    governance schedule install|remove
    governance help

EXIT CODES (analyze):
    0 up to date · 1 warnings · 2 failures";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportTarget {
    Console,
    File(PathBuf),
    Directory(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzeOptions {
    pub target: ReportTarget,
    pub notify: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleAction {
    Install,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThermalAction {
    Tune { assume_yes: bool },
    Set(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Analyze(AnalyzeOptions),
    Update(UpdateOptions),
    Guard,
    Audit,
    Schedule(ScheduleAction),
    Thermal(ThermalAction),
    Driver { ask: bool },
    Keyboard(RgbColor),
    Help,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let (command, rest) = args.split_first().map_or(("help", &[][..]), |(c, r)| (c.as_str(), r));
    match command {
        "analyze" => parse_analyze(rest).map(Command::Analyze),
        "update" => parse_update(rest).map(Command::Update),
        "guard" => Ok(Command::Guard),
        "audit" => Ok(Command::Audit),
        "schedule" => parse_schedule(rest).map(Command::Schedule),
        "thermal" => parse_thermal(rest).map(Command::Thermal),
        "keyboard" => parse_keyboard(rest).map(Command::Keyboard),
        "driver" => match rest {
            [] => Ok(Command::Driver { ask: false }),
            [flag] if flag == "--ask" => Ok(Command::Driver { ask: true }),
            _ => Err("driver accepts only --ask".to_owned()),
        },
        "help" | "-h" | "--help" => Ok(Command::Help),
        other => Err(format!("unknown command: {other}")),
    }
}

fn parse_analyze(args: &[String]) -> Result<AnalyzeOptions, String> {
    let mut options = AnalyzeOptions { target: ReportTarget::Console, notify: false };
    let mut iterator = args.iter();
    while let Some(argument) = iterator.next() {
        match argument.as_str() {
            "-o" | "--output" => options.target = ReportTarget::File(value(&mut iterator, argument)?),
            "-d" | "--directory" => options.target = ReportTarget::Directory(value(&mut iterator, argument)?),
            "--notify" => options.notify = true,
            other => return Err(format!("unknown option for analyze: {other}")),
        }
    }
    Ok(options)
}

fn value<'a>(iterator: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<PathBuf, String> {
    iterator.next().map(PathBuf::from).ok_or_else(|| format!("{flag} requires a path"))
}

fn parse_update(args: &[String]) -> Result<UpdateOptions, String> {
    args.iter().try_fold(UpdateOptions::default(), |options, argument| match argument.as_str() {
        "--apply" => Ok(UpdateOptions { apply: true, ..options }),
        "--firmware" => Ok(UpdateOptions { flash_firmware: true, ..options }),
        "--no-nvidia" => Ok(UpdateOptions { include_nvidia: false, ..options }),
        "--no-workstation" => Ok(UpdateOptions { include_workstation: false, ..options }),
        "--nvidia-open" => Ok(UpdateOptions { nvidia_flavor: Some(NvidiaFlavor::Open), ..options }),
        "--nvidia-proprietary" => Ok(UpdateOptions { nvidia_flavor: Some(NvidiaFlavor::Proprietary), ..options }),
        "--nvidia-acpi-patch" => Ok(UpdateOptions { nvidia_acpi_patch: true, ..options }),
        "--nvidia-off" => Ok(UpdateOptions { nvidia_toggle: Some(NvidiaToggle::Disable), ..options }),
        "--nvidia-on" => Ok(UpdateOptions { nvidia_toggle: Some(NvidiaToggle::Enable), ..options }),
        other => Err(format!("unknown option for update: {other}")),
    })
}

fn parse_thermal(args: &[String]) -> Result<ThermalAction, String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => Ok(ThermalAction::Tune { assume_yes: false }),
        ["--yes"] | ["-y"] => Ok(ThermalAction::Tune { assume_yes: true }),
        ["--set", profile] => Ok(ThermalAction::Set((*profile).to_owned())),
        _ => Err("thermal accepts --yes or --set PROFILE".to_owned()),
    }
}

fn parse_keyboard(args: &[String]) -> Result<RgbColor, String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => Ok(RgbColor::RED),
        ["--color", color] => color.parse(),
        _ => Err("keyboard accepts only --color RRGGBB".to_owned()),
    }
}

fn parse_schedule(args: &[String]) -> Result<ScheduleAction, String> {
    match args.first().map(String::as_str) {
        Some("install") => Ok(ScheduleAction::Install),
        Some("remove") => Ok(ScheduleAction::Remove),
        _ => Err("schedule requires install or remove".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn parses_analyze_with_directory_and_notification() {
        assert_eq!(
            parse(&args("analyze --directory reports --notify")),
            Ok(Command::Analyze(AnalyzeOptions {
                target: ReportTarget::Directory(PathBuf::from("reports")),
                notify: true
            }))
        );
    }

    #[test]
    fn update_defaults_to_simulation() {
        assert_eq!(parse(&args("update")), Ok(Command::Update(UpdateOptions::default())));
    }

    #[test]
    fn parses_update_flags() {
        assert_eq!(
            parse(&args("update --apply --firmware --no-nvidia --no-workstation")),
            Ok(Command::Update(UpdateOptions {
                apply: true,
                flash_firmware: true,
                include_nvidia: false,
                include_workstation: false,
                nvidia_flavor: None,
                nvidia_toggle: None,
                nvidia_acpi_patch: false
            }))
        );
    }

    #[test]
    fn parses_nvidia_flavor_switch() {
        let Ok(Command::Update(options)) = parse(&args("update --apply --nvidia-open")) else { panic!("update") };
        assert_eq!(options.nvidia_flavor, Some(NvidiaFlavor::Open));
    }

    #[test]
    fn parses_nvidia_toggle() {
        let Ok(Command::Update(options)) = parse(&args("update --apply --nvidia-off")) else { panic!("update") };
        assert_eq!(options.nvidia_toggle, Some(NvidiaToggle::Disable));
    }

    #[test]
    fn rejects_unknown_options() {
        assert!(parse(&args("update --force")).is_err());
        assert!(parse(&args("schedule")).is_err());
        assert!(parse(&args("analyze -o")).is_err());
    }

    #[test]
    fn parses_thermal_actions() {
        assert_eq!(parse(&args("thermal")), Ok(Command::Thermal(ThermalAction::Tune { assume_yes: false })));
        assert_eq!(parse(&args("thermal --yes")), Ok(Command::Thermal(ThermalAction::Tune { assume_yes: true })));
        assert_eq!(
            parse(&args("thermal --set balanced")),
            Ok(Command::Thermal(ThermalAction::Set("balanced".into())))
        );
        assert!(parse(&args("thermal --set")).is_err());
    }

    #[test]
    fn parses_keyboard_color() {
        assert_eq!(parse(&args("keyboard")), Ok(Command::Keyboard(RgbColor::RED)));
        assert_eq!(
            parse(&args("keyboard --color 0000ff")),
            Ok(Command::Keyboard(RgbColor { red: 0, green: 0, blue: 255 }))
        );
        assert!(parse(&args("keyboard --color blue")).is_err());
    }

    #[test]
    fn parses_driver_command() {
        assert_eq!(parse(&args("driver")), Ok(Command::Driver { ask: false }));
        assert_eq!(parse(&args("driver --ask")), Ok(Command::Driver { ask: true }));
        assert!(parse(&args("driver --install")).is_err());
    }

    #[test]
    fn no_arguments_shows_help() {
        assert_eq!(parse(&[]), Ok(Command::Help));
    }
}
