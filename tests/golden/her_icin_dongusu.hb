toplam = 0 olsun
her sayi [1, 2, 3, 4, 5] için {
    sayi = 2 ise { devam }
    sayi = 5 ise { kır }
    toplam = toplam + sayi olsun
}
toplam'ı yazdır

metin = "Hüma" olsun
harfler = "" olsun
her harf metin için {
    harfler = harfler + harf + "-" olsun
}
harfler'i yazdır

sozluk = {"c": 3, "a": 1, "b": 2} olsun
her anahtar sozluk için {
    (anahtar + ":" + sozluk[anahtar])'ı yazdır
}

ic_ice = 0 olsun
her x [1, 2] için {
    her y [10, 20] için {
        ic_ice = ic_ice + x * y olsun
    }
}
ic_ice'yi yazdır
