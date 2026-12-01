use domain::policy::PolicyContext;

pub trait PolicyContextSource {
    fn context(&self) -> PolicyContext;
}
