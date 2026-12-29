# Hüma 0.6 Deneysel Kütüphane Envanteri

Bu belge yalnız depodaki mevcut deneysel giriş noktalarını listeler. Bunlar
kararlı kamu API'si değildir, gelecekteki kütüphane mimarisini belirlemez ve
çekirdek zemin kurulurken yeniden yazılabilir veya kaldırılabilir. Projenin
odağı yeni alan kütüphanesi eklemek değil [Mühendislik
Anayasası](docs/MUHENDISLIK_ANAYASASI.md) kapsamındaki genel amaçlı zemini
tamamlamaktır.

Mevcut `.hb` modülleri hâlâ deneysel envanterdir. Yeni native/haricî paketlerin
makinece okunabilir imza, etki ve hata kataloğu [HMI v1](docs/HMI.md) ile
tanımlanır; `huma paket api-kontrol` kırıcı değişiklikleri SemVer'e karşı sınar.

## Gömülü `lib/` kütüphaneleri

Bu dosyalar binary içine gömülür ve her dizinden yüklenebilir:

```huma
"matematik.hb"'yi yükle
```

| Dosya | Başlıca API |
|---|---|
| `matematik.hb` | `karesi`, `küpü`, `mutlak`, `kuvvet`, `yuvarla`, `faktöriyel`, `ebob`, `ekok`, `asal_mı` |
| `istatistik.hb` | `ortalama`, `en_büyük`, `en_küçük`, `varyans`, `standart_sapma` |
| `liste.hb` | `yazdır_liste`, `içeriyor_mu`, `ters_cevir`, `eşle`, `filtrele`, `indirge`, `dilimle` |
| `dizgi.hb` | `büyük_mü`, `küçük_mü`, `boşluk_mu`, başlangıç/bitiş uyumluluk adları |
| `dosya.hb` | `güvenli_oku`, `satırlara_ayır` |
| `rastgele.hb` | `r_tamsayı`, `r_seç`, `r_karıştır` |
| `renkler.hb` | terminal renk sabitleri, `renkli_yaz`, `başarı_yaz`, `uyarı_yaz`, `hata_yaz` |
| `zaman.hb` | `beklet`, `kronometre_başlat`, `kronometre_bitir` |
| `birim_test.hb` | `test_et`, `iddia_et`, `test_raporu` |

Yaygın Rust yerleşikleri arasında `uzunluk`, `listeye_ekle`, `içeriyor`,
`sırala`, `ters_çevir`, `anahtarlar`, `değerler`, `anahtar_sil`,
`anahtar_var_mı`, `kırp`, `soldan_kırp`, `sağdan_kırp`, `konum`, `alt_metin`,
`böl`, `birleştir`, `küçük_harf`, `büyük_harf`, `hata_fırlat` ve JSON bulunur.
Dosya/dizin/CSV/JSONL (`huma-stdlib-file`: `dosya_oku`, `dosya_yaz`,
`dosya_var_mı`, `dosya_sil`, `dizin_listele`, `dizin_mi`, `dizin_oluştur`),
ağ, süreç, SQLite ve native sınırları ayrı crate'lerde yaşar. Kayıtlı
yerleşikler argüman sayısını/türünü, sayısal sonluluğu ve işlemine uygun boyut
sınırlarını doğrular; geçersiz girdi yakalanabilir `Hata` üretir. Koleksiyon
veya dış kaynak kullanılan kod yine de bu hatayı ele almalıdır.

## `huma_modulleri/` paketleri

### Sistem modülleri

- `ag_istekleri`: HTTP istemci sarmalayıcıları
- `huma_sunucu`: HTTP sunucu sarmalayıcıları (`getir`, `gönder`, `güncelle`, `sil`, `baslat`, `baslat_adres`, `kapat`, `durum_metin`, 404/405 yanıtları; ayrı çok iş parçacıklı çalışma zamanında sürülür)
- `huma_sqlite`: SQLite bağlantı ve parametreli sorgu API’si (`kur`, `yürüt`, `yürüt_parametreli`, `sorgula`, `sorgula_parametreli`, `kapat`)

Bu modüller ilgili CLI yeteneği verilmeden dış kaynağa erişemez. Yetenek adları:
`dosya-okuma`, `dosya-yazma`, `ağ-istemci`, `ağ-sunucu`, `süreç`, `ffi` ve
`veritabanı`. Bu model en az ayrıcalık denetimidir; işletim sistemi
sandbox’ı değildir.

Açılan yaşam döngülü kaynaklar açıkça kapatılmalıdır: SQLite bağlantıları
`dahili_sql_kapat`, HTTP sunucuları `dahili_sunucu_kapat`, HMI modülleri
`hmi_kapat`, güvenilir süreç içi FFI kitaplıkları `ffi_boşalt` kullanır. Sunucu,
bağlantı ve modül tabloları ayrıca sabit eşzamanlı kaynak sınırlarına sahiptir.

Genel native kütüphane yolu `hmi_başlat`, `hmi_çağır` ve `hmi_kapat` ile ayrı
süreçte çalışan HMI'dır. Eski süreç içi FFI yalnız açık `f64()`, `f64(f64)` ve
`f64(f64,f64)` imzalarını kabul eder; varsayılan kayıtlı değildir ve hem `ffi`
yeteneği hem `--güvenilir-süreç-içi-ffi` gerektirir. Yanlış ABI ev sahibi süreci
çökertebildiğinden dağıtılan kütüphaneler bu yolu kullanmamalıdır.
