# AGENTS.md — SigmaOS-ipcrm

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `main.rs` (`#![forbid(unsafe_code)]`); libc FFI lives in `lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of util-linux `ipcrm(8)` 2.41.3 — removes SysV
  (`shm`/`msg`/`sem`) and POSIX (`pshm`/`pmsg`/`psem`) IPC objects by
  id or key, plus the deprecated `ipcrm {shm|msg|sem} <id>...` form.
- Removals happen **inline during getopt** for `-m/-M/-q/-Q/-s/-S`
  and the long-only POSIX options; `-a/--all[=cat]` and leftover
  operands are handled after the option loop.
- `-a` is an *optional-argument* option (`a::`): the category name is
  only taken when attached (`-ashm`, `--all=shm`); a separate argv
  element is never consumed.
- `--posix-shmem`/`--posix-mqueue`/`--posix-semaphore` are long-only
  options taking a required name argument; there is no bare `--posix`.
- Deprecated pre-check runs **before** getopt on `argv[1]` only:
  `shm|msg|sem` (lowercase, exact) triggers the old-style path,
  including its own operand loop and `resource(s) deleted` output.
- `key_to_id` truncates `strtoul` base-0 results into `key_t` (int);
  `id` arguments truncate `strtoul` base-10 into `int`
  (`4294967297` → id 1).
- `remove_all` iterates categories in enum order SHM → PSHM → SEM →
  PSEM → MSG → PMSG: SysV via `SHM_INFO`/`SHM_STAT` (and MSG/SEM
  equivalents) id-index scan, POSIX via ported `posix_ipc_*_get_info`
  scanners (`/dev/shm` dirents minus `sem.*` for shm, `sem.*` prefix
  stripped + `sem_open` validation for sem, `/dev/mqueue` dirents with
  `QSIZE:` parse and `/`-prefixed names for mqueue). Verbose prints
  each POSIX `removing ...` line **twice** (loop + inside
  `remove_name`) — faithful quirk.
- Exit plumbing: every `exit()` path routes through
  `close_stdout_or_exit` so buffered stdout (verbose `removing`
  lines) flushes and `/dev/full` surfaces `write error` like C
  stdio's `close_stdout_atexit`.
- Permuting `getopt_long("q:m:s:Q:M:S:a::vhV")` replica: typed
  element in ambiguous/unrecognized messages, canonical names in
  requires-argument/doesn't-allow messages, `POSIXLY_CORRECT`.
- Byte-oriented diagnostics: non-UTF8 argv prints raw bytes.

## Repository Skill

- Read `.agents/skills/sigmaos-ipcrm-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
