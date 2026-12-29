yükle "huma_sqlite"

NotDefteri sınıf olsun {
    vt = boş olsun

    aç fonksiyon olsun dosya_yolu alsın {
        db = Veritabanı() olsun
        db.kur(dosya_yolu)
        db.yürüt("CREATE TABLE IF NOT EXISTS notlar (id INTEGER PRIMARY KEY AUTOINCREMENT, baslik TEXT NOT NULL, icerik TEXT NOT NULL)")
        kendisi.vt = db olsun
    }

    not_ekle fonksiyon olsun baslik, icerik alsın {
        temiz_baslik = kırp(baslik) olsun
        temiz_baslik = "" ise {
            hata_fırlat("Not başlığı boş olamaz")
        }
        sonuç = kendisi.vt.yürüt_parametreli("INSERT INTO notlar (baslik, icerik) VALUES (?, ?)", [temiz_baslik, icerik]) olsun
        sonuç'u döndür
    }

    listele fonksiyon olsun {
        satırlar = kendisi.vt.sorgula_parametreli("SELECT id, baslik, icerik FROM notlar ORDER BY id ASC", []) olsun
        satırlar'ı döndür
    }

    ara fonksiyon olsun metin alsın {
        desen = "%" + metin + "%" olsun
        satırlar = kendisi.vt.sorgula_parametreli("SELECT id, baslik, icerik FROM notlar WHERE baslik LIKE ? OR icerik LIKE ? ORDER BY id ASC", [desen, desen]) olsun
        satırlar'ı döndür
    }

    sil fonksiyon olsun not_id alsın {
        sonuç = kendisi.vt.yürüt_parametreli("DELETE FROM notlar WHERE id = ?", [not_id]) olsun
        sonuç'u döndür
    }

    kapat fonksiyon olsun {
        kendisi.vt != boş ise {
            sonuç = kendisi.vt.kapat() olsun
            kendisi.vt = boş olsun
            sonuç'u döndür
        }
        0'ı döndür
    }
}
