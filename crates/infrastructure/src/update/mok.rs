use std::fs::File;
use std::io::Read;

use application::OperationalError;
use application::ports::MokEnroller;
use domain::update::KeyEnrollment;

use crate::files;
use crate::process::Process;

const DKMS_PUBLIC_KEY: &str = "/var/lib/dkms/mok.pub";
const PASSWORD_LENGTH: usize = 8;

#[derive(Debug, Default)]
pub struct MokutilEnroller {
    process: Process,
}

impl MokutilEnroller {
    fn one_time_password() -> Result<String, OperationalError> {
        let mut bytes = [0u8; 64];
        File::open("/dev/urandom")
            .and_then(|mut random| random.read_exact(&mut bytes))
            .map_err(|e| OperationalError::new(format!("/dev/urandom: {e}")))?;
        Ok(bytes
            .iter()
            .filter(|b| **b < 250)
            .map(|b| char::from(b'0' + b % 10))
            .take(PASSWORD_LENGTH)
            .collect())
    }
}

impl MokEnroller for MokutilEnroller {
    fn enroll_dkms_key(&self) -> Result<KeyEnrollment, OperationalError> {
        if !files::exists(DKMS_PUBLIC_KEY) {
            return Ok(KeyEnrollment::NoKey);
        }
        let test = self.process.run("mokutil", &["--test-key", DKMS_PUBLIC_KEY]);
        if test.is_some_and(|o| o.stdout.contains("already enrolled")) {
            return Ok(KeyEnrollment::AlreadyEnrolled);
        }
        let password = Self::one_time_password()?;
        self.process
            .run_with_input("mokutil", &["--import", DKMS_PUBLIC_KEY], &format!("{password}\n{password}\n"))
            .map_err(OperationalError::new)?;
        self.process.run("mokutil", &["--timeout", "-1"]);
        Ok(KeyEnrollment::Scheduled { one_time_password: password })
    }
}
