# SigmaOS-ipcrm

ipcrm — remove System V and POSIX IPC objects (util-linux port)

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-ipcrm`
- **Depends on:** none declared

## Overview

`ipcrm` — remove System V and POSIX IPC objects. Faithful Rust
port of the util-linux `ipcrm(8)` tool (2.41.3), verified
byte-identical against the system oracle (stdout, stderr, exit
codes) using real kernel IPC fixtures.

## Features

- `ipcrm -m <id>` / `-M <key>` — remove SysV shared memory by id or
  key; `-q`/`-Q` message queues; `-s`/`-S` semaphore arrays
- `--posix-shmem <name>` / `--posix-mqueue <name>` /
  `--posix-semaphore <name>` — remove POSIX objects by name
- `-a`, `--all[=shm|pshm|msg|pmsg|sem|psem]` — bulk removal, all
  categories or one; `-v/--verbose` prints each `removing ...` line
- Deprecated form `ipcrm shm|msg|sem <id>...` (pre-getopt `argv[1]`
  dispatch, `resource(s) deleted` output)
- Removals execute inline during option parsing; `-a` runs after
  the option loop, before the leftover-operand error — matching C
- Permuting `getopt_long("q:m:s:Q:M:S:a::vhV")` replica:
  abbreviations, ambiguity lists, optional `-a` arg, canonical-name
  diagnostics, `POSIXLY_CORRECT`
- `key_to_id` base-0 `strtoul` → `key_t` truncation; id arguments
  truncate into C `int` (`4294967297` → id 1)
- `remove_all` uses `SHM_INFO`/`SHM_STAT`-style index scans plus
  ported `posix_ipc_*_get_info` dirent scanners (`/dev/shm`,
  `/dev/mqueue`)
- Byte-oriented diagnostics: non-UTF8 argv prints raw bytes; every
  exit path flushes stdout like C `close_stdout_atexit`
  (`/dev/full` → `write error`)

## Usage

```sh
sigmaos-ipcrm -m 163840          # remove shm id
sigmaos-ipcrm -M 0x400           # remove shm by key (hex ok)
sigmaos-ipcrm --posix-shmem /app_buf
sigmaos-ipcrm -a                 # remove everything
sigmaos-ipcrm --all=msg -v       # remove all message queues, verbose
sigmaos-ipcrm shm 163840 163841  # deprecated form
```

## Verification

- 110 differential cases + ~100 edge invocations — all
  byte-identical to `ipcrm` (util-linux 2.41.3-3ubuntu2.4):
  stdout, stderr, rc — with fresh SysV/POSIX fixtures per run and
  post-state verification
- `/dev/full` write-error parity on every exit path;
  non-UTF8 argv; argv[0] variants; `POSIXLY_CORRECT`
- `cargo test`: 13 integration tests green (real IPC lifecycle)
- `cargo clippy -- -D warnings` and `cargo fmt --check` clean

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-ipcrm)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
