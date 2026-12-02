#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContributionBrief {
    area: String,
    problem: String,
    facts: Vec<String>,
}

impl ContributionBrief {
    pub fn new(area: impl Into<String>, problem: impl Into<String>, facts: Vec<String>) -> Self {
        Self { area: area.into(), problem: problem.into(), facts }
    }

    pub fn render(&self) -> String {
        let facts: String = self.facts.iter().map(|fact| format!("- {fact}\n")).collect();
        format!(
            "The debian-driver-warden harness met a case its rules do not cover.\n\n\
             Area: {}\nProblem: {}\n\nFacts collected on this machine:\n{facts}\n\
             Do this, in order:\n\
             1. Diagnose the case from the facts and the repository (read CLAUDE.md and docs/ first).\n\
             2. Tell the user what you recommend and why. Never change the system without the user's confirmation.\n\
             3. Contribute the missing knowledge to the repository so the next machine is covered:\n\
             \x20  - create a branch named unknown-case/<short-topic>;\n\
             \x20  - add or extend the domain rule that decides this case, with unit tests;\n\
             \x20  - record the case in docs/history/ without serial numbers, hostnames or e-mails;\n\
             \x20  - run cargo build --release and cargo test --workspace until both are clean;\n\
             \x20  - commit in English with no attribution trailers, push the branch and open a pull request.\n\
             Never push to main and never rewrite history.\n",
            self.area, self.problem
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_carries_the_facts_and_asks_for_a_contribution() {
        let brief = ContributionBrief::new("NVIDIA driver", "unknown branch", vec!["GPU: GTX 660".into()]).render();
        assert!(brief.contains("Area: NVIDIA driver"));
        assert!(brief.contains("- GPU: GTX 660"));
        assert!(brief.contains("open a pull request"));
        assert!(brief.contains("Never push to main"));
    }
}
