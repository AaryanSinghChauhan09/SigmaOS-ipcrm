//! Integration tests for sigmaos-ipcrm.
//!
//! AAA pattern: Arrange / Act / Assert. SysV/POSIX IPC calls are real —
//! tests create and remove actual kernel objects where needed.

use sigmaos_ipcrm as ip;

// ---------------------------------------------------------------------------
// all_category — `--all=<cat>` name mapping
// ---------------------------------------------------------------------------

#[test]
fn all_category_maps_every_name() {
    // Arrange/Act/Assert: each documented category resolves to its type.
    assert_eq!(ip::all_category(b"shm"), Some(ip::IpcType::Shm));
    assert_eq!(ip::all_category(b"pshm"), Some(ip::IpcType::Pshm));
    assert_eq!(ip::all_category(b"msg"), Some(ip::IpcType::Msg));
    assert_eq!(ip::all_category(b"pmsg"), Some(ip::IpcType::Pmsg));
    assert_eq!(ip::all_category(b"sem"), Some(ip::IpcType::Sem));
    assert_eq!(ip::all_category(b"psem"), Some(ip::IpcType::Psem));
}

#[test]
fn all_category_rejects_unknown_and_empty() {
    // Arrange/Act/Assert: unknown, empty, and case-mismatched names fail.
    assert_eq!(ip::all_category(b"bogus"), None);
    assert_eq!(ip::all_category(b""), None);
    assert_eq!(ip::all_category(b"SHM"), None);
    assert_eq!(ip::all_category(b"shm "), None);
    assert_eq!(ip::all_category(b" all"), None);
}

// ---------------------------------------------------------------------------
// Numeric parsers — success paths only (failures exit the process)
// ---------------------------------------------------------------------------

#[test]
fn strtos32_parses_signed_decimal() {
    // Arrange/Act/Assert.
    assert_eq!(ip::strtos32_or_err(b"0", b"e"), 0);
    assert_eq!(ip::strtos32_or_err(b"42", b"e"), 42);
    assert_eq!(ip::strtos32_or_err(b"-7", b"e"), -7);
    assert_eq!(ip::strtos32_or_err(b"2147483647", b"e"), i32::MAX);
    assert_eq!(ip::strtos32_or_err(b"-2147483648", b"e"), i32::MIN);
}

#[test]
fn strtou32_parses_unsigned() {
    // Arrange/Act/Assert.
    assert_eq!(ip::strtou32_or_err(b"0", b"e"), 0);
    assert_eq!(ip::strtou32_or_err(b"65535", b"e"), 65535);
    assert_eq!(ip::strtou32_or_err(b"4294967295", b"e"), u32::MAX);
}

#[test]
fn str2num_honors_base_and_range() {
    // Arrange/Act/Assert: base-16 input in base 16, range clamping input.
    assert_eq!(ip::str2num_or_err(b"ff", 16, b"e", 0, 255), 255);
    assert_eq!(ip::str2num_or_err(b"-10", 10, b"e", -100, 100), -10);
    assert_eq!(ip::str2num_or_err(b"010", 8, b"e", 0, 1000), 8);
}

#[test]
fn str2unum_parses_unsigned_with_base() {
    // Arrange/Act/Assert.
    assert_eq!(ip::str2unum_or_err(b"ff", 16, b"e", 0xffff), 255);
    assert_eq!(ip::str2unum_or_err(b"123", 10, b"e", 1000), 123);
}

// ---------------------------------------------------------------------------
// Real IPC object lifecycle — create via libc, remove via the port
// ---------------------------------------------------------------------------

#[test]
fn remove_id_reports_missing_shm() {
    // Arrange: pick an id that cannot exist (SHM_STAT scan bound is high;
    // id 1 is virtually always free in a test environment, but use a
    // freshly-freed object for determinism instead).
    let id = unsafe { libc::shmget(libc::IPC_PRIVATE, 4096, 0o600 | libc::IPC_CREAT) };
    assert!(
        id >= 0,
        "shmget failed: {}",
        std::io::Error::last_os_error()
    );

    // Act: remove it through the port.
    let rc = ip::remove_id(ip::IpcType::Shm, false, id);

    // Assert: success, and a second removal reports failure like C.
    assert_eq!(rc, 0);
    assert_ne!(ip::remove_id(ip::IpcType::Shm, false, id), 0);
}

#[test]
fn key_to_id_resolves_live_key() {
    // Arrange: SysV shm with a fixed non-private key.
    let key: libc::key_t = 0x51e0c0de;
    let id = unsafe { libc::shmget(key, 4096, 0o600 | libc::IPC_CREAT) };
    assert!(id >= 0);

    // Act/Assert: the port resolves the same id the kernel reports.
    let got = ip::key_to_id(ip::IpcType::Shm, b"0x51e0c0de");
    assert_eq!(got, id);

    // Cleanup.
    unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
}

#[test]
fn key_to_id_rejects_private_and_missing() {
    // Arrange/Act/Assert: IPC_PRIVATE (key 0) warns and returns -1;
    // a nonexistent key returns -1 without exiting.
    assert_eq!(ip::key_to_id(ip::IpcType::Shm, b"0"), -1);
    assert_eq!(ip::key_to_id(ip::IpcType::Msg, b"0xdeadbeef"), -1);
}

#[test]
fn remove_name_handles_posix_shm() {
    // Arrange: POSIX shm object under /dev/shm.
    let name = b"/sigmaos_ipcrm_test";
    let fd = unsafe {
        libc::shm_open(
            std::ffi::CString::new(std::str::from_utf8(name).unwrap())
                .unwrap()
                .as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_EXCL,
            0o600,
        )
    };
    assert!(fd >= 0, "shm_open failed");
    unsafe {
        libc::ftruncate(fd, 4096);
        libc::close(fd);
    }

    // Act/Assert: the port unlinks it; a second call fails.
    assert_eq!(ip::remove_name(ip::IpcType::Pshm, name), 0);
    assert_ne!(ip::remove_name(ip::IpcType::Pshm, name), 0);
}

#[test]
fn verbose_flag_roundtrip() {
    // Arrange/Act/Assert: set_verbose flips the flag the C code reads.
    ip::set_verbose();
    assert!(ip::verbose());
}

#[test]
fn stdout_write_bytes_outputs() {
    // Arrange/Act/Assert: writing through the C-stdio-backed helper works.
    ip::stdout_write_bytes(b"sigmaos-ipcrm test\n");
    ip::stdout_write("plain str\n");
}

#[test]
fn deprecated_main_ignores_non_deprecated_argv() {
    // Arrange/Act/Assert: argv[1] not in {shm,msg,sem} -> not handled.
    let args: Vec<Vec<u8>> = vec![b"ipcrm".to_vec(), b"-m".to_vec(), b"1".to_vec()];
    assert!(!ip::deprecated_main(&args));
    let args2: Vec<Vec<u8>> = vec![b"ipcrm".to_vec(), b"SHM".to_vec(), b"1".to_vec()];
    assert!(!ip::deprecated_main(&args2));
}
