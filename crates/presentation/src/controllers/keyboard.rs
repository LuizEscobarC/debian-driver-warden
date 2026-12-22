use domain::keyboard::RgbColor;
use infrastructure::privileges::Privileges;

use crate::composition;

pub fn run(color: RgbColor, args: &[String]) -> i32 {
    let privileges = Privileges;
    if !privileges.is_root() {
        eprintln!("keyboard: could not get root: {}", privileges.reexecute_as_root(args));
        return 1;
    }
    match composition::set_keyboard_color().execute(color) {
        Ok(backlight) => {
            println!("✅ Keyboard backlight set, {}", backlight.summary());
            0
        }
        Err(error) => {
            eprintln!("keyboard: {error}");
            1
        }
    }
}
