---
status: accepted
---

# Admit the CLI by elevation, for one connection

[ADR-0044](0044-register-local-administrator-keys-through-the-os.md) left the
CLI without an admission rule, because the CLI shares its executable and its
package with the Agent service. This record adds the rule.

**The operating system admits the CLI before the Agent reads a byte.** On
Windows, the pipe DACL grants access to the `InariAgent` service SID and to
`BUILTIN\Administrators`, and to nobody else. A token that is not elevated
holds the Administrators SID as deny-only, so an administrator must run
`inari` from an elevated terminal. On Unix, the socket sits in a directory
that only the Agent account and root can enter.

**One Key Registration admits one connection.** `inari` makes a transport key
in memory for each run. The Agent admits a registered key once, within ten
seconds, and then forgets it. A reconnect registers again.

The baseline kept the CLI key in the OS secret store. That is unsafe with this
rule. Windows Credential Manager gives a stored secret to every process of the
same user, elevated or not. A program without elevation could read the key and
act as an Agent Administrator. A key that never leaves the elevated process
cannot be read that way. The Agent also has no list of administrator keys to
store, rotate, or revoke.

The client proves the Agent in the other direction. It reads the owner of the
pipe before it sends its key, and it stops unless the owner is the `InariAgent`
service SID. Only an administrator can give a pipe that owner. The client opens
the pipe with `SECURITY_IDENTIFICATION`, so a false server can read the
identity of the caller but cannot act with it.

Device Center does not run elevated, so this rule does not admit it. It gets
its own entry in the same DACL, by package identity, in the stage that moves it
to the administrative protocol. That stage also decides whether Device Center
keeps a stored key or registers for each connection.

The rejected alternatives were a binary-path check and a package-identity
check, which cannot tell the CLI from the service, and a secret file for
administrators, which adds a credential that can leak.
