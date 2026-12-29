//! `huma kontrol` ve `huma biçimle` CLI uçtan uca testleri.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("saat geçerli olmalı")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{nonce}", std::process::id()));
        fs::create_dir_all(&path).expect("geçici dizin oluşturulmalı");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn huma_bin() -> &'static str {
    env!("CARGO_BIN_EXE_huma")
}

#[test]
fn kontrol_gecerli_ve_hatali_dosyayi_ayirir() {
    let dir = TempDir::new("huma_kontrol");
    let valid = dir.0.join("gecerli.hb");
    let invalid = dir.0.join("hatali.hb");
    fs::write(&valid, "x = 1 olsun\nx'i yazdır\n").unwrap();
    fs::write(&invalid, "x = (\n").unwrap();

    let ok_out = Command::new(huma_bin())
        .args(["kontrol", valid.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(ok_out.status.success(), "{ok_out:?}");

    let err_out = Command::new(huma_bin())
        .args(["kontrol", invalid.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!err_out.status.success(), "{err_out:?}");
    let stderr = String::from_utf8_lossy(&err_out.stderr);
    assert!(stderr.contains("hatali.hb"), "{stderr}");
}

#[test]
fn bicimle_stdout_kontrol_ve_yerinde_yazma_calisir() {
    let dir = TempDir::new("huma_bicimle");
    let file = dir.0.join("kod.hb");
    let raw = "x = 1 olsun\nx > 0 ise {\n\"evet\"'i yazdır   \n}\n";
    let expected = "x = 1 olsun\nx > 0 ise {\n    \"evet\"'i yazdır\n}\n";
    fs::write(&file, raw).unwrap();

    let stdout_out = Command::new(huma_bin())
        .args(["biçimle", "--stdout", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(stdout_out.status.success(), "{stdout_out:?}");
    assert_eq!(String::from_utf8_lossy(&stdout_out.stdout), expected);
    assert_eq!(fs::read_to_string(&file).unwrap(), raw);

    let check_fail = Command::new(huma_bin())
        .args(["biçimle", "--kontrol", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!check_fail.status.success(), "{check_fail:?}");

    let write_out = Command::new(huma_bin())
        .args(["fmt", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(write_out.status.success(), "{write_out:?}");
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);

    let check_ok = Command::new(huma_bin())
        .args(["biçimle", "--kontrol", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(check_ok.status.success(), "{check_ok:?}");
}
