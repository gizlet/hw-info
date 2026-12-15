# HW Info · 硬件检测

A hardware inspector for Gizlet OS handhelds: the board, chip, clocks, GPU driver, screen, controls, storage, battery and wireless chips, with a controller test and a report you can share.

**Runs on Gizlet OS handhelds only** (`aarch64-unknown-linux-gnu`). It reads the handheld's own `/proc` and `/sys` and its OpenGL ES driver, so there is no browser, macOS or Windows package. The desktop build exists for development and screenshots and reads a copy of an R36MAX2's files from `fixtures/r36max2`.

## Pages

| Page | Shows | From |
| --- | --- | --- |
| System | Model, device-tree compatible strings, SoC, SARADC readings, Gizlet OS and Debian versions, kernel, glibc, uptime, boot arguments | `/proc/device-tree`, `/sys/bus/iio`, `/run/gizlet-launcher-release`, `/etc/os-release`, `/proc/cmdline` |
| CPU & memory | Cores and their type, current, lowest and highest clock and the hardware limit, governor, clock steps, memory, load, temperatures (every second) | `/proc/cpuinfo`, `cpufreq`, `/proc/meminfo`, `thermal_zone*` |
| GPU & screen | OpenGL ES vendor, renderer, version, GLSL, texture and MSAA limits, ETC2 and ASTC, GPU clock and steps, Vulkan devices, display connectors, resolution, refresh rate, backlight | The app's GL context, `devfreq`, `libvulkan.so.1`, `/sys/class/drm`, `/sys/class/backlight` |
| Controls | Every Gizlet button, both sticks with their raw values, triggers, volume, power and FN keys lighting up live; input devices with their IDs; a rumble test | gizlet-device-input, `/sys/class/input` |
| Storage & more | eMMC and TF cards with size and maker ID, free space, battery and charger, sound cards, USB and SDIO chips by ID with known Wi-Fi and Bluetooth chip names, network interfaces | `/sys/block`, `/proc/mounts`, `/sys/class/power_supply`, `/proc/asound`, `/sys/bus/usb`, `/sys/bus/sdio`, `/sys/class/net` |

Anything an app cannot read shows N/A. hw-info never reads MAC or IP addresses, Wi-Fi names, serial numbers, SD card IDs (`cid`) or the host name, and drops boot arguments that name a serial number or a partition UUID.

The Vulkan probe runs in a child process forked before the window opens, so a driver that crashes or hangs while listing devices only costs that line of the page.

## Controls

| Gizlet button | Default keys | Does |
| --- | --- | --- |
| L1 / R1 | Q / E | Previous / next page |
| D-pad ↑ ↓ | Arrows, W S | Scroll |
| A | Space, Enter, K | On Controls: start the button test, where every button only lights up; hold START for 1.5 s to leave |
| Y | U | On Controls: rumble for half a second |
| X | I | Save a report |
| Select | O | Chinese / English |
| B | Backspace, J | Quit |

## Reports

X writes `hw-report-<board>-<date>-<time>.json` (`schema: 1`) and a `.txt` summary for pasting into an issue to `$GIZLET_SAVE_DIR/reports/` and to `~/Gizlet HW Info/` in the profile's home folder, which Gizlet for macOS and Windows reach from their TF card and handheld pages.

Over SSH or a terminal:

```sh
hw-info --summary              # the text report
hw-info --export report.json   # report.json and report.txt
```

These run without a window, so the OpenGL details and the screen size are left out.

## Development

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Desktop build reading `fixtures/r36max2` (set `HW_INFO_ROOT` to read another copy) |
| `./scripts/dev.sh test` | Parses the fixture, checks the report leaks no private data, exports, input mapping |
| `./scripts/dev.sh package` | The Gizlet OS package in `dist/`; needs zig 0.17.1 and `GIZLET_RAYLIB_LIB` pointing at Runtime 1's `libraylib.so` (`bazel build --config=r36s //runtime:raylib` in gizlet/os) |
| `./scripts/dev.sh shots` | Store screenshots, cover and icon from the fixture, in hidden windows |

`scripts/package.sh` needs Python 3.11 or newer (`PYTHON` overrides `python3`). CI (`.github/workflows/store-ci.yml`) tests, packages and publishes through the Gizlet Store channels.

## License

MIT. The package also carries the licenses of rayui and its fonts, and of gizlet-device-input.
