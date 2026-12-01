use domain::diagnostics::Assessable;

pub trait Source {
    type Fact: Assessable;

    fn collect(&self) -> Self::Fact;
}
