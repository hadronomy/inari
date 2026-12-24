---
status: accepted
---

# Drive printers directly in safe Rust

A Driver runs inside the Agent process. A USB printer uses the `usbprint.sys`
device that Windows creates for it. A network printer uses TCP. Neither needs a
vendor driver or a print queue.

The SDK turns a receipt image into a raster of one bit for each dot, at the width
that the Device reports. The Agent checks the size and never decodes an image.
Every write has a deadline and can be cancelled. A write that started and did not
finish ends as Outcome Unknown.

Driver Profiles are constants in the signed Agent. A test print shows that a
printer works. No signature, matrix, or certificate approves the hardware.

This supersedes ADR-0019, ADR-0024, ADR-0034, and ADR-0037. Those rules contained
parsers and Drivers that ran in Python and C. It amends ADR-0006, because the SDK
makes the raster; ADR-0018, which loses signed profiles and the Hardware
Certification Matrix; and ADR-0022, which loses the signed Driver manifest. The
Agent still loads no Driver code at runtime.

**Condition:** the
[hardware test](../connectivity/security.md#prove-this-first) passes on the Agent
Host. If LocalService cannot open the device, or if a write cannot be cancelled,
the Driver writes to the print queue from a separate process that the Agent can
kill.

The rejected alternatives were the print queue as the first choice, which needs a
driver, keeps a plain copy on disk, and can block forever; and a sandbox for each
Driver, which protects against code that Inari does not ship.
