# SigmaOS-ipcrm

`ipcrm` — remove System V and POSIX IPC objects. Faithful Rust port of
the util-linux `ipcrm(8)` tool (2.41.3 `sys-utils/ipcrm.c`), verified
byte-identical against the system oracle — stdout, stderr, and exit
codes — using real kernel IPC fixtures.

## Usage

```sh
sigmaos-ipcrm -m 163840              # remove shm by id
sigmaos-ipcrm -M 0x400               # remove shm by key (hex ok)
sigmaos-ipcrm -q <id> / -Q <key>     # message queues
sigmaos-ipcrm -s <id> / -S <key>     # semaphore arrays
sigmaos-ipcrm --posix-shmem /app_buf # POSIX objects by name
sigmaos-ipcrm --posix-mqueue <name>
sigmaos-ipcrm --posix-semaphore <name>
sigmaos-ipcrm -a                     # remove everything
sigmaos-ipcrm --all=msg -v           # one category, verbose
sigmaos-ipcrm shm 163840 163841      # deprecated pre-getopt form
```

## Options

| Option | Effect |
| --- | --- |
| `-m`/`-M` | Remove SysV shared memory by id / key |
| `-q`/`-Q` | Remove SysV message queue by id / key |
| `-s`/`-S` | Remove SysV semaphore array by id / key |
| `--posix-shmem`, `--posix-mqueue`, `--posix-semaphore` | Remove POSIX objects by name |
| `-a`, `--all[=shm\|pshm\|msg\|pmsg\|sem\|psem]` | Bulk removal, all categories or one |
| `-v`, `--verbose` | Print each `removing ...` line |
| `-h`, `-V` | Help / version |

## Fidelity notes

- Removals execute inline during option parsing; `-a` runs after the
  option loop, before the leftover-operand error — matching the C tool.
- Deprecated form `ipcrm shm|msg|sem <id>...` dispatches on `argv[1]`
  before getopt and prints `resource(s) deleted`.
- `key_to_id` uses base-0 `strtoul` → `key_t` truncation; id arguments
  truncate into C `int` (`4294967297` → id 1).
- `remove_all` uses `SHM_INFO`/`SHM_STAT`-style index scans plus ported
  `posix_ipc_*_get_info` dirent scanners (`/dev/shm`, `/dev/mqueue`).
- Permuting `getopt_long("q:m:s:Q:M:S:a::vhV")` replica: abbreviations,
  ambiguity lists, optional `-a` arg, canonical-name diagnostics,
  `POSIXLY_CORRECT`.
- Byte-oriented diagnostics: non-UTF8 argv prints raw bytes; every exit
  path flushes stdout like C `close_stdout_atexit`.

## Verification

- 110 differential cases + ~100 edge invocations — all byte-identical,
  with fresh SysV/POSIX fixtures per run and post-state verification.
- `/dev/full` write-error parity on every exit path; `cargo test`:
  13 integration tests green; clippy `-D warnings` and
  `cargo fmt --check` clean.

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-ipcrm)
- [Component registry page](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Component-SigmaOS-ipcrm)
- License: GPL-3.0-or-later
