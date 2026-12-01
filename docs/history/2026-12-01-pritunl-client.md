# 2026-12-01 — Pritunl VPN client

## Actions

1. Downloaded the Pritunl repository key and verified its primary fingerprint before installing it:
   `7568D9BB55FF9E5287D586017AE645C0CF8E292A` ("Pritunl <contact@pritunl.com>").
2. Installed the dearmored key at `/usr/share/keyrings/pritunl.gpg` (mode 0644).
3. Added `/etc/apt/sources.list.d/pritunl.list`:
   `deb [signed-by=/usr/share/keyrings/pritunl.gpg] https://repo.pritunl.com/stable/apt trixie main`
4. Installed `pritunl-client-electron` 1.4.4823.50 (the user ran the final `apt install` in parallel).

## Result

`pritunl-client.service` active and enabled. The client is in the GNOME application menu, where the company
VPN profile is imported. Updates arrive through `apt` together with the rest of the system.

## Notes

- A profile-based (`.env`) approach was started and discarded at the user's request; nothing of it remains.
- Any future third-party repository follows the same pattern: pin and verify the key fingerprint, use
  `signed-by`, never pipe a remote script into a shell.
