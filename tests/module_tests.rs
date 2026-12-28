// Çekirdek modül sistemi ve yerleşik kütüphane doğrulama testleri.
//
// Bu testler modüllerin yalnızca ayrıştırılmasını değil, gerçek çağrılarla
// çalışmasını da doğrular.

use huma::interpreter::Yorumlayici;
use huma::lexer::Lexer;
use huma::parser::Parser;
use huma_core as huma;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Proje kökünü döndürür (huma-lang dizini).
fn proje_koku() -> PathBuf {
    // crate manifest dizininden 3 üst → workspace kökü
    let manifest = env!("CARGO_MANIFEST_DIR");
    PathBuf::from(manifest)
        .parent()
        .unwrap() // crates/
        .parent()
        .unwrap() // huma-lang/
        .to_path_buf()
}

/// Verilen kök dizin ve kaynak kodu ile yorumlayıcıyı çalıştırır.
/// `extra_yollar` listesi ek arama yolları ekler (modül dosyaları için).
fn eval_with_paths(kod: &str, extra_yollar: Vec<String>) -> (String, bool) {
    let _capability_guard = huma::capability::install(huma::capability::CapabilitySet::allow_all())
        .expect("Test yetenekleri kurulmalı");
    let buf = Rc::new(RefCell::new(String::new()));
    let mut yorumlayici = Yorumlayici::new().with_output_buffer(Rc::clone(&buf));
    huma::file::kayit_et(&mut yorumlayici.global_degiskenler);
    huma::sqlite::kayit_et(&mut yorumlayici.global_degiskenler);
    for yol in extra_yollar {
        yorumlayici.arama_yolları.insert(0, yol);
    }
    let lx = Lexer::new(kod);
    let mut p = Parser::new(lx);
    let (prog, diagnostics) = p.parse_program_with_diagnostics();
    if let Some(first) = diagnostics.into_iter().next() {
        return (first.to_string(), true);
    }
    let runtime_result = yorumlayici.yorumla_kontrollu(prog);
    let out = buf.borrow().clone();
    match runtime_result {
        Ok(()) => (out, false),
        Err(error) => (format!("{}{}", out, error), true),
    }
}

fn gecici_modul_dizini(test_adi: &str) -> PathBuf {
    let benzersiz = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("Sistem saati Unix epoch sonrasında olmalı")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "huma_modul_test_{}_{}_{}",
        test_adi,
        std::process::id(),
        benzersiz
    ));
    std::fs::create_dir_all(&path).expect("Geçici modül dizini oluşturulmalı");
    path
}

#[test]
fn ad_alanli_modul_yalniz_acik_dis_aktarimlari_gosterir() {
    let root = gecici_modul_dizini("ad_alani");
    let module_path = root.join("hesap.hb");
    std::fs::write(
        &module_path,
        r#"
            gizli = 40 olsun
            durum = {"sayac": 0} olsun

            topla fonksiyon olsun deger alsın {
                gizli + deger'i döndür
            }
            artır fonksiyon olsun {
                durum["sayac"] = durum["sayac"] + 1 olsun
                durum["sayac"]'ı döndür
            }

            topla'yı dışa aktar
            artır'ı dışa aktar
        "#,
    )
    .expect("Geçici modül yazılmalı");

    let source = r#"
        yükle "hesap.hb" olarak hesap
        hesap'ın topla(2)'yi yazdır
        hesap'ın artır()'ı yazdır
        hesap'ın artır()'ı yazdır
        hesap'ın gizli'yi yazdır
    "#;
    let (output, failed) = eval_with_paths(source, vec![root.to_string_lossy().to_string()]);
    assert!(!failed, "{output}");
    assert_eq!(output, "42\n1\n2\nBoş\n");

    std::fs::remove_dir_all(root).expect("Geçici modül dizini temizlenmeli");
}

#[test]
fn dis_a_aktar_modul_disinda_reddedilir() {
    let (output, failed) = eval_with_paths("deger = 1 olsun\ndeger'i dışa aktar", Vec::new());
    assert!(failed);
    assert!(output.contains("yalnızca yüklenen bir modül"));
}

#[test]
fn sqlite_sorgu_ve_hata_akisi_calisir() {
    let kod = r#"
        id = dahili_sql_bağlan(":memory:") olsun
        dahili_sql_yürüt(id, "CREATE TABLE kisiler (ad TEXT NOT NULL)") olsun
        dahili_sql_yürüt(id, "INSERT INTO kisiler (ad) VALUES ('Hüma')") olsun
        satirlar = dahili_sql_sorgula(id, "SELECT ad FROM kisiler") olsun
        satirlar[0]["ad"]'ı yazdır

        dene {
            dahili_sql_yürüt(id, "GEÇERSİZ SQL") olsun
        } yakala sorun {
            "SQL hatası yakalandı"'yı yazdır
        }
    "#;
    let (cikti, hata_var) = eval_with_paths(kod, vec![]);
    assert!(!hata_var, "SQLite akışı çalışmadı:\n{}", cikti);
    assert_eq!(cikti.trim(), "Hüma\nSQL hatası yakalandı");
}

/// Dosya I/O başarısızlığı boş değere dönüşmek yerine yakalanabilir hata üretmeli.
#[test]
fn dosya_okuma_hatasi_yakalanabilir() {
    let kod = r#"
        dene {
            dosya_oku("/__huma_var_olmayan_dizin__/yok.txt") olsun
        } yakala sorun {
            "dosya hatası yakalandı"'yı yazdır
        }
    "#;
    let (cikti, hata_var) = eval_with_paths(kod, vec![]);
    assert!(!hata_var, "Dosya hatası yakalanamadı:\n{}", cikti);
    assert_eq!(cikti.trim(), "dosya hatası yakalandı");
}

// ══════════════════════════════════════════════════════════════════════════════
// Interpreter durum testleri — modül yükleme sonrası sağlık kontrolü
// ══════════════════════════════════════════════════════════════════════════════

/// Modül yükledikten sonra yorumlayıcı temel işlemlere devam edebilmeli.
#[test]
fn yorumlayici_modul_sonrasi_devam_edebilir() {
    let dizin = gecici_modul_dizini("devam");
    std::fs::write(dizin.join("sabit.hb"), "deger = 10 olsun\n").expect("Modül yazılmalı");

    let kod = r#"
        yükle "sabit.hb"
        x = 42 olsun
        (x + deger)'i yazdır
    "#;
    let (cikti, hata_var) = eval_with_paths(kod, vec![dizin.to_string_lossy().to_string()]);
    std::fs::remove_dir_all(&dizin).expect("Geçici modül dizini temizlenmeli");
    assert!(!hata_var, "Modül yükleme sonrası hata oluştu:\n{}", cikti);
    assert_eq!(cikti, "52\n");
}
#[test]
fn ayni_modul_farkli_goreli_yollardan_bir_kez_yuklenir() {
    let dizin = gecici_modul_dizini("kanonik");
    std::fs::write(dizin.join("tek.hb"), r#""yalnız bir kez"'i yazdır"#).expect("Modül yazılmalı");

    let kod = r#"
        yükle "tek.hb"
        yükle "./tek.hb"
    "#;
    let (cikti, hata_var) = eval_with_paths(kod, vec![dizin.to_string_lossy().to_string()]);
    assert!(!hata_var, "Kanonik modül yükleme başarısız: {cikti}");
    assert_eq!(cikti, "yalnız bir kez\n");

    std::fs::remove_dir_all(dizin).expect("Geçici modül dizini temizlenmeli");
}

#[test]
fn dongusel_modul_yukleme_acik_hata_verir() {
    let dizin = gecici_modul_dizini("dongu");
    std::fs::write(dizin.join("a.hb"), r#"yükle "b.hb""#).expect("a modülü yazılmalı");
    std::fs::write(dizin.join("b.hb"), r#"yükle "a.hb""#).expect("b modülü yazılmalı");

    let (cikti, hata_var) =
        eval_with_paths(r#"yükle "a.hb""#, vec![dizin.to_string_lossy().to_string()]);
    assert!(hata_var, "Döngüsel modül yükleme reddedilmeliydi");
    assert!(cikti.contains("Döngüsel modül yükleme"));

    std::fs::remove_dir_all(dizin).expect("Geçici modül dizini temizlenmeli");
}

#[test]
fn basarisiz_modul_duzeltildikten_sonra_yeniden_yuklenebilir() {
    let dizin = gecici_modul_dizini("yeniden");
    let modul = dizin.join("duzelt.hb");
    std::fs::write(&modul, "bu =").expect("Bozuk modül yazılmalı");

    let output = Rc::new(RefCell::new(String::new()));
    let mut yorumlayici = Yorumlayici::new().with_output_buffer(Rc::clone(&output));
    yorumlayici
        .arama_yolları
        .insert(0, dizin.to_string_lossy().to_string());

    let mut parser = Parser::new(Lexer::new(r#"yükle "duzelt.hb""#));
    let (program, diagnostics) = parser.parse_program_with_diagnostics();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(yorumlayici.yorumla_kontrollu(program).is_err());
    assert!(
        yorumlayici.yuklenen_dosyalar.is_empty(),
        "Başarısız modül yüklenmiş sayılmamalı"
    );

    std::fs::write(&modul, r#""düzeltildi"'yi yazdır"#).expect("Modül düzeltilmeli");
    let mut parser = Parser::new(Lexer::new(r#"yükle "duzelt.hb""#));
    let (program, diagnostics) = parser.parse_program_with_diagnostics();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    yorumlayici
        .yorumla_kontrollu(program)
        .expect("Düzeltilen modül yeniden yüklenebilmeli");
    assert_eq!(output.borrow().as_str(), "düzeltildi\n");

    std::fs::remove_dir_all(dizin).expect("Geçici modül dizini temizlenmeli");
}

/// REGRESYON: `güvenli_oku` gövdesi (`yol'u dosya_oku döndür`) üç ayrı atılan
/// ifadeye ayrışıyordu; fonksiyon dosyayı okumadan `boş` döndürüyordu.
#[test]
fn lib_dosya_guvenli_oku_icerigi_dondurur() {
    let dizin = gecici_modul_dizini("guvenli_oku");
    let dosya = dizin.join("veri.txt");
    std::fs::write(&dosya, "merhaba").expect("Test dosyası yazılmalı");
    let lib = proje_koku().join("lib").to_string_lossy().to_string();
    let kod = format!(
        "yükle \"dosya.hb\"\ngüvenli_oku({:?})'yu yazdır\ngüvenli_oku({:?})'yu yazdır\n",
        dosya.to_string_lossy(),
        dizin.join("yok.txt").to_string_lossy()
    );
    let (cikti, hata_var) = eval_with_paths(&kod, vec![lib]);
    assert!(!hata_var, "{cikti}");
    let satirlar: Vec<&str> = cikti.lines().collect();
    assert_eq!(satirlar[0], "merhaba", "{cikti}");
    assert!(
        satirlar[1].contains("[HATA]") && satirlar[1].contains("yok.txt"),
        "{cikti}"
    );
    assert_eq!(satirlar[2], "", "{cikti}");
    std::fs::remove_dir_all(&dizin).expect("Geçici dizin temizlenmeli");
}

/// REGRESYON: `beklet` hiç uyumuyordu; `kronometre_bitir` yalnız " saniye"
/// parçasını renkli yazıyordu.
#[test]
fn lib_zaman_beklet_uyur_ve_kronometre_tum_iletiyi_yazar() {
    let lib = proje_koku().join("lib").to_string_lossy().to_string();
    let kod = "yükle \"zaman.hb\"\nb = kronometre_başlat() olsun\nbeklet(0.05) olsun\nf = kronometre_bitir(b) olsun\n(f >= 0.04)'ı yazdır\n";
    let (cikti, hata_var) = eval_with_paths(kod, vec![lib]);
    assert!(!hata_var, "{cikti}");
    let satirlar: Vec<&str> = cikti.lines().collect();
    assert!(satirlar[0].contains("Geçen süre: "), "{cikti}");
    assert!(satirlar[0].contains(" saniye"), "{cikti}");
    assert_eq!(satirlar[1], "1", "{cikti}");
}

#[test]
fn huma_sunucu_rotalar_405_404_ve_kapatma_calisir() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    let probe = TcpListener::bind("127.0.0.1:0").expect("Boş port bulunmalı");
    let port = probe.local_addr().expect("Yerel adres okunmalı").port();
    drop(probe);

    let client = std::thread::spawn(move || {
        let mut responses = Vec::new();
        for (method, path, body) in [
            ("GET", "/oge", ""),
            ("POST", "/oge", "ekle"),
            ("PUT", "/oge", "guncelle"),
            ("DELETE", "/oge", ""),
            ("PATCH", "/oge", ""),
            ("GET", "/yok", ""),
            ("GET", "/kapat", ""),
        ] {
            let mut stream = loop {
                match TcpStream::connect(("127.0.0.1", port)) {
                    Ok(stream) => break stream,
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("Okuma zaman aşımı ayarlanmalı");
            let request = format!(
                "{method} {path} HTTP/1.1\r\nHost: yerel\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(request.as_bytes())
                .expect("İstek yazılmalı");
            let mut response = String::new();
            stream
                .read_to_string(&mut response)
                .expect("Yanıt okunmalı");
            responses.push(response);
        }
        responses
    });

    let moduller = proje_koku()
        .join("huma_modulleri")
        .to_string_lossy()
        .to_string();
    let kod = format!(
        r#"
yükle "huma_sunucu"
sunucu = Sunucu() olsun
sunucu.kur({port})
sunucu.getir("/oge", fonksiyon olsun istek, cevap alsın {{
    cevap.metin("get-ok")
}})
sunucu.gönder("/oge", fonksiyon olsun istek, cevap alsın {{
    cevap.metin("post:" + istek.gövde)
}})
sunucu.güncelle("/oge", fonksiyon olsun istek, cevap alsın {{
    cevap.durum_metin(202, "put:" + istek.gövde)
}})
sunucu.sil("/oge", fonksiyon olsun istek, cevap alsın {{
    cevap.metin("delete-ok")
}})
sunucu.getir("/kapat", fonksiyon olsun istek, cevap alsın {{
    cevap.metin("kapatildi")
    sunucu.kapat()
}})
sunucu.baslat()'ı yazdır
"#
    );

    let _capability_guard = huma::capability::install(huma::capability::CapabilitySet::allow_all())
        .expect("Test yetenekleri kurulmalı");
    let buf = Rc::new(RefCell::new(String::new()));
    let mut yorumlayici = Yorumlayici::new().with_output_buffer(Rc::clone(&buf));
    huma::net::yorumlayiciyi_yapilandir(&mut yorumlayici);
    yorumlayici.arama_yolları.insert(0, moduller);
    let mut parser = Parser::new(Lexer::new(&kod));
    let (program, diagnostics) = parser.parse_program_with_diagnostics();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    yorumlayici
        .yorumla_kontrollu(program)
        .expect("huma_sunucu E2E akışı başarıyla tamamlanmalı");

    let responses = client.join().expect("İstemci iş parçacığı paniklememeli");
    assert!(responses[0].starts_with("HTTP/1.1 200") && responses[0].ends_with("get-ok"));
    assert!(responses[1].starts_with("HTTP/1.1 200") && responses[1].ends_with("post:ekle"));
    assert!(responses[2].starts_with("HTTP/1.1 202") && responses[2].ends_with("put:guncelle"));
    assert!(responses[3].starts_with("HTTP/1.1 200") && responses[3].ends_with("delete-ok"));
    assert!(responses[4].starts_with("HTTP/1.1 405"), "{}", responses[4]);
    assert!(responses[5].starts_with("HTTP/1.1 404"), "{}", responses[5]);
    assert!(responses[6].starts_with("HTTP/1.1 200") && responses[6].ends_with("kapatildi"));
    assert!(buf.borrow().trim().ends_with('1'), "{}", buf.borrow());
}

#[test]
fn huma_sqlite_parametreli_sorgular_ve_kapatma_calisir() {
    let moduller = proje_koku()
        .join("huma_modulleri")
        .to_string_lossy()
        .to_string();
    let kod = r#"
yükle "huma_sqlite"
vt = Veritabanı() olsun
vt.kur(":memory:")
vt.yürüt("CREATE TABLE notlar (id INTEGER PRIMARY KEY, baslik TEXT, puan REAL, aciklama TEXT)") olsun
saldiri = "a'); DROP TABLE notlar; --" olsun
vt.yürüt_parametreli("INSERT INTO notlar (baslik, puan, aciklama) VALUES (?1, ?2, ?3)", [saldiri, 4.5, boş]) olsun
satirlar = vt.sorgula_parametreli("SELECT baslik, puan, aciklama FROM notlar WHERE baslik = ?1", [saldiri]) olsun
uzunluk(satirlar)'ı yazdır
satirlar[0].baslik'i yazdır
satirlar[0].puan'ı yazdır
satirlar[0].aciklama'yı yazdır
vt.kapat()'ı yazdır
vt.kapat()'ı yazdır
"#;
    let (cikti, hata_var) = eval_with_paths(kod, vec![moduller]);
    assert!(!hata_var, "{cikti}");
    assert_eq!(cikti, "1\na'); DROP TABLE notlar; --\n4.5\nBoş\n1\n0\n");
}
