use crate::shared::Assessment;

pub trait Assessable {
    fn assess(&self) -> Assessment;
}
