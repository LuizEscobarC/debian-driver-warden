# 2026-12-01 — Fans "not working": thermal profile

## Symptom

The user reported that the fans were not active while the CPU ran hot.

## Diagnosis

- The fans **were** spinning: `dell_smm` reported ~1,450–1,900 RPM on the CPU fan (max 3,700) and ~1,750–2,150 RPM
  on the GPU fan (max 4,000), `pwm` fixed at 128. At that speed they are nearly silent.
- They did **not ramp up** with temperature: in the `balanced` platform profile the package reached 93–100°C
  (thermal limit) while the fans stayed around 50%.
- Load at the time: Discord using ~90% of a core, and the NVIDIA GPU awake (P5) because the HDMI monitor is
  driven by it; on the G15 the CPU and GPU share the cooling system.
- `dell_smm` exposes `pwm1/pwm2` but no `pwm*_enable`: manual fan control is not available. The embedded controller
  follows the ACPI platform profile, offered by `alienware-wmi`: `cool quiet balanced performance`.
- A 20-second test with `performance`: fans rose to ~2,400/2,700 RPM and the CPU settled at 68–72°C.

## Feature

`governance thermal` samples temperature and fans for ~10 s. When the CPU peaks at ≥ 90°C, every fan stays below
75% of its maximum and a `performance` profile exists, it asks before running `powerprofilesctl set performance`,
then samples again and prints before/after. `governance analyze` reports the same condition under `Cooling`, and
the `/analyze` skill asks the user before switching.

The first threshold (50%) was too low: on this laptop the fans sat at 52–66% while the CPU was at 99–100°C, so the
rule did not fire. It was raised to 75%, with a unit test using the readings from this machine.

## Result

Applied with the user's consent (`governance thermal --yes`):

| | Profile | Peak | Fan load |
|---|---|---|---|
| Before | `balanced` | 99°C | 66% of max |
| After | `performance` | 102°C (heat left over from a build) | 92% of max |

Follow-up a minute later, under Chrome + Wine + Discord load: fans at ~2,800/3,050 RPM (≈ 76%) and the CPU at
85–88°C, against 93–100°C with the fans near 50% before. Brief 100–102°C peaks remain: they are turbo bursts of the
i7-13650HX, which is designed to touch its thermal limit and back off. If sustained temperatures stay high at idle,
the next steps are cleaning the fans and renewing the thermal paste.

Revert at any time with `governance thermal --set balanced`.
