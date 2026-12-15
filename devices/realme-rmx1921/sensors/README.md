# realme XT sensors (ADSP Sensor Core)

The sensors are driven by the ADSP, not by Linux drivers. `hexagonrpcd`
(service `cheip-sensors`) serves the DSP its files from
`/usr/share/qcom/sdm670/realme/rmx1921/`:

| Folder | From the phone's Android partitions |
|---|---|
| `sensors/config/` | vendor `/etc/sensors/config/` |
| `sensors/sns_reg.conf` | vendor `/etc/sensors/sns_reg_config` |
| `sensors/registry/` | persist `/sensors/registry/registry/` |
| `dsp/adsp/` | dsp partition `/adsp/` |
| `oppo_display/panel_id` | none (test value `00 00 00`) |

These are Qualcomm/OPPO files: copy them from your own phone, never into this
repository. Then `libssc` and `iio-sensor-proxy` read the sensors over QRTR.

## State (15/12/2026)

| Sensor | Chip, DSP bus | Works |
|---|---|---|
| Accelerometer | bmi160 / lsm6ds3c, SPI bus 2 | yes (auto-rotate through iio-sensor-proxy) |
| Magnetometer | mmc5603nj, I2C bus 1 | yes |
| Light + proximity | stk2x2x (Android's `oppo_devinfo.ps/als`), I2C bus 1, 0x57, IRQ GPIO 120 | **no**: "No 'proximity' sensor available" |

`hexagonrpcd-oppo-paths.patch` (on hexagonrpcd 0.4.0): OPPO's sensor drivers
read `/proc/oppoVersion/*` (prjName 19651, from the `oppo-project` module) and
`/sys/kernel/oppo_display/panel_id`; plain hexagonrpcd serves neither.

Ruled out for light and proximity: the I2C bus (the magnetometer on it
works), power (same `/pmic/client/sensor_vdd` rail as the accelerometer), GPIO
120 (unclaimed by Linux, same as the working 118), the OPPO files above.
Left: the DSP writes its registry (`oppo_devinfo.*`, `sns_reg_config`,
calibration) and hexagonrpcd refuses every write; the real panel_id value.
Without the DSP's own log this is guesswork. Note: the DSP only probes the
sensors once per boot; restarting hexagonrpcd alone does not retry.
