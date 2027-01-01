# Security

A library holds files that other people wrote. It is a security bug if one of them makes
Repertoire do any of the following:

- write, create, rename or delete anything
- read outside the library, through a link or a crafted path
- panic, hang or go past the input limits set for the call

[The input limits](docs/INSPECTION.md#consistency-and-cost) bound the bytes that are read.
Parser memory comes on top of them. Another process that swaps folders during a scan is
outside what the directory adapter can prevent. The [inspection rules](docs/INSPECTION.md#discovery)
say what to use in that case.

Use **Security → Report a vulnerability** on GitHub to report a problem privately. If the
button is unavailable, follow
[Tonewright's reporting instructions](https://github.com/tonewright/.github/blob/main/SECURITY.md).

Include the version, the platform and a small library you made yourself that shows the
problem. Remove private names, paths and credentials. Fixes are made on the latest
commit of `main`.
