# Dialogue speed example

This TypeScript mod adds a `Dialogue` tab to the LTSDK debug window (`F10`).
Use the slider to change the timer multiplier at runtime:

- `1x`: vanilla speed
- `2x`: twice as fast
- `0x`: instant mode from the legacy Fast Dialogue CT

The slider calls `dialogue.speed(...)` dynamically; it does not reload the mod or reinstall
the patches for each value.
