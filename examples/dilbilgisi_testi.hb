// dilbilgisi_testi.hb — Hüma Türkçe sözdizimi örneği

"--- Belirtme Eki ---"'ni yazdır
sayılar = [1, 2, 3] olsun
sayılar'ı yazdır

mesaj = "Hüma Türkçe odaklı bir sözdizimi dener." olsun
mesaj'ı yazdır

"--- Aralık Döngüsü (kadar) ---"'yı yazdır
toplam = 0 olsun
i = 1'den 10'a kadar {
    toplam = toplam + i olsun
}
"1'den 10'a kadar toplam: " + toplam'ı yazdır

"--- Yineleme Döngüsü (her ... için) ---"'nü yazdır
meyveler = ["elma", "armut", "kiraz"] olsun
her meyve meyveler için {
    meyve'yi yazdır
}

"--- Soru Eki (mi/mı) ---"'ni yazdır
x = 10 olsun
x > 5 mi ise {
    "x 5'ten büyüktür."'ü yazdır
} yoksa {
    "x 5'ten küçük veya eşittir."'i yazdır
}

"--- İyelik Eki ---"'ni yazdır
uygulama = {"adı": "Hüma"} olsun
uygulama'nın adı'nı yazdır
"Uygulama adı: " + uygulama'nın adı'nı yazdır

başarı_yaz = fonksiyon olsun m alsın {
    "[BAŞARI] " + m'yi yazdır
} olsun

başarı_yaz("Sözdizimi örneği tamamlandı!")
