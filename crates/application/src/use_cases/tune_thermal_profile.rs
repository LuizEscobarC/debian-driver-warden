use std::fmt;

use domain::thermal::{PERFORMANCE, ThermalOutcome, ThermalSample};

use crate::OperationalError;
use crate::ports::{Confirmation, PowerProfiles, Source};

pub struct TuneThermalProfile {
    sampler: Box<dyn Source<Fact = ThermalSample>>,
    profiles: Box<dyn PowerProfiles>,
}

impl TuneThermalProfile {
    pub fn new(sampler: Box<dyn Source<Fact = ThermalSample>>, profiles: Box<dyn PowerProfiles>) -> Self {
        Self { sampler, profiles }
    }

    pub fn measure(&self) -> ThermalSample {
        self.sampler.collect()
    }

    pub fn execute(&self, confirmation: &dyn Confirmation) -> Result<ThermalOutcome, OperationalError> {
        let before = self.measure();
        if !before.needs_performance_profile() {
            return Ok(ThermalOutcome::NothingToDo(before));
        }
        let question = format!(
            "{} — the fans are not ramping up. Switch to the `{PERFORMANCE}` profile?",
            before.summary()
        );
        if !confirmation.confirm(&question) {
            return Ok(ThermalOutcome::Declined(before));
        }
        self.switch_to(PERFORMANCE, before)
    }

    pub fn force(&self, profile: &str) -> Result<ThermalOutcome, OperationalError> {
        self.switch_to(profile, self.measure())
    }

    fn switch_to(&self, profile: &str, before: ThermalSample) -> Result<ThermalOutcome, OperationalError> {
        self.profiles.activate(profile)?;
        Ok(ThermalOutcome::Switched { before, after: self.measure() })
    }
}

impl fmt::Debug for TuneThermalProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TuneThermalProfile")
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use domain::thermal::{FanReading, PlatformProfile};

    use super::*;

    #[derive(Clone)]
    struct Machine(Rc<RefCell<String>>);

    impl Machine {
        fn sample(&self) -> ThermalSample {
            let performance = *self.0.borrow() == PERFORMANCE;
            ThermalSample {
                peak_celsius: if performance { 72 } else { 97 },
                fans: vec![FanReading {
                    name: "CPU Fan".into(),
                    peak_rpm: if performance { 2400 } else { 1500 },
                    max_rpm: Some(3700),
                }],
                profile: Some(PlatformProfile {
                    current: self.0.borrow().clone(),
                    choices: vec!["balanced".into(), PERFORMANCE.into()],
                }),
                seconds: 8,
            }
        }
    }

    impl Source for Machine {
        type Fact = ThermalSample;

        fn collect(&self) -> ThermalSample {
            self.sample()
        }
    }

    impl PowerProfiles for Machine {
        fn activate(&self, profile: &str) -> Result<(), OperationalError> {
            *self.0.borrow_mut() = profile.to_owned();
            Ok(())
        }
    }

    struct Answer(bool);

    impl Confirmation for Answer {
        fn confirm(&self, _: &str) -> bool {
            self.0
        }
    }

    fn use_case(profile: &str) -> (TuneThermalProfile, Machine) {
        let machine = Machine(Rc::new(RefCell::new(profile.to_owned())));
        (TuneThermalProfile::new(Box::new(machine.clone()), Box::new(machine.clone())), machine)
    }

    #[test]
    fn switches_to_performance_when_confirmed_and_measures_again() {
        let (tune, machine) = use_case("balanced");
        let outcome = tune.execute(&Answer(true)).unwrap();
        assert_eq!(*machine.0.borrow(), PERFORMANCE);
        let ThermalOutcome::Switched { before, after } = outcome else { panic!("expected a switch") };
        assert!(before.needs_performance_profile());
        assert_eq!(after.peak_celsius, 72);
    }

    #[test]
    fn keeps_the_profile_when_declined() {
        let (tune, machine) = use_case("balanced");
        assert!(matches!(tune.execute(&Answer(false)).unwrap(), ThermalOutcome::Declined(_)));
        assert_eq!(*machine.0.borrow(), "balanced");
    }

    #[test]
    fn does_not_ask_when_already_in_performance() {
        let (tune, _) = use_case(PERFORMANCE);
        assert!(matches!(tune.execute(&Answer(true)).unwrap(), ThermalOutcome::NothingToDo(_)));
    }
}
