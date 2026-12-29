// SPDX-License-Identifier: GPL-3.0-or-later
//! `ipcrm` — remove certain IPC resources.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/ipcrm.c`.

#![forbid(unsafe_code)]

use sigmaos_ipcrm as ip;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"ipcrm")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"ipcrm")
}

const VERSION: &str = "ipcrm from util-linux 2.41.3\n";

/// `usage()` — USAGE_HEADER + "%1$s" lines + fixed option block.
fn usage() -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"\nUsage:\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" [options]\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" shm|msg|sem <id>...\n");
    b.extend_from_slice(b"\nRemove certain IPC resources.\n");
    b.extend_from_slice(b"\nOptions:\n");
    b.extend_from_slice(
        b" -m, --shmem-id <id>        \t\t\t\tremove shared memory segment by id\n",
    );
    b.extend_from_slice(
        b" -M, --shmem-key <key>      \t\t\t\tremove shared memory segment by key\n",
    );
    b.extend_from_slice(
        b"     --posix-shmem <name>   \t\t\t\tremove POSIX shared memory segment by name\n",
    );
    b.extend_from_slice(b" -q, --queue-id <id>        \t\t\t\tremove message queue by id\n");
    b.extend_from_slice(b" -Q, --queue-key <key>      \t\t\t\tremove message queue by key\n");
    b.extend_from_slice(
        b"     --posix-mqueue <name>  \t\t\t\tremove POSIX message queue by name\n",
    );
    b.extend_from_slice(b" -s, --semaphore-id <id>    \t\t\t\tremove semaphore by id\n");
    b.extend_from_slice(b" -S, --semaphore-key <key>  \t\t\t\tremove semaphore by key\n");
    b.extend_from_slice(b"     --posix-semaphore <name> \t\t\t\tremove POSIX semaphore by name\n");
    b.extend_from_slice(
        b" -a, --all[=shm|pshm|msg|pmsg|sem|psem]\tremove all (in the specified category)\n",
    );
    b.extend_from_slice(b" -v, --verbose              \t\t\t\texplain what is being done\n");
    b.extend_from_slice(b"\n -h, --help                 display this help\n");
    b.extend_from_slice(b" -V, --version              display version\n");
    b.extend_from_slice(b"\nFor more details see ipcrm(1).\n");
    ip::stdout_write_bytes(&b);
    ip::close_stdout_or_exit(0);
}

fn version() -> ! {
    ip::stdout_write(VERSION);
    ip::close_stdout_or_exit(0);
}

/// glibc getopt diagnostic + Try-line then exit 1 (`errtryhelp`).
fn gopt_err(msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    ip::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    ip::stderr_write_bytes(&t);
    ip::close_stdout_or_exit(1);
}

/// Short-option "invalid option" diagnostic: argv[0] verbatim + Try.
fn gopt_invalid(c: u8) -> ! {
    let mut b = argv0_raw().to_vec();
    b.extend_from_slice(b": invalid option -- '");
    b.push(c);
    b.extend_from_slice(b"'\n");
    ip::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    ip::stderr_write_bytes(&t);
    ip::close_stdout_or_exit(1);
}

/// Long option: name, return value (short char or CHAR_MAX+n), arg kind.
/// Arg kinds: 0 = none, 1 = required, 2 = optional.
const OPT_PSHM: i32 = 128; // CHAR_MAX + 1
const OPT_PMSG: i32 = 129;
const OPT_PSEM: i32 = 130;

// Option values usable in match patterns.
const V_M: i32 = b'm' as i32;
const V_MKEY: i32 = b'M' as i32;
const V_Q: i32 = b'q' as i32;
const V_QKEY: i32 = b'Q' as i32;
const V_S: i32 = b's' as i32;
const V_SKEY: i32 = b'S' as i32;
const V_A: i32 = b'a' as i32;
const V_V: i32 = b'v' as i32;
const V_H: i32 = b'h' as i32;
const V_VER: i32 = b'V' as i32;

const LONGOPTS: &[(&str, i32, u8)] = &[
    ("shmem-id", b'm' as i32, 1),
    ("shmem-key", b'M' as i32, 1),
    ("posix-shmem", OPT_PSHM, 1),
    ("queue-id", b'q' as i32, 1),
    ("queue-key", b'Q' as i32, 1),
    ("posix-mqueue", OPT_PMSG, 1),
    ("semaphore-id", b's' as i32, 1),
    ("semaphore-key", b'S' as i32, 1),
    ("posix-semaphore", OPT_PSEM, 1),
    ("all", b'a' as i32, 2),
    ("verbose", b'v' as i32, 0),
    ("version", b'V' as i32, 0),
    ("help", b'h' as i32, 0),
];

struct State {
    /// remove_all flag (`rm_all`).
    rm_all: bool,
    /// `what_all` — ALL unless `-a=<cat>` narrows it.
    what_all: ip::IpcType,
    /// accumulated remove failures (`ret`).
    ret: i32,
    /// non-option operands in order of appearance.
    operands: Vec<Vec<u8>>,
}

/// getopt_long("q:m:s:Q:M:S:a::vhV") emulation — permuting;
/// `POSIXLY_CORRECT` stops at the first non-option.
fn getopt(args: &[Vec<u8>], st: &mut State) {
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            st.operands.push(a.clone());
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                st.operands.extend_from_slice(&args[i..]);
                break;
            }
            st.operands.push(a.clone());
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(&m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 80);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(&m);
            };
            let (_, val, kind) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let optarg: Option<Vec<u8>> = match (attached, kind) {
                (Some(v), 2) => Some(v.to_vec()),
                (Some(_), 0) => {
                    let mut m = Vec::with_capacity(chosen.len() + 40);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' doesn't allow an argument");
                    gopt_err(&m);
                }
                (Some(v), 1) => Some(v.to_vec()),
                (None, 1) => {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(chosen.len() + 30);
                        m.extend_from_slice(b"option '--");
                        m.extend_from_slice(chosen.as_bytes());
                        m.extend_from_slice(b"' requires an argument");
                        gopt_err(&m);
                    }
                    Some(args[i].clone())
                }
                (None, _) => None,
                (Some(_), _) => unreachable!(),
            };
            apply(st, val, optarg.as_deref());
            i += 1;
            continue;
        }
        // short cluster — getopt string "q:m:s:Q:M:S:a::vhV"
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (val, kind) = match c {
                b'q' | b'm' | b's' | b'Q' | b'M' | b'S' => (c as i32, 1),
                b'a' => (b'a' as i32, 2),
                b'v' | b'h' | b'V' => (c as i32, 0),
                _ => gopt_invalid(c),
            };
            let optarg: Option<Vec<u8>> = match kind {
                1 => {
                    if j + 1 < b.len() {
                        Some(b[j + 1..].to_vec())
                    } else {
                        i += 1;
                        if i >= args.len() {
                            let mut m = Vec::with_capacity(40);
                            m.extend_from_slice(b"option requires an argument -- '");
                            m.push(c);
                            m.push(b'\'');
                            gopt_err(&m);
                        }
                        Some(args[i].clone())
                    }
                }
                2 => {
                    // optional short arg: attached rest-of-cluster only
                    if j + 1 < b.len() {
                        Some(b[j + 1..].to_vec())
                    } else {
                        None
                    }
                }
                _ => None,
            };
            apply(st, val, optarg.as_deref());
            if kind == 1 || (kind == 2 && optarg.is_some()) {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
}

/// The C switch body — removals happen inline during getopt.
fn apply(st: &mut State, val: i32, arg: Option<&[u8]>) {
    let a = arg.unwrap_or(b"");
    match val {
        V_M => {
            let id = ip::strtos32_or_err(a, b"failed to parse argument");
            st.ret += ip::remove_id(ip::IpcType::Shm, false, id);
        }
        V_MKEY => {
            let id = ip::key_to_id(ip::IpcType::Shm, a);
            if id < 0 || ip::remove_id(ip::IpcType::Shm, true, id) != 0 {
                st.ret += 1;
            }
        }
        V_Q => {
            let id = ip::strtos32_or_err(a, b"failed to parse argument");
            st.ret += ip::remove_id(ip::IpcType::Msg, false, id);
        }
        V_QKEY => {
            let id = ip::key_to_id(ip::IpcType::Msg, a);
            if id < 0 || ip::remove_id(ip::IpcType::Msg, true, id) != 0 {
                st.ret += 1;
            }
        }
        V_S => {
            let id = ip::strtos32_or_err(a, b"failed to parse argument");
            st.ret += ip::remove_id(ip::IpcType::Sem, false, id);
        }
        V_SKEY => {
            let id = ip::key_to_id(ip::IpcType::Sem, a);
            if id < 0 || ip::remove_id(ip::IpcType::Sem, true, id) != 0 {
                st.ret += 1;
            }
        }
        OPT_PSHM => st.ret += ip::remove_name(ip::IpcType::Pshm, a),
        OPT_PMSG => st.ret += ip::remove_name(ip::IpcType::Pmsg, a),
        OPT_PSEM => st.ret += ip::remove_name(ip::IpcType::Psem, a),
        V_A => {
            st.rm_all = true;
            if !a.is_empty() || arg.is_some() {
                // optarg present: strip one leading '=' (short -a=x form),
                // then match the category name.
                let mut o = a;
                if o.first() == Some(&b'=') {
                    o = &o[1..];
                }
                match ip::all_category(o) {
                    Some(t) => st.what_all = t,
                    None => {
                        let mut m = b"unknown argument: ".to_vec();
                        m.extend_from_slice(o);
                        ip::errx_b(1, &m);
                    }
                }
            } else {
                st.what_all = ip::IpcType::All;
            }
        }
        V_V => ip::set_verbose(),
        V_H => usage(),
        V_VER => version(),
        _ => unreachable!(),
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    // argv INCLUDING argv[0] — deprecated_main inspects argv[1].
    let all_args: Vec<Vec<u8>> = env::args_os().map(|a| a.as_bytes().to_vec()).collect();
    let raw0 = all_args
        .first()
        .cloned()
        .unwrap_or_else(|| b"ipcrm".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    ip::set_prog(prog());
    ip::init();

    // `if (argc == 1) { warnx("bad usage"); errtryhelp(1); }`
    if all_args.len() == 1 {
        ip::warnx("bad usage");
        ip::tryhelp_exit(1);
    }

    // close_stdout_atexit equivalent is inside close_stdout_or_exit;
    // normal exits flush via libc exit handlers anyway.

    // Deprecated `ipcrm shm|msg|sem <id>...` form runs before getopt.
    if ip::deprecated_main(&all_args) {
        ip::close_stdout_or_exit(0);
    }

    let args: Vec<Vec<u8>> = all_args[1..].to_vec();
    let mut st = State {
        rm_all: false,
        what_all: ip::IpcType::All,
        ret: 0,
        operands: Vec::new(),
    };
    getopt(&args, &mut st);

    if st.rm_all && ip::remove_all(st.what_all) != 0 {
        st.ret += 1;
    }

    if !st.operands.is_empty() {
        let mut m = b"unknown argument: ".to_vec();
        m.extend_from_slice(&st.operands[0]);
        ip::warnx_b(&m);
        ip::tryhelp_exit(1);
    }

    ip::close_stdout_or_exit(if st.ret == 0 { 0 } else { 1 });
}
