# Security Policy

Gigas has no network code. It reads the folders you choose and moves what you
confirm to the system's bin. It never deletes a file for good. In scope:

- a protected folder, or work that Git has nowhere else, that goes to the bin
- a file or folder name, a bin note, a Git repository, a Steam file or a file of
  Gigas itself that crashes it, hangs it, starts a program or makes it write
  somewhere else
- two different files that Gigas takes for copies of each other
- a file of Gigas in the config or data folder that another user can read

## Supported versions

There is no release yet: report against the `main` branch. Once releases
exist, only the **latest release** receives security fixes. The fix for a
vulnerability is the next release, not a patch to an older one.

## Reporting a vulnerability

Please report vulnerabilities **privately** via
[GitHub Security Advisories](https://github.com/Project-Colony/Gigas/security/advisories/new)
("Report a vulnerability"). Do not open a public issue for exploitable bugs.

Include the version (`gigas --version`) or the commit, the platform, and the
steps or the file that reproduce it. The report stays private until a fix is
out.
