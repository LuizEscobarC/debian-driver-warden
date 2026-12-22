use std::fmt;

use domain::keyboard::{KeyboardBacklight, RgbColor};

use crate::OperationalError;
use crate::ports::{KeyboardLighting, Source};

pub struct SetKeyboardColor {
    backlight: Box<dyn Source<Fact = KeyboardBacklight>>,
    lighting: Box<dyn KeyboardLighting>,
}

impl SetKeyboardColor {
    pub fn new(backlight: Box<dyn Source<Fact = KeyboardBacklight>>, lighting: Box<dyn KeyboardLighting>) -> Self {
        Self { backlight, lighting }
    }

    pub fn execute(&self, color: RgbColor) -> Result<KeyboardBacklight, OperationalError> {
        if !self.backlight.collect().is_present() {
            return Err(OperationalError::new("no RGB keyboard zones found on this machine"));
        }
        self.lighting.persist(color)?;
        let after = self.backlight.collect();
        if !after.shows(color) {
            return Err(OperationalError::new(format!("the color was not applied: {}", after.summary())));
        }
        Ok(after)
    }
}

impl fmt::Debug for SetKeyboardColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetKeyboardColor")
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Clone)]
    struct Keyboard {
        zones: Rc<RefCell<Vec<RgbColor>>>,
        obeys: bool,
    }

    impl Source for Keyboard {
        type Fact = KeyboardBacklight;

        fn collect(&self) -> KeyboardBacklight {
            KeyboardBacklight { zones: self.zones.borrow().clone() }
        }
    }

    impl KeyboardLighting for Keyboard {
        fn persist(&self, color: RgbColor) -> Result<(), OperationalError> {
            if self.obeys {
                self.zones.borrow_mut().fill(color.zone_level());
            }
            Ok(())
        }
    }

    fn use_case(zones: usize, obeys: bool) -> SetKeyboardColor {
        let black = RgbColor { red: 0, green: 0, blue: 0 };
        let keyboard = Keyboard { zones: Rc::new(RefCell::new(vec![black; zones])), obeys };
        SetKeyboardColor::new(Box::new(keyboard.clone()), Box::new(keyboard))
    }

    #[test]
    fn applies_the_color_to_every_zone() {
        assert!(use_case(2, true).execute(RgbColor::RED).unwrap().shows(RgbColor::RED));
    }

    #[test]
    fn fails_when_the_zones_do_not_change() {
        assert!(use_case(2, false).execute(RgbColor::RED).is_err());
    }

    #[test]
    fn fails_without_rgb_zones() {
        assert!(use_case(0, true).execute(RgbColor::RED).is_err());
    }
}
