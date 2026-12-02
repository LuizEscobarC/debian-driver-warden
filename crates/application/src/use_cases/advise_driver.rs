use std::fmt;

use domain::driver::{ContributionBrief, DriverDecision, DriverFacts};

use crate::ports::{Advisor, DriverInspector};

const AREA: &str = "NVIDIA driver selection";

#[derive(Debug, Clone)]
pub struct DriverAdvice {
    pub facts: DriverFacts,
    pub decision: DriverDecision,
    pub brief: Option<String>,
    pub answer: Option<Result<String, String>>,
}

pub struct AdviseDriver {
    inspector: Box<dyn DriverInspector>,
    advisor: Box<dyn Advisor>,
}

impl AdviseDriver {
    pub fn new(inspector: Box<dyn DriverInspector>, advisor: Box<dyn Advisor>) -> Self {
        Self { inspector, advisor }
    }

    pub fn execute(&self, ask: bool) -> DriverAdvice {
        let facts = self.inspector.facts();
        let decision = facts.decide();
        let brief = match &decision {
            DriverDecision::Unknown { reason } => {
                Some(ContributionBrief::new(AREA, reason.clone(), facts.lines()).render())
            }
            _ => None,
        };
        let answer = brief
            .as_ref()
            .filter(|_| ask && self.advisor.is_available())
            .map(|brief| self.advisor.ask(brief).map_err(|error| error.to_string()));
        DriverAdvice { facts, decision, brief, answer }
    }
}

impl fmt::Debug for AdviseDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AdviseDriver")
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use domain::shared::{NvidiaFlavor, Version};

    use super::*;
    use crate::OperationalError;

    struct Fixed(DriverFacts);

    impl DriverInspector for Fixed {
        fn facts(&self) -> DriverFacts {
            self.0.clone()
        }
    }

    struct Recorder(Rc<Cell<u32>>);

    impl Advisor for Recorder {
        fn is_available(&self) -> bool {
            true
        }

        fn ask(&self, brief: &str) -> Result<String, OperationalError> {
            self.0.set(self.0.get() + 1);
            Ok(format!("answered {} chars", brief.len()))
        }
    }

    fn advise(facts: DriverFacts, ask: bool) -> (DriverAdvice, u32) {
        let calls = Rc::new(Cell::new(0));
        let advice = AdviseDriver::new(Box::new(Fixed(facts)), Box::new(Recorder(Rc::clone(&calls)))).execute(ask);
        (advice, calls.get())
    }

    fn known() -> DriverFacts {
        DriverFacts {
            gpu: Some("RTX 3050".into()),
            kernel: Some(Version::new(6, 12)),
            installed_driver: Some(Version::new(550, 163)),
            flavor: Some(NvidiaFlavor::Proprietary),
            ..DriverFacts::default()
        }
    }

    #[test]
    fn known_cases_are_decided_by_rules_without_inference() {
        let (advice, calls) = advise(known(), true);
        assert!(matches!(advice.decision, DriverDecision::PatchAcpiNotify { .. }));
        assert!(advice.brief.is_none());
        assert_eq!(calls, 0);
    }

    #[test]
    fn unknown_cases_produce_a_contribution_brief_and_ask_only_on_request() {
        let unknown = DriverFacts { installed_driver: None, flavor: None, ..known() };
        let (quiet, calls) = advise(unknown.clone(), false);
        assert!(quiet.brief.as_deref().is_some_and(|b| b.contains("open a pull request")));
        assert_eq!(calls, 0);
        let (asked, calls) = advise(unknown, true);
        assert!(asked.answer.is_some_and(|a| a.is_ok()));
        assert_eq!(calls, 1);
    }
}
