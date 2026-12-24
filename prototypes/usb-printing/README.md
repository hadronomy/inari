# USB printing probe

A temporary program for the
[hardware test](https://github.com/hadronomy/inari/blob/main/docs/connectivity/security.md#prove-this-first).
It answers whether the Agent can print over USB without a driver. Delete this
branch when the answers are in the security model.

It sends the two existing test receipts, INARI and MIZONA, with the same bytes
that the Python Agent sends today.

## Run it

You need the Agent Host, an administrator, someone at the printer, paper for five
receipts, and about 10 minutes in which no till prints.

1. Copy `usb-printing-probe.exe` and `Test-UsbPrinting.ps1` to one folder.
2. Run `.\Test-UsbPrinting.ps1` in PowerShell as an administrator. Add `-ListOnly` to
   check the setup without printing.
3. Follow the steps on the screen. The script writes a report beside itself.

## Build it on a Mac

```sh
cargo-zigbuild zigbuild --release --target x86_64-pc-windows-gnu
```
