// ═══════════════════════════════════════════════════════════════════
// dosya.hb — Hüma Dosya İşlemleri
// Sürüm: 1.1.0
// Yazar: Egehan KAHRAMAN
// ═══════════════════════════════════════════════════════════════════
//
// Rust Built-in Bağımlılıklar:
//   - dosya_oku(yol)           → dosya içeriğini okur
//   - dosya_yaz(yol, içerik)   → dosyaya yazar
//   - dosya_var_mı(yol)        → 1 veya 0 döndürür
//   - dosya_sil(yol)           → dosyayı siler
//   - dizin_listele(yol)       → sıralı girdi adları listesi döndürür
//   - dizin_mi(yol)            → dizinse 1, değilse 0 döndürür
//   - dizin_oluştur(yol)       → dizini (ara dizinlerle) oluşturur
// ═══════════════════════════════════════════════════════════════════

"renkler.hb"'yi yükle

// NOT: dosya_var_mı() Rust built-in olarak sağlanır.

güvenli_oku fonksiyon olsun yol alsın {
    dene {
        dosya_oku(yol)'u döndür
    } yakala sorun {
        hata_yaz("Dosya okunamadı: " + yol)
        ""'yi döndür
    }
}

satırlara_ayır fonksiyon olsun metin alsın {
    satırlar = [] olsun
    gecici = "" olsun
    boy = metin'in uzunluğu olsun
    boy = 0 ise { satırlar'ı döndür }
    
    i = 0'dan (boy - 1)'e kadar {
        c = metin[i] olsun
        (c = "\n") ise {
            satırlar'a gecici'yi ekle
            gecici = "" olsun
        } yoksa {
            (c != "\r") ise {
                gecici = gecici + c olsun
            }
        }
    }
    gecici'nin uzunluğu > 0 ise {
        satırlar'a gecici'yi ekle
    }
    satırlar'ı döndür
}
