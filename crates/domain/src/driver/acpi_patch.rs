const LOCK: &str = "warden_acpi_notify_lock";
const HANDLER: &str = "static void nv_acpi_notify_event(";
const CALL: &str = "    rm_acpi_notify(pNvAcpiObject->sp, NV_STATE_PTR(nvl), event_type);";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchOutcome {
    Patched(String),
    AlreadyPatched,
    Unrecognized,
}

#[derive(Debug, Clone, Copy)]
pub struct AcpiNotifyPatch;

impl AcpiNotifyPatch {
    pub fn is_applied(source: &str) -> bool {
        source.contains(LOCK)
    }

    pub fn apply(source: &str) -> PatchOutcome {
        if Self::is_applied(source) {
            return PatchOutcome::AlreadyPatched;
        }
        if source.matches(HANDLER).count() != 1 || source.matches(CALL).count() != 1 {
            return PatchOutcome::Unrecognized;
        }
        let declaration = format!("#include <linux/mutex.h>\n\nstatic DEFINE_MUTEX({LOCK});\n\n{HANDLER}");
        let serialized = format!("    mutex_lock(&{LOCK});\n{CALL}\n    mutex_unlock(&{LOCK});");
        PatchOutcome::Patched(source.replacen(HANDLER, &declaration, 1).replacen(CALL, &serialized, 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVER_550: &str = "#include <linux/acpi.h>\n\nstatic void nv_acpi_notify_event(acpi_handle handle, u32 event_type, void *data)\n{\n    nv_acpi_t  *pNvAcpiObject = data;\n    nv_state_t *nvl = pNvAcpiObject->notifier_data;\n\n    rm_acpi_notify(pNvAcpiObject->sp, NV_STATE_PTR(nvl), event_type);\n}\n";

    #[test]
    fn serializes_the_notify_handler() {
        let PatchOutcome::Patched(patched) = AcpiNotifyPatch::apply(DRIVER_550) else { panic!("expected a patch") };
        assert!(patched.contains("static DEFINE_MUTEX(warden_acpi_notify_lock);\n\nstatic void nv_acpi_notify_event("));
        assert!(patched.contains(
            "    mutex_lock(&warden_acpi_notify_lock);\n    rm_acpi_notify(pNvAcpiObject->sp, NV_STATE_PTR(nvl), event_type);\n    mutex_unlock(&warden_acpi_notify_lock);\n}"
        ));
    }

    #[test]
    fn applying_twice_changes_nothing() {
        let PatchOutcome::Patched(patched) = AcpiNotifyPatch::apply(DRIVER_550) else { panic!("expected a patch") };
        assert_eq!(AcpiNotifyPatch::apply(&patched), PatchOutcome::AlreadyPatched);
    }

    #[test]
    fn refuses_a_source_it_does_not_recognize() {
        assert_eq!(AcpiNotifyPatch::apply("void other(void) {}\n"), PatchOutcome::Unrecognized);
    }
}
