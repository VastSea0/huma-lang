yükle "birim_test.hb"
yükle "depo.hb"

test_et("Not ekleme, listeleme ve arama çalışır", fonksiyon olsun {
    defter = NotDefteri() olsun
    defter.aç(":memory:")
    defter.not_ekle("İlk not", "Hüma SQLite testi")
    defter.not_ekle("İkinci not", "Güvenli sorgu")

    satırlar = defter.listele() olsun
    uzunluk(satırlar) != 2 ise {
        defter.kapat()
        iddia_et(2, uzunluk(satırlar), "iki not dönmeli")'yi döndür
    }

    bulunan = defter.ara("Güvenli") olsun
    defter.kapat()
    iddia_et(1, uzunluk(bulunan), "arama tek not bulmalı")'yı döndür
})

test_et("SQL enjeksiyonu biçimindeki girdi veri olarak saklanır", fonksiyon olsun {
    defter = NotDefteri() olsun
    defter.aç(":memory:")
    zararlı = "'; DROP TABLE notlar; --" olsun
    defter.not_ekle(zararlı, "içerik")

    satırlar = defter.listele() olsun
    defter.kapat()
    uzunluk(satırlar) != 1 ise {
        iddia_et(1, uzunluk(satırlar), "tablo korunmalı")'yı döndür
    }
    iddia_et(zararlı, satırlar[0].baslik, "başlık aynen saklanmalı")'yı döndür
})

test_et("Not silme ve boş başlık doğrulaması çalışır", fonksiyon olsun {
    defter = NotDefteri() olsun
    defter.aç(":memory:")
    defter.not_ekle("Silinecek", "geçici")
    satırlar = defter.listele() olsun
    defter.sil(satırlar[0].id)
    kalan = defter.listele() olsun

    yakalandı = 0 olsun
    dene {
        defter.not_ekle("   ", "boş başlık")
    } yakala hata {
        yakalandı = 1 olsun
    }
    defter.kapat()

    uzunluk(kalan) != 0 ise {
        iddia_et(0, uzunluk(kalan), "silmeden sonra not kalmamalı")'yı döndür
    }
    iddia_et(1, yakalandı, "boş başlık hata fırlatmalı")'yı döndür
})

test_raporu()
