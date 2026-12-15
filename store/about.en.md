## What's inside your handheld

HW Info shows what the handheld tells the system about itself, page by page:

- **System**: the board model and its device-tree name, the chip, SARADC readings, the Gizlet OS, Debian and kernel versions.
- **CPU & memory**: each core type, the clock right now, its range and the hardware limit, the clock steps, memory and temperatures, updated every second. A board whose clock is capped below what the chip allows shows it here.
- **GPU & screen**: the OpenGL ES driver (Panfrost or a vendor driver), its version and limits, the GPU clock, Vulkan devices, the screen's resolution and refresh rate and the backlight.
- **Controls**: every button, both sticks, the triggers and the volume, power and FN keys light up as you press them. Press A for a test where no button does anything else, and Y to try the rumble motor.
- **Storage & more**: the eMMC and TF cards with their free space, the battery and charger, sound cards, and the Wi-Fi and Bluetooth chips by ID.

## Share a report

Press **X** to save the full report as JSON and as a short text, ready to paste into a bug report or a forum post. The files go to the **Gizlet HW Info** folder in your home folder, which Gizlet for macOS and Windows can copy to your computer.

Reports never contain MAC or IP addresses, Wi-Fi names, serial numbers or memory-card IDs.

## Tips

- Something reading N/A means the system does not let apps read it on this handheld.
- Stick values far from 0 while you are not touching the stick show drift.
- Press **Select** to switch between Chinese and English.

## Credits

Built with [raylib](https://www.raylib.com/), [rayui](https://github.com/gizlet/rayui) and [gizlet-device-input](https://github.com/gizlet/device-input). Source: [github.com/gizlet/hw-info](https://github.com/gizlet/hw-info) (MIT).
