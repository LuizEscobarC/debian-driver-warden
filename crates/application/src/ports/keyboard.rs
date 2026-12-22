use domain::keyboard::RgbColor;

use crate::OperationalError;

pub trait KeyboardLighting {
    fn persist(&self, color: RgbColor) -> Result<(), OperationalError>;
}
