---
packages:
  "cargo:inari": minor
---

### Add the `inari` command and protected local administration

`inari status` shows whether the Rust Agent is ready, with its version and its
boot identity. `inari status --watch` follows it across restarts. The installed
Agent answers only an administrator, so run the command from an elevated
terminal.

The Windows package does not contain the Rust Agent yet. `inari serve --private
<name>` runs one for your own account.
