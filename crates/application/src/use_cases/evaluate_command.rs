use std::fmt;

use domain::policy::{Policy, Verdict};

use crate::ports::PolicyContextSource;

pub struct EvaluateCommand {
    policy: Policy,
    context: Box<dyn PolicyContextSource>,
}

impl EvaluateCommand {
    pub fn new(policy: Policy, context: Box<dyn PolicyContextSource>) -> Self {
        Self { policy, context }
    }

    pub fn execute(&self, command: &str) -> Verdict {
        if command.trim().is_empty() {
            return Verdict::Allowed;
        }
        self.policy.judge(command, &self.context.context())
    }
}

impl fmt::Debug for EvaluateCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EvaluateCommand").field("policy", &self.policy).finish()
    }
}
