use huma_core::ast::{Ifade, Komut};
use huma_core::lexer::Lexer;
use huma_core::parser::Parser;

fn parse_ok(source: &str) -> Vec<Komut> {
    let mut parser = Parser::new(Lexer::new(source));
    let (program, diagnostics) = parser.parse_program_with_diagnostics();
    assert!(
        diagnostics.is_empty(),
        "Geçerli EBNF örneği ayrıştırılamadı:\n{source}\nTanılar: {diagnostics:?}"
    );
    program
}

fn parse_err(source: &str) -> String {
    let mut parser = Parser::new(Lexer::new(source));
    let (_, diagnostics) = parser.parse_program_with_diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "Geçersiz EBNF örneği reddedilmedi:\n{source}"
    );
    diagnostics
        .into_iter()
        .map(|d| d.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ebnf_tum_komut_kurallari_ayristirilir() {
    let samples = [
        // fonksiyon-tanımı, parametreler, anonim-fonksiyon
        "topla fonksiyon olsun a, b alsın { (a + b)'yi döndür }",
        "selam fonksiyon olsun { \"merhaba\"'yı yazdır }",
        "f = fonksiyon olsun x alsın { x * 2'yi döndür } olsun",
        "g = fonksiyon olsun { 1'i döndür } olsun",
        // sınıf-tanımı, eski-liste-tanımı
        "Sayac sınıf olsun { deger = 0 olsun; oku fonksiyon olsun { kendisi'nin deger'i döndür } }",
        "veriler liste olsun",
        "veriler liste olsun;",
        // atama: tanımlayıcı, alan, indeks, kendisi ilgi-eki
        "x = 1 olsun",
        "nesne.alan = 2 olsun",
        "dizi[0] = 3 olsun",
        "Sınıf sınıf olsun { kur fonksiyon olsun { kendisi'nin değer'i = 4 olsun } }",
        // yazdırma & dönüş (önek ve sonek)
        "yazdır 1",
        "1'i yazdır;",
        "f fonksiyon olsun { döndür 1 }",
        "f fonksiyon olsun { 1'i döndür; }",
        // koşul, soru-eki, yoksa, yoksa koşul
        "x > 0 ise { 1'i yazdır }",
        "x > 0 mı ise { 1'i yazdır } yoksa x = 0 ise { 0'ı yazdır } yoksa { (-1)'i yazdır }",
        "a = 1 mi ise { 1'i yazdır }",
        "a = 1 mu ise { 1'i yazdır }",
        "a = 1 mü ise { 1'i yazdır }",
        // süre-döngüsü
        "x < 3 olduğu sürece { x = x + 1 olsun }",
        // aralık-döngüsü
        "i = 1'den 5'e kadar { i'yi yazdır }",
        "i = 1'den 5'e { i'yi yazdır }",
        "i = 1'den 5 { i'yi yazdır }",
        // her-döngüsü
        "her eleman [1, 2, 3] için { eleman'ı yazdır }",
        // liste-ekleme & liste-çıkarma
        "dizi'ye 4'ü ekle",
        "dizi[4] ekle",
        "dizi'den 4'ü çıkar",
        "dizi[4] çıkar",
        // deneme & yakala
        "dene { 1 / 0'ı yazdır } yakala { 0'ı yazdır }",
        "dene { 1 / 0'ı yazdır } yakala hata { hata'yı yazdır }",
        "dene { 1 / 0'ı yazdır } yakala e { e'yi yazdır }",
        // yükleme & dışa-aktarım
        "yükle \"matematik.hb\"",
        "yükle \"matematik.hb\" olarak mat;",
        "\"matematik.hb\"'yi yükle",
        "değer = 1 olsun\ndeğer'i dışa aktar;",
        // devam, kır, ifade olsun, çağrı-komutu
        "1 olduğu sürece { devam; kır }",
        "42 olsun",
        "selam()",
        "bekle getir()",
    ];

    for sample in samples {
        let program = parse_ok(sample);
        assert!(
            !program.is_empty(),
            "Örnek en az bir komut üretmeli: {sample}"
        );
    }
}

#[test]
fn ebnf_tum_ifade_ve_art_islem_kurallari_ayristirilir() {
    let samples = [
        // öncelik zinciri ve operatörler
        "sonuc = 1 + 2 * 3 - 4 / 2 % 2 olsun",
        "mantik = değil doğru veya yanlış ve 1 == 1 ve 2 = 2 ve 3 != 4 olsun",
        "karsilastirma = (1 < 2) ve (2 <= 2) ve (3 > 1) ve (3 >= 3) olsun",
        "tekli = -(bekle istek()) olsun",
        // art-işlem biçimleri
        "a = f(1, 2) olsun",
        "b = dizi[0] olsun",
        "c = nesne.alan olsun",
        "d = dizi'nin uzunluğu olsun",
        "e = dizi uzunluğu olsun",
        "g = nesne'nin ad'ı olsun",
        "h = 1 ile 2'yi topla çağır olsun",
        "k = 1 ile 2 ve 3'ü topla olsun",
        // temel ve literaller
        "s1 = 0 olsun",
        "s2 = 3.14 olsun",
        "s3 = 1.25e-3 olsun",
        "s4 = 2E+4 olsun",
        "m = \"merhaba\\n\\r\\t\\\\\\\"\\x41\" olsun",
        "l = [1, 2, \"üç\"] olsun",
        "soz = {\"a\": 1, \"b\": [2, 3]} olsun",
        "bos_soz = {} olsun",
    ];

    for sample in samples {
        parse_ok(sample);
    }
}

fn unwrap_konumlu(komut: &Komut) -> &Komut {
    match komut {
        Komut::Konumlu { komut, .. } => unwrap_konumlu(komut),
        other => other,
    }
}

#[test]
fn ebnf_operator_onceligi_dogru_agac_uretir() {
    let program = parse_ok("x = 1 + 2 * 3 olsun");
    let Komut::DegiskenTanimla { deger, .. } = unwrap_konumlu(&program[0]) else {
        panic!("Atama bekleniyordu: {:?}", program[0]);
    };
    let Ifade::IkiliIslem { sol, operator, sag } = deger else {
        panic!("İkili ifade bekleniyordu: {deger:?}");
    };
    assert_eq!(format!("{operator:?}"), "Arti");
    assert!(matches!(sol.as_ref(), Ifade::Sayi(n) if (n - 1.0).abs() < f64::EPSILON));
    assert!(matches!(sag.as_ref(), Ifade::IkiliIslem { .. }));
}

#[test]
fn ebnf_yeni_satir_sonek_komutunu_onceki_ifadeye_baglamaz() {
    let source = "a = 1 olsun\na'yı yazdır\n";
    let program = parse_ok(source);
    assert_eq!(program.len(), 2);

    // Yeni satırdaki yazdır tek başına önek komutu olarak ayrıştırılmalı.
    let source_prefix = "f()\nyazdır 1\n";
    let program_prefix = parse_ok(source_prefix);
    assert_eq!(program_prefix.len(), 2);
    assert!(matches!(
        unwrap_konumlu(&program_prefix[1]),
        Komut::YazdirKomutu(_)
    ));
}

#[test]
fn ebnf_gecersiz_yapilar_reddedilir() {
    let invalid = [
        ("x = 1", "olsun"),
        ("1 + 2", "değeri"),
        ("devam", "döngü"),
        ("kır", "döngü"),
        ("her x [1, 2] { x'i yazdır }", "için"),
        ("i = 1 5 { i'yi yazdır }", "olsun"),
        ("doğru = 1 olsun", ""),
        ("sayı'foo yazdır", ""),
        ("elma'ye yazdır", ""),
        ("masa'de yazdır", ""),
        ("\"\\z\"'yi yazdır", ""),
        ("f fonksiyon { 1'i döndür }", ""),
        ("x > 0 ise { 1'i yazdır", ""),
    ];

    for (source, expected_fragment) in invalid {
        let error = parse_err(source);
        if !expected_fragment.is_empty() {
            assert!(
                error
                    .to_lowercase()
                    .contains(&expected_fragment.to_lowercase()),
                "Beklenen parça '{expected_fragment}' bulunamadı.\nKaynak: {source}\nHata: {error}"
            );
        }
    }
}
