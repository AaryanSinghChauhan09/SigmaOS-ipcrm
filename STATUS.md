# STATUS — SigmaOS-ipcrm

- Port of util-linux 2.41.3 `sys-utils/ipcrm.c` (544 lines) — removes
  SysV shared memory, message queues and semaphore arrays by id or
  key, POSIX shared memory/semaphores/message queues by name, supports
  `-a/--all[=cat]` bulk removal and the deprecated
  `ipcrm {shm|msg|sem} <id>...` invocation form.
- Oracle: system `ipcrm` (util-linux 2.41.3-3ubuntu2.4).
- Differential verification: **110 harness cases + ~100 edge
  invocations — all byte-identical** (stdout, stderr, rc), covering
  real SysV/POSIX IPC fixtures created per run, `/dev/full`,
  non-UTF8 argv, argv[0] variants, `POSIXLY_CORRECT`, getopt
  abbreviation/ambiguity, optional-arg `-a` forms, deprecated
  pre-getopt path, int-truncated ids (`4294967297` → 1), and
  `-a`-before-operand ordering (removal runs before the
  `unknown argument` error).
- Faithful quirks replicated: POSIX `removing ...` lines print twice
  under `-v` (loop + `remove_name`); `remove_all` category order
  SHM→PSHM→SEM→PSEM→MSG→PMSG; `key_to_id` base-0 `strtoul` into
  `key_t`; every exit path flushes stdout like C
  `close_stdout_atexit`.
- Tests: 13 integration tests green (real shmget/shmctl/shm_open
  lifecycle, key resolution, POSIX unlink, parser bounds);
  `cargo clippy -- -D warnings` and `cargo fmt --check` clean.
- Known limits: `posix_ipc_*_get_info` scanners replicate the
  lib/ipcutils.c observable behavior (dirent order, `sem.*` prefix
  handling, `QSIZE:` parse); kernel-config-missing paths
  (`kernel not configured for ...`) are exercised only where the
  oracle's kernel supports the facility.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `stable`
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
