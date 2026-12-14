# Flux BLE Sniffer

**KTYLabs | Rust firmware | Version 0.1.10 (experimental)**

Flux BLE Sniffer is a Bluetooth Low Energy (BLE) advertising-channel capture firmware designed for investigating nearby BLE devices, inspecting legacy advertising packets, and detecting connection requests. It provides a USB CDC serial interface for controlling capture and collecting diagnostic information using a serial terminal such as [Serial Flux](https://ktylabs.com/).

The firmware is written entirely in Rust, without C code or external Rust crates. Version 0.1.10 introduces interrupt-driven radio reception and buffered packet processing to reduce the impact of USB communication on capture performance.

> **Development status:** Experimental. Compilation and hardware validation of version 0.1.10 are pending. This is an advertising-channel sniffer, not a full BLE connection or encryption decoder.

## Features

- Capture legacy BLE advertising packets on channels 37, 38 and 39.
- Select a fixed channel or automatically cycle through advertising channels.
- Configure channel dwell time and advertisement hold time.
- Filter packets by Bluetooth device address.
- Display raw hexadecimal packet data with optional PDU and address decoding.
- Detect matching legacy CONNECT_IND packets and report connection parameters.
- Timestamp packets in microseconds at the radio packet-end event.
- Buffer incoming radio packets in a 256-entry ring buffer.
- Monitor packet statistics, queue utilization and overflow conditions.
- Control capture through a USB CDC serial connection.

## Hardware and software

The project targets the nRF52840 BLE radio platform. Use a compatible board with the appropriate UF2 bootloader and USB connection. Board-specific compatibility should be verified before flashing.

For development, use the Rust toolchain configured for the project, Windows for the supplied batch build script, and Python if required by the UF2 conversion workflow. A USB CDC-capable serial terminal is required to issue commands and collect reports.

### Development and testing hardware

The firmware was developed and tested using a **Pro Micro nRF52840** development board, an inexpensive and readily available option that can be found on [Amazon](https://www.amazon.com/s?k=Pro+Micro+nRF52840). Select a board with a compatible UF2 bootloader.

The development test setup was used to sniff BLE advertising traffic and investigate connection activity between a **Phomemo D520BT thermal label printer** and an **Android phone**. The Pro Micro board connects to the host PC over USB CDC, allowing capture commands and packet reports to be exchanged through Serial Flux.

This setup was used during project development; full validation of the experimental v0.1.10 revision remains pending. The firmware does not capture complete established BLE connections or decode encrypted printer data.

## Project structure

```text
Flux_BLE_Sniffer/
├── .cargo/          # Cargo target and build configuration
├── src/             # Rust firmware source
├── Cargo.toml       # Project manifest
├── Cargo.lock       # Dependency lock file
├── build.bat        # Windows build script
├── link.x           # Linker script
├── make_uf2.py      # UF2 conversion utility
├── README.md        # Project documentation
└── .gitignore       # Generated-file exclusions
```

The `target/` directory, `firmware.bin` and generated UF2 images are build artifacts and should not normally be committed to the source repository.

## Building and flashing

From a Windows command prompt in the project directory, run:

```bat
build.bat
```

Use the existing build configuration and inspect the script output for errors. The expected versioned firmware image is `Flux_BLE_Sniffer_0.1.10.uf2`, generated in `%USERPROFILE%\Downloads`. The build console remains open until the user presses a key, whether the build succeeds or fails.

For a compatible UF2-enabled board:

1. Enter the board's UF2 bootloader using its documented procedure.
2. Copy the generated UF2 image to the bootloader drive.
3. Allow the board to restart and enumerate as a USB CDC serial device.
4. Open the corresponding COM port in your serial terminal.
5. Send `ping`, `version` and `info` to verify communication.

Keep the previous 0.1.9 UF2 image available for rollback. The exact bootloader procedure depends on the board.

## Command reference

Commands are shown as literal text to send through the serial interface. Values in angle brackets are placeholders.

| Command | Description |
| --- | --- |
| `ping` | Check firmware communication. |
| `version` | Report firmware version. |
| `info` | Report firmware information. |
| `scan:1` / `scan:0` | Start or stop scanning. |
| `channel:37` | Select advertising channel 37. |
| `channel:38` | Select advertising channel 38. |
| `channel:39` | Select advertising channel 39. |
| `channel:auto` | Cycle through advertising channels. |
| `dwell:<ms>` | Set channel dwell time: 1–1000 ms; default 20 ms. |
| `hold:<ms>` | Set matching advertisement hold time: 0–100 ms; default 5 ms. |
| `filter:09:AE:22:E2:F3:2C` | Set an example Bluetooth address filter. |
| `filter:off` | Disable address filtering. |
| `filter:?` | Query the current filter. |
| `decode:1` / `decode:0` | Enable or disable PDU and address decoding. |
| `follow:1` / `follow:0` | Enable or disable matching connection-request detection. |
| `stats` | Report capture statistics. |
| `stats:types` | Report PDU header type counters (0–15). |
| `stats:radio` | Report radio queue and reception diagnostics. |
| `stats:reset` | Reset statistics while scanning is stopped. |

Address filtering, decoding and connection-request detection are disabled by default.

## Quick start

### Basic advertising capture

Send each command separately:

```text
ping
version
scan:0
filter:off
decode:1
follow:0
channel:37
stats:reset
scan:1
```

Observe incoming reports, then send `scan:0`. Allow pending reports to drain before requesting `stats`, `stats:types` and `stats:radio`. Repeat on channels 38 and 39, then test automatic channel selection.

### Capture traffic associated with a specific device

Replace the example address with the address of your test device:

```text
scan:0
filter:09:AE:22:E2:F3:2C
decode:1
follow:1
channel:auto
dwell:20
hold:5
stats:reset
scan:1
```

Initiate a BLE connection between your test device and its client, such as a phone connecting to a BLE printer. Stop scanning, allow queued reports to drain, and inspect the statistics.

The address filter supports legacy advertising addresses, including either address in directed advertising, scan requests and connection requests. Extended advertising address filtering is not implemented.

### Connection-request detection

With `follow:1`, a matching CONNECT_IND report includes the access address, CRC initialization value, connection interval (in 1.25 ms units), hop value and raw PDU. Despite the command name, this mode does not follow subsequent data-channel traffic.

## Firmware architecture

```text
BLE RADIO / EasyDMA
        |
        +-- RADIO END --> PPI --> TIMER2 timestamp capture
        |
        v
RADIO DISABLED interrupt (IRQ 1)
        |
        +-- Copy packet into ring buffer
        +-- Rearm radio reception
        |
        v
256-entry SPSC ring buffer
        |
        v
Packet validation / filtering / decoding / statistics
        |
        v
USB CDC reports --> Host serial terminal
```

Version 0.1.10 separates radio reception from USB report processing. The RADIO DISABLED interrupt copies the EasyDMA packet into a single-producer/single-consumer (SPSC) ring and rearms reception independently of USB processing.

PPI channel 0 captures TIMER2 CC1 at RADIO END. Timestamps represent packet-end time in microseconds and wrap at 32 bits (approximately 71.6 minutes).

CDC bulk IN starts EasyDMA without waiting inside `send()`. USB control and OUT DMA remain synchronous, with radio interrupts enabled. USB DMA operations are serialized.

The hardware MAXLEN remains 255 bytes; software accepts legacy payloads up to 37 bytes, including the 34-byte CONNECT_IND payload.

## Statistics and diagnostics

### Capture statistics (`stats`)

| Counter | Meaning |
| --- | --- |
| `good` / `bad` | Valid and invalid dequeued packets, before address filtering. |
| `matched` | Good packets matching the filter. |
| `filtered` | Good packets excluded by the filter. |
| `dropped` | Matching reports that could not be queued. |
| `connections` | Matching legacy connection requests. |
| `all_connections` | Valid legacy connection requests before filtering. |

### PDU statistics (`stats:types`)

Reports header type counters 0–15 for dequeued packets before filtering. Invalid packet headers must not be treated as reliable evidence of a particular PDU type.

### Radio diagnostics (`stats:radio`)

| Counter | Meaning |
| --- | --- |
| `queue_peak` | Peak raw-packet ring occupancy. |
| `overflow` | Raw packets lost because the ring was full. |
| `rearm` | Radio rearm counter. |
| `bad_type5` | Untrusted header nibble 5 in CRC- or length-failed packets. |
| `length_gt37` | Diagnostic counter for payload lengths greater than 37 bytes. |
| `pending` | Raw packets awaiting processing. |

Ring overflow is distinct from report drops. A zero overflow count does not establish lossless RF capture. Stop scanning and allow queued reports to drain before comparing counters or resetting statistics.

## Known limitations

- A single radio cannot monitor all three advertising channels simultaneously.
- Connection requests may be missed during channel switching or radio rearming.
- No BLE data-channel hopping or established-connection tracking.
- No encrypted BLE traffic decoding.
- No extended advertising address filtering.
- Automatic hold is applied when a matching advertisement is dequeued; queue latency may delay the hold.
- USB throughput and queue capacity can limit capture performance.
- Compilation and hardware testing of the experimental revision remain pending.

## Validation checklist

- [ ] Build successfully using `build.bat`.
- [ ] Flash the UF2 image and verify USB CDC enumeration.
- [ ] Verify `ping`, `version` and `info`.
- [ ] Test scan start and stop on each fixed advertising channel.
- [ ] Verify raw and decoded reports and address filtering.
- [ ] Verify `stats`, `stats:types`, `stats:radio` and stopped-scan reset.
- [ ] Test automatic channel cycling, dwell and hold settings.
- [ ] Attempt matching connection-request detection.
- [ ] Evaluate queue peak, overflow and report drops under sustained traffic.

## Version history

### 0.1.10 — Experimental interrupt-driven capture

- Added RADIO DISABLED interrupt-driven reception and a 256-entry packet ring.
- Added hardware packet-end timestamps using PPI and TIMER2.
- Changed CDC bulk IN to start DMA without blocking in `send()`.
- Added `stats:radio` diagnostics and separate raw-packet overflow accounting.
- Moved automatic advertisement hold handling to dequeued packet processing.

### 0.1.9 — Capture controls and diagnostics

- Added configurable channel dwell and advertisement hold times.
- Added PDU type statistics and unfiltered valid connection-request counting.
- Rearmed radio reception before report formatting, retaining READY_START/END_DISABLE shortcuts and EasyDMA.

## License

No license terms were specified in the supplied project documentation. Consult the repository owner before redistributing or reusing the source code.

---

**KTYLabs** — [ktylabs.com](https://ktylabs.com/)
