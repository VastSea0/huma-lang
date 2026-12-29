yükle "depo.hb"

defter = NotDefteri() olsun
defter.aç(":memory:")

defter.not_ekle("Alışveriş", "Ekmek, süt, kahve")
defter.not_ekle("Dil çalışması", "her ... için ve parametreli SQLite sorguları")

"--- Tüm Notlar ---"'ı yazdır
satırlar = defter.listele() olsun
her not_kaydı satırlar için {
    ("#" + not_kaydı.id + " " + not_kaydı.baslik + ": " + not_kaydı.icerik)'i yazdır
}

"--- Arama: SQLite ---"'yi yazdır
bulunanlar = defter.ara("SQLite") olsun
her not_kaydı bulunanlar için {
    (not_kaydı.baslik + " -> " + not_kaydı.icerik)'i yazdır
}

defter.kapat()
