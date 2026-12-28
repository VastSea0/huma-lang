use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn run_repl_with_input(dir: &std::path::Path, input: &str) -> (String, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_huma"))
        .arg("repl")
        .env("NO_COLOR", "1")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("REPL başlatılmalı");
    child
        .stdin
        .take()
        .expect("stdin alınmalı")
        .write_all(input.as_bytes())
        .expect("stdin yazılmalı");
    let output = child.wait_with_output().expect("REPL tamamlanmalı");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap_or(-1),
    )
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn repl_cok_satirli_ifade_ve_meta_komutlari_calisir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("sistem saati")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace kökü")
        .to_path_buf();
    let temp = TempDir(workspace.join("target").join(format!(
        "huma_repl_e2e_{}_{}",
        std::process::id(),
        nonce
    )));
    let dir = &temp.0;
    fs::create_dir_all(dir).expect("geçici dizin");
    fs::write(dir.join("yardimci.hb"), "sabit = 40 olsun\n").expect("yardımcı dosya");

    let script = concat!(
        "2 + 3\n",
        "sayac = 10 olsun\n",
        "topla fonksiyon olsun a, b alsın {\n",
        "    (a + b)'yi döndür\n",
        "}\n",
        "topla(sayac, 7)\n",
        "boş\n",
        "\"parantez { açık\" // { yorum\n",
        ":yardım\n",
        ":değişkenler\n",
        ":yükle yardimci.hb\n",
        "sabit + 2\n",
        "bilinmeyen_ad\n",
        ":temizle\n",
        ":değişkenler\n",
        ":çıkış\n",
    );

    let (stdout, stderr, code) = run_repl_with_input(dir, script);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(stdout.contains("=> 5"), "{stdout}");
    assert!(stdout.contains("=> 17"), "{stdout}");
    assert!(stdout.contains("=> parantez { açık"), "{stdout}");
    assert!(stdout.contains("Komutlar:"), "{stdout}");
    assert!(stdout.contains("sayac = 10"), "{stdout}");
    assert!(stdout.contains("=> 42"), "{stdout}");
    assert!(stdout.contains("Oturum sıfırlandı."), "{stdout}");
    assert!(
        stdout.contains("Tanımlı kullanıcı değişkeni yok."),
        "{stdout}"
    );
    assert!(!stdout.contains("=> boş"), "{stdout}");
    assert!(stderr.contains("hata[HUMA-RUNTIME-0001]:"), "{stderr}");
    assert!(stderr.contains("--> <repl>:1:1"), "{stderr}");
}
