//! Gömülü Hüma kaynak envanteri.
//!
//! Kütüphane API'leri henüz kararlı değildir; bu paket yalnız kaynakların
//! runtime ve araçlardan bağımsız bir sınırda taşınmasını sağlar.

/// Çekirdek çalışma zamanı yerleşikleri: `(ad, kısa_özet)`.
///
/// LSP ve diğer araçlar `huma-runtime` bağımlılığı almadan bu sabit tabloyu
/// kullanabilir.
pub const CORE_BUILTINS: &[(&str, &str)] = &[
    ("Boş", "Boş değer sabiti"),
    ("alt_metin", "Metinden karakter indeksli alt metin alır"),
    ("anahtar_sil", "Sözlükten anahtarı siler (1/0)"),
    ("anahtar_var_mı", "Sözlükte anahtar var mı denetler (1/0)"),
    ("anahtarlar", "Sözlüğün sıralı anahtar listesini döndürür"),
    ("argümanlar", "Komut satırı argümanlarını listeler"),
    (
        "ascii_kodu",
        "Tek karakterin sayısal kod noktasını döndürür",
    ),
    ("bayt_metin", "Metni UTF-8 bayt dizisine çevirir"),
    ("başlıyor_mu", "Metin verilen önekle başlıyor mu denetler"),
    ("birleştir", "Listeyi ayırıcıyla metin olarak birleştirir"),
    ("bitiyor_mu", "Metin verilen sonekle bitiyor mu denetler"),
    ("boş", "Boş değer sabiti"),
    ("böl", "Metni ayırıcıya göre böler"),
    ("büyük_harf", "Metni büyük harfe çevirir"),
    ("cos", "Radyan cinsinden kosinüs"),
    ("değer_al", "Sözlük veya nesneden anahtar değerini okur"),
    ("değer_ata", "Sözlük veya nesneye anahtar değeri yazar"),
    ("değerler", "Sözlüğün sıralı anahtarlara göre değer listesi"),
    ("değiştir", "Metindeki tüm eşleşmeleri değiştirir"),
    (
        "dizi_dilim",
        "Listedeki [başlangıç, bitiş) dilimini döndürür",
    ),
    ("exp", "Doğal üstel fonksiyon (e^x)"),
    (
        "hata_fırlat",
        "Yakalanabilir çalışma zamanı hatası fırlatır",
    ),
    ("hızlı_içeriyor", "Koleksiyonda öğe arar (1/0)"),
    ("işaret", "Sayının işaretini (-1, 0, 1) döndürür"),
    ("içeriyor", "Metin, liste veya sözlükte üyelik denetimi"),
    ("karakterden", "Sayısal kod noktasından karakter üretir"),
    ("karekök", "Sayısal karekök"),
    ("klamp", "Sayıyı [min, maks] aralığına sınırlar"),
    (
        "konum",
        "Alt metnin ilk karakter indeksini veya -1 döndürür",
    ),
    ("küçük_harf", "Metni küçük harfe çevirir"),
    ("kırp", "Metnin başındaki ve sonundaki boşlukları siler"),
    ("listeye_ekle", "Öğesi eklenmiş yeni liste döndürür"),
    ("ln", "Doğal logaritma"),
    ("log10", "10 tabanında logaritma"),
    ("log2", "2 tabanında logaritma"),
    ("metin_bayt", "UTF-8 bayt listesini metne çevirir"),
    ("metin_hash", "Metnin özet değerini döndürür"),
    ("metin_sablon", "Şablondaki yer tutucuları doldurur"),
    ("metinden_nesneye", "JSON metnini Hüma değerine ayrıştırır"),
    ("metne_çevir", "Değeri metne çevirir"),
    ("mutlak_sayı", "Sayının mutlak değeri"),
    ("nesneden_metine", "Hüma değerini JSON metnine dönüştürür"),
    ("oku", "Standart girdiden bir satır okur"),
    ("ortam_değişkeni", "Ortam değişkeninin değerini okur"),
    ("rastgele", "0..1 aralığında rastgele sayı"),
    ("rastgele_tamsayi", "[alt, üst] aralığında rastgele tamsayı"),
    (
        "rastgele_tohum_ata",
        "Rastgele sayı üreteci tohumunu ayarlar",
    ),
    ("regex_bol", "Metni düzenli ifadeye göre böler"),
    ("regex_bul", "İlk düzenli ifade eşleşmesini döndürür"),
    ("regex_bul_tum", "Tüm düzenli ifade eşleşmelerini döndürür"),
    ("regex_degistir", "Düzenli ifade eşleşmelerini değiştirir"),
    (
        "regex_eslestir",
        "Metin düzenli ifadeyle eşleşiyor mu denetler",
    ),
    ("sayıya_çevir", "Metni sonlu sayıya çevirir"),
    ("sağdan_kırp", "Metnin sonundaki boşlukları siler"),
    ("sin", "Radyan cinsinden sinüs"),
    ("soldan_kırp", "Metnin başındaki boşlukları siler"),
    ("sonlu_mu", "Değer sonlu sayı mı denetler"),
    (
        "sırala",
        "Sayı veya metin listesini sıralayarak yeni liste döndürür",
    ),
    ("taban_sayı", "Aşağı yuvarlama (floor)"),
    ("tan", "Radyan cinsinden tanjant"),
    ("tavan", "Yukarı yuvarlama (ceil)"),
    ("tekrar_sayısı", "Alt metnin kaç kez geçtiğini sayar"),
    ("ters_çevir", "Liste veya metni tersine çevirir"),
    ("tipi", "Değerin tür adını döndürür"),
    ("unicode_normalize", "Metni Unicode NFC biçimine getirir"),
    ("uyut", "Verilen süre kadar bekler"),
    ("uzunluk", "Metin, bayt, liste veya sözlük uzunluğu"),
    ("zaman", "Unix zaman damgası (saniye)"),
    ("üs", "Üs alma işlemi (a^b)"),
];

pub fn get_lib_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("birim_test.hb", include_str!("../../../lib/birim_test.hb")),
        ("dizgi.hb", include_str!("../../../lib/dizgi.hb")),
        ("dosya.hb", include_str!("../../../lib/dosya.hb")),
        ("istatistik.hb", include_str!("../../../lib/istatistik.hb")),
        ("liste.hb", include_str!("../../../lib/liste.hb")),
        ("matematik.hb", include_str!("../../../lib/matematik.hb")),
        ("rastgele.hb", include_str!("../../../lib/rastgele.hb")),
        ("renkler.hb", include_str!("../../../lib/renkler.hb")),
        ("zaman.hb", include_str!("../../../lib/zaman.hb")),
    ]
}
