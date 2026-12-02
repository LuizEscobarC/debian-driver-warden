mod acpi_patch;
mod advice;
mod brief;

pub use acpi_patch::{AcpiNotifyPatch, PatchOutcome};
pub use advice::{DriverDecision, DriverFacts};
pub use brief::ContributionBrief;
