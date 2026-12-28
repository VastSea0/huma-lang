use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn run_huma(project: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_huma"))
        .args(arguments)
        .current_dir(project)
        .output()
        .expect("Hüma CLI başlatılmalı")
}

fn assert_success(output: &Output, operation: &str) {
    assert!(
        output.status.success(),
        "{operation} başarısız:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_huma_with_source(project: &Path, source_dir: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_huma"))
        .args(arguments)
        .env("HUMA_PAKET_KAYNAK_DIZINI", source_dir)
        .current_dir(project)
        .output()
        .expect("Hüma CLI başlatılmalı")
}

fn create_test_package(
    repo: &Path,
    name: &str,
    version: &str,
    deps: serde_json::Value,
    entry_code: &str,
) {
    let dir = repo.join(name);
    fs::create_dir_all(&dir).expect("Test paketi dizini oluşturulmalı");
    let manifest = serde_json::json!({
        "ad": name,
        "surum": version,
        "aciklama": format!("{name} test paketi"),
        "yazar": "Test",
        "giris": format!("{name}.hb"),
        "huma_surum": ">=0.6.0",
        "bagimliliklar": deps,
        "betikler": {},
        "lisans": "MIT"
    });
    fs::write(
        dir.join("huma.json"),
        serde_json::to_vec_pretty(&manifest).expect("Manifest serileştirilmeli"),
    )
    .expect("Test paketi manifesti yazılmalı");
    fs::write(dir.join(format!("{name}.hb")), entry_code).expect("Test paketi girişi yazılmalı");
}

#[test]
fn gecisli_paket_kurulum_dogrulama_ve_kaldirma_uctan_uca_calisir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let base =
        workspace
            .join("target")
            .join(format!("huma_package_e2e_{}_{}", std::process::id(), nonce));
    let project = base.join("proje");
    let repo = base.join("depo");
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    create_test_package(
        &repo,
        "temel_pkg",
        "1.0.0",
        serde_json::json!({}),
        "selam fonksiyon olsun { \"merhaba\"'yı döndür }\n",
    );
    create_test_package(
        &repo,
        "ust_pkg",
        "1.0.0",
        serde_json::json!({ "temel_pkg": "^1.0.0" }),
        "\"temel_pkg\"'i yükle\n",
    );

    let initialize = run_huma(&project, &["ilkle"]);
    assert_success(&initialize, "Proje ilkleme");

    let unsigned = run_huma_with_source(&project, &repo, &["kur", "ust_pkg"]);
    assert!(
        !unsigned.status.success(),
        "İmzasız paket açık güven onayı olmadan kurulmamalı"
    );
    assert!(String::from_utf8_lossy(&unsigned.stderr).contains("Ed25519 imzası taşımıyor"));

    let install = run_huma_with_source(&project, &repo, &["kur", "ust_pkg", "--güvenilir"]);
    assert_success(&install, "Geçişli paket kurulumu");
    assert!(project.join("huma_modulleri/temel_pkg").is_dir());
    assert!(project.join("huma_modulleri/ust_pkg").is_dir());

    let lock: Value = serde_json::from_slice(
        &fs::read(project.join("huma.lock")).expect("Kilit dosyası okunmalı"),
    )
    .expect("Kilit dosyası geçerli JSON olmalı");
    let packages = lock["paketler"]
        .as_object()
        .expect("Kilit paket haritası taşımalı");
    assert!(packages.contains_key("temel_pkg"));
    assert!(packages.contains_key("ust_pkg"));
    assert_eq!(packages["ust_pkg"]["kaynak"], "yerel-imzasız-güvenilir");

    let verify = run_huma(&project, &["paket", "doğrula"]);
    assert_success(&verify, "Paket doğrulama");

    let dependent_remove = run_huma(&project, &["paket", "sil", "temel_pkg"]);
    assert!(
        !dependent_remove.status.success(),
        "Kullanımdaki geçişli bağımlılık kaldırılamamalı"
    );
    assert!(String::from_utf8_lossy(&dependent_remove.stderr).contains("bağımlı"));

    assert_success(
        &run_huma(&project, &["paket", "sil", "ust_pkg"]),
        "Kök paket kaldırma",
    );
    assert_success(
        &run_huma(&project, &["paket", "sil", "temel_pkg"]),
        "Artık kullanılmayan bağımlılığı kaldırma",
    );

    // Gerçek yerleşik sistem paketleri de kurulabilmeli.
    assert_success(
        &run_huma(&project, &["kur", "huma_sqlite", "--güvenilir"]),
        "Yerleşik huma_sqlite kurulumu",
    );
    assert!(project.join("huma_modulleri/huma_sqlite").is_dir());
    assert_success(
        &run_huma(&project, &["paket", "sil", "huma_sqlite"]),
        "Yerleşik huma_sqlite kaldırma",
    );

    fs::remove_dir_all(&base).expect("Geçici proje temizlenmeli");
}

#[test]
fn run_komutu_bulunan_betigin_calisma_hatasini_ortmez() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let project =
        workspace
            .join("target")
            .join(format!("huma_script_e2e_{}_{}", std::process::id(), nonce));
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    assert_success(&run_huma(&project, &["ilkle"]), "Proje ilkleme");

    let manifest_path = project.join("huma.json");
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("Manifest okunmalı"))
            .expect("Manifest geçerli JSON olmalı");
    manifest["betikler"]["hata"] = Value::String("huma run bulunmayan.hb".to_string());
    fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).expect("Manifest serileştirilmeli"),
    )
    .expect("Manifest yazılmalı");

    let output = run_huma(&project, &["run", "hata"]);
    assert!(
        !output.status.success(),
        "Başarısız betik başarı sayılmamalı"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Betik 'hata' hata ile sonlandı"),
        "Gerçek betik hatası korunmalı:\n{stderr}"
    );
    assert!(!stderr.contains("'hata' adlı dosya veya proje betiği bulunamadı"));

    fs::remove_dir_all(&project).expect("Geçici proje temizlenmeli");
}

#[test]
fn dogrudan_dosya_ve_eval_calistirma_calisir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let project = workspace.join("target").join(format!(
        "huma_direct_run_e2e_{}_{}",
        std::process::id(),
        nonce
    ));
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    assert_success(&run_huma(&project, &["ilkle"]), "Proje ilkleme");

    let entry = project
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| format!("{name}.hb"))
        .expect("Giriş adı üretilebilmeli");
    let direct = run_huma(&project, &["run", &entry]);
    assert_success(&direct, "Doğrudan huma run");

    let bare = run_huma(&project, &[&entry]);
    assert_success(&bare, "Doğrudan huma <dosya.hb>");

    let eval = run_huma(&project, &["-e", "(2 + 3)'ü yazdır"]);
    assert_success(&eval, "huma -e");
    assert_eq!(String::from_utf8_lossy(&eval.stdout), "5\n");

    let run_eval_vm = run_huma(&project, &["run", "--vm", "-e", "(4 * 5)'i yazdır"]);
    assert_success(&run_eval_vm, "huma run --vm -e");
    assert_eq!(String::from_utf8_lossy(&run_eval_vm.stdout), "20\n");

    fs::write(project.join("ornek.hb"), "42'yi yazdır\n").expect("Kaynak yazılmalı");
    assert_success(
        &run_huma(&project, &["build", "ornek.hb"]),
        "Varsayılan çıktı adıyla derleme",
    );
    assert!(
        project.join("ornek.hbc").is_file(),
        "build çıktısı kaynak adından türetilmeli"
    );
    assert!(!project.join("cikti.hbc").exists());

    assert_success(
        &run_huma(&project, &["paket", "run", "baslat"]),
        "Yönetilen paket betiği",
    );
    fs::remove_dir_all(&project).expect("Geçici proje temizlenmeli");
}

#[test]
fn cikis_kodlari_hata_sinifini_yansitir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let project = workspace.join("target").join(format!(
        "huma_exit_codes_e2e_{}_{}",
        std::process::id(),
        nonce
    ));
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    assert_success(&run_huma(&project, &["ilkle"]), "Proje ilkleme");
    fs::write(project.join("sozdizimi.hb"), "x = (").expect("Kaynak yazılmalı");
    fs::write(project.join("calisma.hb"), "(1 / 0)'ı yazdır").expect("Kaynak yazılmalı");
    fs::write(project.join("dosya.hb"), "dosya_oku(\"yok.txt\")'yu yazdır")
        .expect("Kaynak yazılmalı");
    let manifest_path = project.join("huma.json");
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("Manifest okunmalı"))
            .expect("Manifest JSON olmalı");
    manifest["betikler"]["calisma"] = Value::from("huma run calisma.hb");
    manifest["betikler"]["sozdizimi"] = Value::from("huma run sozdizimi.hb");
    fs::write(&manifest_path, manifest.to_string()).expect("Manifest yazılmalı");

    let cases: [(&[&str], i32); 8] = [
        (&["paket", "run", "calisma"], 4),
        (&["paket", "run", "sozdizimi"], 3),
        (&["run", "calisma.hb"], 4),
        (&["run", "--vm", "calisma.hb"], 4),
        (&["run", "sozdizimi.hb"], 3),
        (&["run", "yok.hb"], 2),
        (&["exec", "yok.hbc"], 2),
        (&["yok.hb"], 2),
    ];
    for (arguments, expected) in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_huma"))
            .args(arguments)
            .current_dir(&project)
            .output()
            .expect("Hüma CLI başlatılmalı");
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{arguments:?}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // Standart kütüphaneler VM'e de kaydedilir: yetenek kapalıyken iki arka
    // uç aynı yetenek hatasını verir (önceden VM "Tanımsız değişken" diyordu).
    for arguments in [&["run", "dosya.hb"][..], &["run", "--vm", "dosya.hb"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_huma"))
            .args(arguments)
            .current_dir(&project)
            .output()
            .expect("Hüma CLI başlatılmalı");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{arguments:?}: {stderr}");
        assert!(
            stderr.contains("dosya_oku: 'dosya-okuma' yeteneği verilmedi"),
            "{arguments:?}: {stderr}"
        );
    }

    // `--json` tek satırlık sürümlü tanı zarfı yazar; paket betiklerine de taşınır.
    let cases: [(&[&str], &str, &str); 3] = [
        (
            &["run", "--json", "calisma.hb"],
            "HUMA-RUNTIME-0001",
            "runtime",
        ),
        (&["--json", "run", "yok.hb"], "HUMA-IO-0001", "io"),
        (
            &["--json", "paket", "run", "sozdizimi"],
            "HUMA-SYNTAX-0001",
            "syntax",
        ),
    ];
    for (arguments, code, category) in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_huma"))
            .args(arguments)
            .current_dir(&project)
            .output()
            .expect("Hüma CLI başlatılmalı");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let json_lines: Vec<&str> = stderr
            .lines()
            .filter(|line| line.starts_with('{'))
            .collect();
        assert_eq!(json_lines.len(), 1, "{arguments:?}: {stderr}");
        let envelope: Value = serde_json::from_str(json_lines[0]).expect("tanı JSON olmalı");
        assert_eq!(envelope["schema_version"], 1, "{envelope}");
        assert_eq!(envelope["code"], code, "{envelope}");
        assert_eq!(envelope["category"], category, "{envelope}");
    }
    fs::remove_dir_all(&project).expect("Geçici proje temizlenmeli");
}

#[test]
fn test_komutu_paket_disi_ve_paket_testlerini_calistirir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let root = workspace.join("target").join(format!(
        "huma_test_command_e2e_{}_{}",
        std::process::id(),
        nonce
    ));
    let package = root.join("paket");
    fs::create_dir_all(package.join("tests")).expect("Geçici dizinler oluşturulmalı");
    assert_success(&run_huma(&package, &["ilkle"]), "Paket ilkleme");
    fs::write(root.join("gecer_test.hb"), "\"Başarısız: 0\"'ı yazdır").expect("Test yazılmalı");
    // Paket testi modülünü paket kökünden çözmelidir.
    fs::write(package.join("yardimci.hb"), "deger = 0 olsun").expect("Modül yazılmalı");
    fs::write(
        package.join("tests/paket.hb"),
        "\"yardimci.hb\"'yi yükle\n(\"Başarısız: \" + deger)'i yazdır",
    )
    .expect("Paket testi yazılmalı");

    let passing = run_huma(&root, &["test", "."]);
    assert_success(&passing, "Geçen testler");
    let stdout = String::from_utf8_lossy(&passing.stdout);
    assert!(stdout.contains("Başarılı: 2"), "{stdout}");

    fs::write(root.join("kalir_test.hb"), "\"Başarısız: 1\"'i yazdır").expect("Test yazılmalı");
    let failing = run_huma(&root, &["test", "."]);
    assert!(
        !failing.status.success(),
        "Başarısız test raporu komutu başarısız kılmalı"
    );
    let stdout = String::from_utf8_lossy(&failing.stdout);
    assert!(stdout.contains("kalir_test.hb ... FAIL"), "{stdout}");
    fs::remove_file(root.join("kalir_test.hb")).expect("Test silinmeli");

    // Golden sözleşmesi: `.beklenen` tam stdout'u, `.hata` beklenen hatayı tanımlar.
    let golden = root.join("tests");
    fs::create_dir_all(&golden).expect("Golden dizini oluşturulmalı");
    fs::write(golden.join("cikti.hb"), "1'i yazdır").expect("Golden yazılmalı");
    fs::write(golden.join("cikti.beklenen"), "1\n").expect("Beklenen yazılmalı");
    fs::write(golden.join("hata.hb"), "(1 / 0)'ı yazdır").expect("Golden yazılmalı");
    fs::write(golden.join("hata.hata"), "Sıfıra bölme hatası").expect("Beklenen yazılmalı");
    let verified = run_huma(&root, &["test", "."]);
    assert_success(&verified, "Golden testler");
    let stdout = String::from_utf8_lossy(&verified.stdout);
    assert!(
        stdout.contains("cikti.hb ... OK (çıktı doğrulandı)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("hata.hb ... OK (çıktı doğrulandı)"),
        "{stdout}"
    );

    fs::write(golden.join("cikti.beklenen"), "2\n").expect("Beklenen yazılmalı");
    let mismatch = run_huma(&root, &["test", "."]);
    assert!(
        !mismatch.status.success(),
        "Çıktı uyuşmazlığı başarısız olmalı"
    );
    let stdout = String::from_utf8_lossy(&mismatch.stdout);
    assert!(stdout.contains("cikti.hb ... ERROR"), "{stdout}");
    fs::remove_dir_all(&root).expect("Geçici dizin temizlenmeli");
}

#[test]
fn bagimliliksiz_projede_kur_kilit_uretir_ve_proje_calisir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let project =
        workspace
            .join("target")
            .join(format!("huma_no_deps_e2e_{}_{}", std::process::id(), nonce));
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    // `ilkle` kullanmadan elle yazılmış, bağımlılıksız ve kilitsiz manifest.
    fs::write(
        project.join("huma.json"),
        r#"{
  "ad": "kilitsiz",
  "aciklama": "Kilitsiz test projesi",
  "yazar": "Test",
  "lisans": "MIT",
  "surum": "0.1.0",
  "giris": "ana.hb",
  "huma_surum": ">=0.6.0",
  "bagimliliklar": {},
  "betikler": { "baslat": "huma run ana.hb" }
}"#,
    )
    .expect("Manifest yazılmalı");
    fs::write(project.join("ana.hb"), "\"çalıştı\"'yı yazdır").expect("Giriş yazılmalı");

    let before = run_huma(&project, &["paket", "run", "baslat"]);
    assert!(!before.status.success(), "Kilitsiz proje çalışmamalı");
    let stderr = String::from_utf8_lossy(&before.stderr);
    assert!(stderr.contains("huma.lock zorunludur"), "{stderr}");

    assert_success(&run_huma(&project, &["kur"]), "Bağımlılıksız kurulum");
    assert!(
        project.join("huma.lock").is_file(),
        "kur kilit dosyası üretmeli"
    );
    let after = run_huma(&project, &["paket", "run", "baslat"]);
    assert_success(&after, "Kilitli proje");
    // stdout yalnız programın çıktısını taşımalı; betik bilgisi stderr'dedir.
    assert_eq!(String::from_utf8_lossy(&after.stdout), "çalıştı\n");
    assert!(String::from_utf8_lossy(&after.stderr).contains("baslat betiği çalıştırılıyor"));
    fs::remove_dir_all(&project).expect("Geçici proje temizlenmeli");
}

#[test]
fn yonetilen_calistirma_kilitten_sapan_kurulu_paketi_reddeder() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let project = workspace.join("target").join(format!(
        "huma_lock_integrity_e2e_{}_{}",
        std::process::id(),
        nonce
    ));
    fs::create_dir_all(&project).expect("Geçici proje dizini oluşturulmalı");
    assert_success(&run_huma(&project, &["ilkle"]), "Proje ilkleme");
    assert_success(
        &run_huma(&project, &["kur", "huma_sqlite", "--güvenilir"]),
        "Paket kurulumu",
    );
    assert_success(
        &run_huma(&project, &["paket", "run", "baslat"]),
        "Kilitle uyumlu proje",
    );

    // Kurulu paketin bir dosyası kilitten sonra değiştirilir.
    let package_dir = project.join("huma_modulleri/huma_sqlite");
    let entry = fs::read_dir(&package_dir)
        .expect("Paket dizini okunmalı")
        .map(|entry| entry.expect("Girdi okunmalı").path())
        .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("hb"))
        .expect("Pakette .hb dosyası olmalı");
    let mut source = fs::read_to_string(&entry).expect("Kaynak okunmalı");
    source.push_str("\n// kurcalandı\n");
    fs::write(&entry, source).expect("Kaynak yazılmalı");

    let tampered = run_huma(&project, &["paket", "run", "baslat"]);
    assert!(!tampered.status.success(), "Kurcalanmış paket çalışmamalı");
    let stderr = String::from_utf8_lossy(&tampered.stderr);
    assert!(stderr.contains("Bütünlük hatası"), "{stderr}");

    let entry = project
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| format!("{name}.hb"))
        .expect("Giriş adı üretilebilmeli");
    let direct_tampered = run_huma(&project, &["run", &entry]);
    assert!(
        !direct_tampered.status.success(),
        "Doğrudan çalıştırma da kurcalanmış paketi reddetmeli"
    );
    let direct_stderr = String::from_utf8_lossy(&direct_tampered.stderr);
    assert!(direct_stderr.contains("Bütünlük hatası"), "{direct_stderr}");
    fs::remove_dir_all(&project).expect("Geçici proje temizlenmeli");
}

#[test]
fn kaynak_alintili_tani_ve_oneri_gosterilir() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .expect("Workspace kökü bulunmalı")
        .to_path_buf();
    let dir =
        workspace
            .join("target")
            .join(format!("huma_diag_e2e_{}_{}", std::process::id(), nonce));
    fs::create_dir_all(&dir).expect("Geçici dizin oluşturulmalı");

    // Yazım hatası önerisi + kaynak alıntısı + NO_COLOR (renksiz çıktı) + zaman damgası yok
    fs::write(dir.join("oneri.hb"), "sayac = 10 olsun\nsayca'yı yazdır\n")
        .expect("Kaynak yazılmalı");
    let out = Command::new(env!("CARGO_BIN_EXE_huma"))
        .args(["run", "oneri.hb"])
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .output()
        .expect("Hüma CLI başlatılmalı");
    assert_eq!(out.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("hata[HUMA-RUNTIME-0001]:"), "{stderr}");
    assert!(stderr.contains("--> oneri.hb:2:1"), "{stderr}");
    assert!(stderr.contains("2 | sayca'yı yazdır"), "{stderr}");
    assert!(stderr.contains("^"), "{stderr}");
    assert!(
        stderr.contains("bunu mu demek istediniz: 'sayac'?"),
        "{stderr}"
    );
    assert!(!stderr.contains("\x1b["), "{stderr}");
    assert!(!stderr.contains("ERROR"), "{stderr}");

    // Derin özyinelemede katlanmış çağrı izi
    fs::write(
        dir.join("derin.hb"),
        "dal fonksiyon olsun {\n    dal()\n}\ndal()\n",
    )
    .expect("Kaynak yazılmalı");
    let deep = Command::new(env!("CARGO_BIN_EXE_huma"))
        .args(["run", "derin.hb"])
        .env("NO_COLOR", "1")
        .current_dir(&dir)
        .output()
        .expect("Hüma CLI başlatılmalı");
    assert_eq!(deep.status.code(), Some(4));
    let deep_stderr = String::from_utf8_lossy(&deep.stderr);
    assert!(deep_stderr.contains("×"), "{deep_stderr}");

    fs::remove_dir_all(&dir).expect("Geçici dizin temizlenmeli");
}
