use std::path::PathBuf;
use std::rc::Rc;

use application::ports::ProgressLog;
use application::use_cases::{
    AdviseDriver, AnalyzeSystem, EvaluateCommand, Inspection, RecordAudit, RemediateSystem, ScheduleAnalysis, SetKeyboardColor, SourceInspection,
    TrackedAnalysis, TuneThermalProfile, UpdatePorts, UpdateSystem,
};
use infrastructure::keyboard::{KeyboardSource, UdevKeyboardLighting};
use infrastructure::thermal::{PowerProfilesCtl, ThermalSource};
use infrastructure::archive::JsonSnapshotArchive;
use domain::policy::Policy;
use infrastructure::audit::JsonLinesAuditLog;
use infrastructure::clock::LocalClock;
use infrastructure::driver::{ClaudeCliAdvisor, DebianDriverInspector};
use infrastructure::diagnostics::{
    AlsaPipewireSource, AptSource, BluezSource, DrmXrandrSource, FwupdSource, InputDevicesSource, JournalSource,
    LspciSource, LsusbSource, MokDkmsSource, NetworkManagerSource, NvidiaSource, StorageSource, SysfsPowerSource,
    SystemIdentitySource, Video4LinuxSource,
};
use infrastructure::policy::DpkgPolicyContext;
use infrastructure::scheduling::SystemdUserScheduler;
use infrastructure::update::{
    AptPackageManager, DebianUpdateInspector, DkmsAcpiPatcher, DkmsCli, FwupdUpdater, ModprobeNvidiaSwitch, MokutilEnroller,
    RebootRequiredFile, SourcesListRepositories,
};
use infrastructure::workstation::{FingerprintedRepositoryRegistrar, HomeFixer, TargetUser, WorkstationSource};

use crate::project;

const THERMAL_SAMPLES: u32 = 6;
const THERMAL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);
const TUNING_SAMPLES: u32 = 10;

fn thermal_source(samples: u32) -> ThermalSource {
    ThermalSource::new(samples, THERMAL_INTERVAL)
}

pub fn tune_thermal_profile() -> TuneThermalProfile {
    TuneThermalProfile::new(Box::new(thermal_source(TUNING_SAMPLES)), Box::new(PowerProfilesCtl::default()))
}

pub fn set_keyboard_color() -> SetKeyboardColor {
    SetKeyboardColor::new(Box::new(KeyboardSource), Box::new(UdevKeyboardLighting::default()))
}

fn inspection<S: application::ports::Source + 'static>(source: S) -> Box<dyn Inspection> {
    Box::new(SourceInspection::new(source))
}

pub fn analyze_system() -> AnalyzeSystem {
    AnalyzeSystem::new(
        vec![
            inspection(SystemIdentitySource),
            inspection(LspciSource::default()),
            inspection(LsusbSource::default()),
            inspection(NvidiaSource::default()),
            inspection(DrmXrandrSource::default()),
            inspection(AlsaPipewireSource::default()),
            inspection(NetworkManagerSource::default()),
            inspection(BluezSource::default()),
            inspection(Video4LinuxSource::default()),
            inspection(InputDevicesSource),
            inspection(KeyboardSource),
            inspection(SysfsPowerSource),
            inspection(thermal_source(THERMAL_SAMPLES)),
            inspection(StorageSource::default()),
            inspection(MokDkmsSource::default()),
            inspection(AptSource::default()),
            inspection(FwupdSource::default()),
            inspection(WorkstationSource::new(project::workstation_manifest())),
            inspection(JournalSource::default()),
        ],
        Box::new(LocalClock),
    )
}

fn archive() -> Box<JsonSnapshotArchive> {
    Box::new(JsonSnapshotArchive::new(project::latest_snapshot()))
}

pub fn tracked_analysis() -> TrackedAnalysis {
    TrackedAnalysis::new(analyze_system(), archive())
}

pub fn remediate_system(log: Rc<dyn ProgressLog>) -> RemediateSystem {
    RemediateSystem::new(analyze_system(), update_system(log), archive())
}

pub fn update_system(log: Rc<dyn ProgressLog>) -> UpdateSystem {
    UpdateSystem::new(UpdatePorts {
        inspector: Box::new(DebianUpdateInspector::new(project::workstation_manifest())),
        repositories: Box::new(SourcesListRepositories),
        third_party: Box::new(FingerprintedRepositoryRegistrar::default()),
        home: Box::new(HomeFixer::new(TargetUser::resolve())),
        gpu: Box::new(ModprobeNvidiaSwitch::new(Rc::clone(&log))),
        patcher: Box::new(DkmsAcpiPatcher::new(Rc::clone(&log))),
        packages: Box::new(AptPackageManager::new(Rc::clone(&log))),
        modules: Box::new(DkmsCli::default()),
        mok: Box::new(MokutilEnroller::default()),
        firmware: Box::new(FwupdUpdater::new(Rc::clone(&log))),
        reboot: Box::new(RebootRequiredFile),
        log,
    })
}

pub fn advise_driver() -> AdviseDriver {
    AdviseDriver::new(Box::new(DebianDriverInspector::default()), Box::new(ClaudeCliAdvisor::new(project::root())))
}

pub fn evaluate_command() -> EvaluateCommand {
    EvaluateCommand::new(Policy::standard(), Box::new(DpkgPolicyContext::default()))
}

pub fn record_audit() -> RecordAudit {
    RecordAudit::new(Box::new(JsonLinesAuditLog::new(project::audit_log())), Box::new(LocalClock))
}

pub fn schedule_analysis() -> Result<ScheduleAnalysis, std::io::Error> {
    let executable: PathBuf = std::env::current_exe()?;
    Ok(ScheduleAnalysis::new(Box::new(SystemdUserScheduler::new(executable, project::reports()))))
}
