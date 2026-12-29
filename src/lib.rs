// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-ipcrm engine — faithful port of util-linux 2.41.3
//! `sys-utils/ipcrm.c` (544 lines) plus `sys-utils/ipcutils.c`
//! posix_ipc_*_get_info helpers used by `remove_all`, and
//! lib/strutils.c (`str2num_or_err`/`ul_strtos64`/`ul_strtou64`) semantics.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::CStr;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"ipcrm")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    close_stdout_or_exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    close_stdout_or_exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    close_stdout_or_exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    // C's flush_standard_stream zeroes errno first: a pre-set ferror
    // flag returns EOF with errno == 0 → bare "write error".
    unsafe {
        *libc::__errno_location() = 0;
        if libc::ferror(stdout) != 0 {
            return Err(0);
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour — also the C `exit()` tail for every
/// diagnostic path (errx/err/errtryhelp all run atexit handlers).
/// Write failure prints `write error` and always exits 1, like C.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error: ");
            b.extend_from_slice(&errno_str_b(e));
            b.push(b'\n');
            stderr_write_bytes(&b);
        }
        std::process::exit(1);
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

// ---------------------------------------------------------------------------
// strutils.c number parsers — str2num_or_err / str2unum_or_err and the
// ul_strtos64 / ul_strtou64 cores they wrap.
// ---------------------------------------------------------------------------

fn cstr(s: &[u8]) -> std::ffi::CString {
    std::ffi::CString::new(s).unwrap_or_default()
}

/// Result of a strtoimax/strtoumax scan: value, consumed byte count,
/// errno as left by libc.
struct Scan {
    consumed: usize,
    errno: i32,
}

fn scan_i64(s: &[u8], base: i32) -> (i64, Scan) {
    let cs = cstr(s);
    // SAFETY: strtoimax parses a NUL-terminated buffer; endptr and errno
    // are read before `cs` is dropped.
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        // strtoimax ≡ strtoll on LP64 (glibc aliases them).
        let v = libc::strtoll(cs.as_ptr(), &mut end, base) as i64;
        let e = errno_now();
        let consumed = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, Scan { consumed, errno: e })
    }
}

fn scan_u64(s: &[u8], base: i32) -> (u64, Scan) {
    let cs = cstr(s);
    // SAFETY: strtoumax parses a NUL-terminated buffer.
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        // strtoumax ≡ strtoull on LP64.
        let v = libc::strtoull(cs.as_ptr(), &mut end, base) as u64;
        let e = errno_now();
        let consumed = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, Scan { consumed, errno: e })
    }
}

/// `ul_strtos64`: Ok(num) or Err(-errno).
fn ul_strtos64(s: &[u8], base: i32) -> Result<i64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    let (v, sc) = scan_i64(s, base);
    if sc.errno != 0 {
        return Err(-sc.errno);
    }
    if sc.consumed == 0 || sc.consumed < s.len() {
        // str == end || (end && *end)
        return Err(libc::EINVAL);
    }
    Ok(v)
}

/// `ul_strtou64`: Ok(num) or Err(-errno). Mirrors the C two-pass
/// strtoimax-then-strtoumax flow, including the `tmp < 0 → ERANGE`
/// shortcut that never calls strtoumax for negatives.
fn ul_strtou64(s: &[u8], base: i32) -> Result<u64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    // First pass: strtoimax into tmp (signed).
    let (tmp, sc1) = scan_i64(s, base);
    if tmp < 0 {
        return Err(-libc::ERANGE);
    }
    // errno was zeroed before strtoimax; C then zeroes it again before
    // strtoumax — a stale ERANGE from pass one is cleared.
    let (v, sc2) = scan_u64(s, base);
    if sc2.errno != 0 {
        return Err(-sc2.errno);
    }
    if sc2.consumed == 0 || sc2.consumed < s.len() {
        return Err(libc::EINVAL);
    }
    let _ = sc1;
    Ok(v)
}

/// `str2num_or_err(str, base, errmesg, low, up)` — exits on error.
/// Returns the parsed i64 (callers truncate to their target width).
pub fn str2num_or_err(s: &[u8], base: i32, errmesg: &[u8], low: i64, up: i64) -> i64 {
    let (num, rc) = match ul_strtos64(s, base) {
        Ok(v) => (v, 0),
        Err(e) => (0, e),
    };
    // C checks the global errno left by ul_strtos64 / the range check;
    // rc == -errno preserves that exactly.
    let erc = if rc == 0 && ((low != 0 && num < low) || (up != 0 && num > up)) {
        -libc::ERANGE
    } else {
        rc
    };
    if erc != 0 {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if erc == -libc::ERANGE {
            err_errno_b(1, &m, libc::ERANGE);
        }
        errx_b(1, &m);
    }
    num
}

/// `str2unum_or_err(str, base, errmesg, up)`.
pub fn str2unum_or_err(s: &[u8], base: i32, errmesg: &[u8], up: u64) -> u64 {
    let (num, rc) = match ul_strtou64(s, base) {
        Ok(v) => (v, 0),
        Err(e) => (0, e),
    };
    let erc = if rc == 0 && up != 0 && num > up {
        -libc::ERANGE
    } else {
        rc
    };
    if erc != 0 {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if erc == -libc::ERANGE {
            err_errno_b(1, &m, libc::ERANGE);
        }
        errx_b(1, &m);
    }
    num
}

/// `strtos32_or_err(s, errmesg)` = str2num_or_err base 10, i32 range.
pub fn strtos32_or_err(s: &[u8], errmesg: &[u8]) -> i32 {
    str2num_or_err(s, 10, errmesg, i32::MIN as i64, i32::MAX as i64) as i32
}

/// `strtou32_or_err(s, errmesg)` = str2unum_or_err base 10, u32 max.
pub fn strtou32_or_err(s: &[u8], errmesg: &[u8]) -> u32 {
    str2unum_or_err(s, 10, errmesg, u32::MAX as u64) as u32
}

// ---------------------------------------------------------------------------
// ipcrm.c — remove_id / key_to_id / remove_name / remove_all / deprecated.
// ---------------------------------------------------------------------------

/// `type_id` enum order from ipcrm.c.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IpcType {
    /// SHM — System V shared memory.
    Shm,
    /// PSHM — POSIX shared memory.
    Pshm,
    /// SEM — System V semaphore array.
    Sem,
    /// PSEM — POSIX semaphore.
    Psem,
    /// MSG — System V message queue.
    Msg,
    /// PMSG — POSIX message queue.
    Pmsg,
    /// ALL — every category.
    All,
}

// SysV IPC constants (kernel values; SHM_STAT/SHM_INFO are not in libc).
const IPC_RMID: libc::c_int = libc::IPC_RMID;
const SHM_STAT: libc::c_int = 13;
const SHM_INFO: libc::c_int = 14;
const MSG_STAT: libc::c_int = libc::MSG_STAT;
const MSG_INFO: libc::c_int = libc::MSG_INFO;
const SEM_STAT: libc::c_int = libc::SEM_STAT;
const SEM_INFO: libc::c_int = libc::SEM_INFO;
const IPC_PRIVATE: libc::key_t = libc::IPC_PRIVATE;

/// `union semun` for semctl's variadic fourth argument.
#[repr(C)]
union Semun {
    val: libc::c_int,
    buf: *mut libc::c_void,
    array: *mut libc::c_ushort,
}

/// `strtokey(str, errmesg)` — strtoul base 0 (hex/octal/decimal),
/// returns the raw unsigned long; exits on parse failure.
fn strtokey(s: &[u8], errmesg: &[u8]) -> u64 {
    if s.is_empty() {
        // str == NULL || *str == '\0' -> err with errno == 0 -> errx.
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        errx_b(1, &m);
    }
    let cs = cstr(s);
    // SAFETY: strtoull parses a NUL-terminated buffer.
    let (num, end_off, e) = unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        let v = libc::strtoull(cs.as_ptr(), &mut end, 0) as u64;
        let e = errno_now();
        let off = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, off, e)
    };
    // errno || str == end || (end && *end)
    if e != 0 || end_off == 0 || end_off < s.len() {
        let mut m = errmesg.to_vec();
        m.extend_from_slice(b": '");
        m.extend_from_slice(s);
        m.push(b'\'');
        if e != 0 {
            err_errno_b(1, &m, e);
        }
        errx_b(1, &m);
    }
    num
}

/// `key_to_id(type, s)` — resolve a key string to an IPC id.
/// Returns -1 (after warnx) on lookup failure; may exit on parse error.
pub fn key_to_id(ty: IpcType, s: &[u8]) -> i32 {
    // key_t is int: the unsigned long result truncates like C.
    let key = strtokey(s, b"failed to parse argument") as libc::key_t;
    if key == IPC_PRIVATE {
        let mut m = b"illegal key (".to_vec();
        m.extend_from_slice(s);
        m.push(b')');
        warnx_b(&m);
        return -1;
    }
    let cs = cstr(s);
    let id = unsafe {
        match ty {
            IpcType::Shm => libc::shmget(key, 0, 0),
            IpcType::Msg => libc::msgget(key, 0),
            IpcType::Sem => libc::semget(key, 0, 0),
            IpcType::All => unreachable!(),
            _ => unreachable!(),
        }
    };
    let _ = cs;
    if id < 0 {
        let e = errno_now();
        let msg = match e {
            libc::EACCES => "permission denied for key",
            libc::EIDRM => "already removed key",
            libc::ENOENT => "invalid key",
            _ => err_errno_b(1, b"key failed", e),
        };
        let mut m = msg.as_bytes().to_vec();
        m.extend_from_slice(b" (");
        m.extend_from_slice(s);
        m.push(b')');
        warnx_b(&m);
    }
    id
}

/// `remove_id(type, iskey, id)` — SysV IPC_RMID for SHM/MSG/SEM.
/// Returns 0 on success, 1 on handled failure; exits on unexpected errno.
pub fn remove_id(ty: IpcType, iskey: bool, id: i32) -> i32 {
    let arg = Semun { val: 0 };
    let ret = unsafe {
        match ty {
            IpcType::Shm => {
                if verbose() {
                    let mut m = b"removing shared memory segment id `".to_vec();
                    m.extend_from_slice(id.to_string().as_bytes());
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::shmctl(id, IPC_RMID, std::ptr::null_mut())
            }
            IpcType::Msg => {
                if verbose() {
                    let mut m = b"removing message queue id `".to_vec();
                    m.extend_from_slice(id.to_string().as_bytes());
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::msgctl(id, IPC_RMID, std::ptr::null_mut())
            }
            IpcType::Sem => {
                if verbose() {
                    let mut m = b"removing semaphore id `".to_vec();
                    m.extend_from_slice(id.to_string().as_bytes());
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::semctl(id, 0, IPC_RMID, arg)
            }
            _ => errx_b(1, b"impossible occurred"),
        }
    };
    if ret < 0 {
        let e = errno_now();
        let msg: &[u8] = match e {
            libc::EACCES | libc::EPERM => {
                if iskey {
                    b"permission denied for key"
                } else {
                    b"permission denied for id"
                }
            }
            libc::EINVAL => {
                if iskey {
                    b"invalid key"
                } else {
                    b"invalid id"
                }
            }
            libc::EIDRM => {
                if iskey {
                    b"already removed key"
                } else {
                    b"already removed id"
                }
            }
            _ => {
                if iskey {
                    err_errno_b(1, b"key failed", e)
                } else {
                    err_errno_b(1, b"id failed", e)
                }
            }
        };
        let mut m = msg.to_vec();
        m.extend_from_slice(b" (");
        m.extend_from_slice(id.to_string().as_bytes());
        m.push(b')');
        warnx_b(&m);
        return 1;
    }
    0
}

/// `verbose` global — set by `-v`/`--verbose` during getopt.
static VERBOSE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Whether `-v` was seen (the C `verbose` global, read live).
pub fn verbose() -> bool {
    VERBOSE.load(std::sync::atomic::Ordering::Relaxed) != 0
}

/// Set the verbose flag (`verbose = 1` in the getopt loop).
pub fn set_verbose() {
    VERBOSE.store(1, std::sync::atomic::Ordering::Relaxed);
}

/// `remove_name(type, name)` — POSIX shm_unlink/mq_unlink/sem_unlink.
/// Returns 0/1; exits on unexpected errno.
pub fn remove_name(ty: IpcType, name: &[u8]) -> i32 {
    let cs = cstr(name);
    let ret = unsafe {
        match ty {
            IpcType::Pshm => {
                if verbose() {
                    let mut m = b"removing POSIX shared memory `".to_vec();
                    m.extend_from_slice(name);
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::shm_unlink(cs.as_ptr())
            }
            IpcType::Pmsg => {
                if verbose() {
                    let mut m = b"removing POSIX message queue `".to_vec();
                    m.extend_from_slice(name);
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::mq_unlink(cs.as_ptr())
            }
            IpcType::Psem => {
                if verbose() {
                    let mut m = b"removing POSIX semaphore `".to_vec();
                    m.extend_from_slice(name);
                    m.extend_from_slice(b"'\n");
                    stdout_write_bytes(&m);
                }
                libc::sem_unlink(cs.as_ptr())
            }
            _ => errx_b(1, b"impossible occurred"),
        }
    };
    if ret < 0 {
        let e = errno_now();
        match e {
            libc::EACCES | libc::EPERM => {
                let mut m = b"permission denied for name `".to_vec();
                m.extend_from_slice(name);
                m.extend_from_slice(b"'");
                warnx_b(&m);
            }
            libc::ENOENT => {
                let mut m = b"name `".to_vec();
                m.extend_from_slice(name);
                m.extend_from_slice(b"' not found");
                warnx_b(&m);
            }
            libc::ENAMETOOLONG => {
                let mut m = b"name `".to_vec();
                m.extend_from_slice(name);
                m.extend_from_slice(b"' too long");
                warnx_b(&m);
            }
            _ => err_errno_b(1, b"name failed", e),
        }
        return 1;
    }
    0
}

// ---- posix_ipc_*_get_info ports (ipcutils.c) — name lists only. ----

/// `posix_ipc_shm_get_info(NULL, ...)`: /dev/shm entries except `sem.*`.
fn posix_shm_names() -> Option<Vec<Vec<u8>>> {
    // SAFETY: plain opendir/readdir/fstatat sequence.
    unsafe {
        let d = libc::opendir(c"/dev/shm".as_ptr());
        if d.is_null() {
            warnx("cannot open /dev/shm");
            return None;
        }
        let dfdf = libc::dirfd(d);
        let mut names = Vec::new();
        loop {
            let de = libc::readdir(d);
            if de.is_null() {
                break;
            }
            let name = (*de).d_name;
            let nlen = name.iter().position(|&c| c == 0).unwrap_or(64);
            let dn: Vec<u8> = name[..nlen].iter().map(|&c| c as u8).collect();
            let dn = dn.as_slice();
            if (dn.len() == 1 && dn[0] == b'.') || (dn.len() == 2 && dn[0] == b'.' && dn[1] == b'.')
            {
                continue;
            }
            if dn.len() >= 4 && &dn[..4] == b"sem." {
                continue;
            }
            let mut st: libc::stat = std::mem::zeroed();
            let mut cn = [0u8; 256];
            let copy = dn.len().min(255);
            cn[..copy].copy_from_slice(&dn[..copy]);
            let p = cn.as_ptr() as *const libc::c_char;
            if libc::fstatat(dfdf, p, &mut st, 0) < 0 {
                continue;
            }
            names.push(dn.to_vec());
        }
        libc::closedir(d);
        Some(names)
    }
}

/// `posix_ipc_sem_get_info(NULL, ...)`: only `sem.*` entries; the
/// stored name strips the 4-byte prefix. Entries whose sem_open fails
/// are skipped.
fn posix_sem_names() -> Option<Vec<Vec<u8>>> {
    // SAFETY: plain opendir/readdir/fstatat/sem_open sequence.
    unsafe {
        let d = libc::opendir(c"/dev/shm".as_ptr());
        if d.is_null() {
            warnx("cannot open /dev/shm");
            return None;
        }
        let dfdf = libc::dirfd(d);
        let mut names = Vec::new();
        loop {
            let de = libc::readdir(d);
            if de.is_null() {
                break;
            }
            let name = (*de).d_name;
            let nlen = name.iter().position(|&c| c == 0).unwrap_or(64);
            let dn: Vec<u8> = name[..nlen].iter().map(|&c| c as u8).collect();
            let dn = dn.as_slice();
            if (dn.len() == 1 && dn[0] == b'.') || (dn.len() == 2 && dn[0] == b'.' && dn[1] == b'.')
            {
                continue;
            }
            if dn.len() < 4 || &dn[..4] != b"sem." {
                continue;
            }
            let mut st: libc::stat = std::mem::zeroed();
            let mut cn = [0u8; 256];
            let copy = dn.len().min(255);
            cn[..copy].copy_from_slice(&dn[..copy]);
            let p = cn.as_ptr() as *const libc::c_char;
            if libc::fstatat(dfdf, p, &mut st, 0) < 0 {
                continue;
            }
            // sem_open(d_name + 4, 0); SEM_FAILED -> skip.
            let sname = &dn[4..];
            let mut sc = Vec::with_capacity(sname.len() + 1);
            sc.extend_from_slice(b"/");
            sc.extend_from_slice(sname);
            sc.push(0);
            let sem = libc::sem_open(sc.as_ptr() as *const libc::c_char, 0);
            if sem == libc::SEM_FAILED {
                continue;
            }
            let mut sval: libc::c_int = 0;
            libc::sem_getvalue(sem, &mut sval);
            libc::sem_close(sem);
            names.push(sname.to_vec());
        }
        libc::closedir(d);
        Some(names)
    }
}

/// `posix_ipc_msg_get_info(NULL, ...)`: /dev/mqueue entries that have a
/// parseable `QSIZE:` line; stored name is "/" + d_name.
fn posix_msg_names() -> Option<Vec<Vec<u8>>> {
    // access("/dev/mqueue", F_OK) != 0 -> mount warning, return -1.
    // SAFETY: plain access call.
    if unsafe { libc::access(c"/dev/mqueue".as_ptr(), libc::F_OK) } != 0 {
        warnx("/dev/mqueue does not seem to be mounted. Use 'mount -t mqueue none /dev/mqueue' to mount it.");
        return None;
    }
    // SAFETY: plain opendir/readdir/fstatat/openat/fdopen/fscanf sequence.
    unsafe {
        let d = libc::opendir(c"/dev/mqueue".as_ptr());
        if d.is_null() {
            warnx("cannot open /dev/mqueue");
            return None;
        }
        let dfdf = libc::dirfd(d);
        let mut names = Vec::new();
        loop {
            let de = libc::readdir(d);
            if de.is_null() {
                break;
            }
            let name = (*de).d_name;
            let nlen = name.iter().position(|&c| c == 0).unwrap_or(64);
            let dn: Vec<u8> = name[..nlen].iter().map(|&c| c as u8).collect();
            let dn = dn.as_slice();
            if (dn.len() == 1 && dn[0] == b'.') || (dn.len() == 2 && dn[0] == b'.' && dn[1] == b'.')
            {
                continue;
            }
            let mut st: libc::stat = std::mem::zeroed();
            let mut cn = [0u8; 256];
            let copy = dn.len().min(255);
            cn[..copy].copy_from_slice(&dn[..copy]);
            let p = cn.as_ptr() as *const libc::c_char;
            if libc::fstatat(dfdf, p, &mut st, 0) < 0 {
                continue;
            }
            let fd = libc::openat(dfdf, p, libc::O_RDONLY);
            if fd < 0 {
                continue;
            }
            let f = libc::fdopen(fd, c"r".as_ptr());
            if f.is_null() {
                libc::close(fd);
                continue;
            }
            let mut qsize: u64 = 0;
            // fscanf(f, "QSIZE:%lu", &qsize) == 1 required.
            let n = libc::fscanf(f, c"QSIZE:%lu".as_ptr(), &mut qsize);
            libc::fclose(f);
            if n != 1 {
                continue;
            }
            let mut mname = Vec::with_capacity(dn.len() + 1);
            mname.push(b'/');
            mname.extend_from_slice(dn);
            names.push(mname);
        }
        libc::closedir(d);
        Some(names)
    }
}

/// `remove_all(type)` — iterate every IPC object of the category.
/// Returns 0/1 (any remove_id/remove_name failure).
pub fn remove_all(ty: IpcType) -> i32 {
    let mut ret = 0;
    // SAFETY: all buffers are correctly sized for the kernel copies.
    unsafe {
        if ty == IpcType::Shm || ty == IpcType::All {
            let mut shmseg: libc::shmid_ds = std::mem::zeroed();
            let maxid = libc::shmctl(0, SHM_INFO, &mut shmseg);
            if maxid < 0 {
                errx_b(1, b"kernel not configured for shared memory");
            }
            for id in 0..=maxid {
                let mut seg: libc::shmid_ds = std::mem::zeroed();
                let rm_me = libc::shmctl(id, SHM_STAT, &mut seg);
                if rm_me < 0 {
                    continue;
                }
                ret |= remove_id(IpcType::Shm, false, rm_me);
            }
        }
        if ty == IpcType::Pshm || ty == IpcType::All {
            if let Some(names) = posix_shm_names() {
                if !names.is_empty() {
                    for name in &names {
                        if verbose() {
                            let mut m = b"removing POSIX shared memory `".to_vec();
                            m.extend_from_slice(name);
                            m.extend_from_slice(b"'\n");
                            stdout_write_bytes(&m);
                        }
                        ret |= remove_name(IpcType::Pshm, name);
                    }
                }
            }
        }
        if ty == IpcType::Sem || ty == IpcType::All {
            // arg.array = (ushort *)&seminfo — kernel writes seminfo
            // into the buffer; a zeroed shmid-sized block is ample.
            let mut seminfo = [0u64; 16];
            let arg = Semun {
                array: seminfo.as_mut_ptr() as *mut libc::c_ushort,
            };
            let maxid = libc::semctl(0, 0, SEM_INFO, arg);
            if maxid < 0 {
                errx_b(1, b"kernel not configured for semaphores");
            }
            for id in 0..=maxid {
                let mut semary: libc::semid_ds = std::mem::zeroed();
                let arg2 = Semun {
                    buf: &mut semary as *mut _ as *mut libc::c_void,
                };
                let rm_me = libc::semctl(id, 0, SEM_STAT, arg2);
                if rm_me < 0 {
                    continue;
                }
                ret |= remove_id(IpcType::Sem, false, rm_me);
            }
        }
        if ty == IpcType::Psem || ty == IpcType::All {
            if let Some(names) = posix_sem_names() {
                if !names.is_empty() {
                    for name in &names {
                        if verbose() {
                            let mut m = b"removing POSIX semaphore `".to_vec();
                            m.extend_from_slice(name);
                            m.extend_from_slice(b"'\n");
                            stdout_write_bytes(&m);
                        }
                        ret |= remove_name(IpcType::Psem, name);
                    }
                }
            }
        }
        if ty == IpcType::Msg || ty == IpcType::All {
            let mut msginfo_buf = [0u64; 16];
            let maxid = libc::msgctl(0, MSG_INFO, msginfo_buf.as_mut_ptr() as *mut libc::msqid_ds);
            if maxid < 0 {
                errx_b(1, b"kernel not configured for message queues");
            }
            for id in 0..=maxid {
                let mut msgque: libc::msqid_ds = std::mem::zeroed();
                let rm_me = libc::msgctl(id, MSG_STAT, &mut msgque);
                if rm_me < 0 {
                    continue;
                }
                ret |= remove_id(IpcType::Msg, false, rm_me);
            }
        }
        if ty == IpcType::Pmsg || ty == IpcType::All {
            if let Some(names) = posix_msg_names() {
                if !names.is_empty() {
                    for name in &names {
                        if verbose() {
                            let mut m = b"removing POSIX message queue `".to_vec();
                            m.extend_from_slice(name);
                            m.extend_from_slice(b"'\n");
                            stdout_write_bytes(&m);
                        }
                        ret |= remove_name(IpcType::Pmsg, name);
                    }
                }
            }
        }
    }
    ret
}

/// `deprecated_main(argc, argv)` — the pre-getopt `shm|msg|sem <id>...`
/// form. Returns true when it handled the invocation (main exits 0).
/// `argv` includes argv[0] at index 0.
pub fn deprecated_main(args: &[Vec<u8>]) -> bool {
    // C checks argv[1] only.
    if args.len() < 2 {
        return false;
    }
    let ty = if args[1].as_slice() == b"shm" {
        IpcType::Shm
    } else if args[1].as_slice() == b"msg" {
        IpcType::Msg
    } else if args[1].as_slice() == b"sem" {
        IpcType::Sem
    } else {
        return false;
    };
    if args.len() < 3 {
        warnx("not enough arguments");
        tryhelp_exit(1);
    }
    if remove_arg_list(ty, &args[2..]) != 0 {
        close_stdout_or_exit(1);
    }
    stdout_write_bytes(b"resource(s) deleted\n");
    true
}

/// `remove_arg_list(type, argc, argv)` — strtoul base-10 ids with int
/// truncation; returns the error count.
fn remove_arg_list(ty: IpcType, argv: &[Vec<u8>]) -> i32 {
    let mut nb_errors = 0;
    for a in argv {
        let (num, end_off, e) = strtoul10(a);
        if e != 0 || end_off == 0 || end_off < a.len() {
            let mut m = b"invalid id: ".to_vec();
            m.extend_from_slice(a);
            warnx_b(&m);
            nb_errors += 1;
        } else {
            // `int id` — unsigned long truncates to 32 bits like C.
            let id = num as u32 as i32;
            nb_errors += remove_id(ty, false, id);
        }
    }
    nb_errors
}

/// strtoul base 10 for the deprecated path: (value, consumed, errno).
fn strtoul10(s: &[u8]) -> (u64, usize, i32) {
    let cs = cstr(s);
    // SAFETY: strtoull parses a NUL-terminated buffer.
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        *libc::__errno_location() = 0;
        let v = libc::strtoull(cs.as_ptr(), &mut end, 10) as u64;
        let e = errno_now();
        let off = if end.is_null() {
            0
        } else {
            end.offset_from(cs.as_ptr()) as usize
        };
        (v, off, e)
    }
}

/// `--all` category name -> type_id; `None` for the empty/unknown case.
/// The caller handles the `unknown argument` exit.
pub fn all_category(optarg: &[u8]) -> Option<IpcType> {
    if optarg == b"shm" {
        Some(IpcType::Shm)
    } else if optarg == b"pshm" {
        Some(IpcType::Pshm)
    } else if optarg == b"msg" {
        Some(IpcType::Msg)
    } else if optarg == b"pmsg" {
        Some(IpcType::Pmsg)
    } else if optarg == b"sem" {
        Some(IpcType::Sem)
    } else if optarg == b"psem" {
        Some(IpcType::Psem)
    } else {
        None
    }
}
