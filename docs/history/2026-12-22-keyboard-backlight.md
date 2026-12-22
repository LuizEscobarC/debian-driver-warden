# Keyboard backlight dark on the Dell G15 5530

**Symptom:** the keyboard would not light up in red.

**Cause:** both RGB zones of `alienware-wmi` were set to black (`red: 0, green: 0, blue: 0`). Raising the
brightness alone changes nothing.

**Driver range:** each zone keeps 4 bits per channel, so writing `ff0000` reads back as `red: 15`. Colors are
scaled to that range before writing and comparing.

**Fix:** `governance keyboard [--color RRGGBB]` writes `/etc/udev/rules.d/90-governance-keyboard.rules`, which
sets the zones whenever the `alienware::global_brightness` LED appears, then triggers that rule and reads the
zones back.

**Detection:** `/analyze` warns when every zone is black.

**Undo:** remove the rule file and run `sudo udevadm control --reload`.
