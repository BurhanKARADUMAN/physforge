# PhysForge WebSerial DAQ Protocol Specification

Copyright 2026 Burhan Karaduman (Apache-2.0)

## 1. Transport Parameters
- **Interface:** USB CDC / UART via browser WebSerial API (Chrome / Edge).
- **Recommended Baud Rates:** `115200` (up to ~2 kS/s dual-channel ASCII), `921600` (up to ~15 kS/s dual-channel ASCII).
- **Framing:** 8N1 (8 data bits, no parity, 1 stop bit), UTF-8 ASCII lines terminated by `\n` (`\r\n` tolerated).

## 2. Line Format & Channel Order
- **Dual-channel line:** `<ch1_float>,<ch2_float>\n` (comma, semicolon, or whitespace delimiter).
- **Single-channel line:** `<ch1_float>\n` (Channel 2 defaults to `0.0`).
- **Units:** Physical Volts (recommended) or calibrated engineering units; PhysForge DSP preserves input units.

## 3. Timing & Sampling Rate Separation
- **Hardware Clock Authority:** The FFT frequency axis (`df = f_s / N`), Biquad filter cutoffs, and cross-correlation lag (`ms`) use the user-specified hardware sampling rate `f_s`.
- **Browser Display Rate ≠ Hardware Sampling Rate:** Browser rendering runs at `requestAnimationFrame` (~60 Hz) and reads buffered serial chunks asynchronously. Microcontrollers **must** pace ADC conversions with a hardware timer (see `firmware/stm32_uart_daq_example.c`), not `delay()` loops or host polling.

## 4. Error Handling & Reconnection
- Malformed lines or non-finite values (`NaN`, `Inf`) are silently dropped without corrupting the ring buffer.
- Optional sequence-number checking (e.g., `<seq>,<ch1>,<ch2>`) can be used in custom firmware to detect UART buffer overruns.
- Disconnecting closes the `ReadableStreamDefaultReader` and releases the `SerialPort` lock cleanly before re-opening.
