"birim_test.hb"'yi yükle
"matematik.hb"'yi yükle
"liste.hb"'yi yükle
"rastgele.hb"'yi yükle
"dosya.hb"'yi yükle

test_et("matematik temel işlemleri", fonksiyon olsun {
    iddia_et(125, küpü(5), "5'in küpü 125 olmalı") = 0 ise { 0'ı döndür }
    iddia_et(1024, kuvvet(2, 10), "2^10 1024 olmalı") = 0 ise { 0'ı döndür }
    iddia_et(6, ebob(54, 24), "ebob(54, 24) 6 olmalı") = 0 ise { 0'ı döndür }
    iddia_et(1, asal_mı(17), "17 asal olmalı") = 0 ise { 0'ı döndür }
    iddia_et(0, asal_mı(18), "18 asal olmamalı")'i döndür
})

test_et("liste yardımcıları", fonksiyon olsun {
    meyveler = ["Elma", "Armut", "Muz"] olsun
    iddia_et(1, içeriyor_mu(meyveler, "Muz"), "Muz listede bulunmalı") = 0 ise { 0'ı döndür }
    iddia_et(0, içeriyor_mu(meyveler, "Kiraz"), "Kiraz listede olmamalı") = 0 ise { 0'ı döndür }
    ters = ters_cevir(meyveler) olsun
    iddia_et(["Muz", "Armut", "Elma"], ters, "liste ters çevrilmeli")'i döndür
})

test_et("rastgele tamsayı ve kopyalayarak karıştırma", fonksiyon olsun {
    rastgele_tohum_ata(42) olsun
    deger = r_tamsayı(1, 10) olsun
    gecerli = (deger >= 1) ve (deger <= 10) olsun
    iddia_et(1, gecerli, "r_tamsayı aralık içinde olmalı") = 0 ise { 0'ı döndür }

    kaynak = [1, 2, 3, 4, 5] olsun
    karisik = r_karıştır(kaynak) olsun
    iddia_et([1, 2, 3, 4, 5], kaynak, "r_karıştır kaynak listeyi değiştirmemeli") = 0 ise { 0'ı döndür }
    iddia_et([1, 2, 3, 4, 5], sırala(karisik), "karıştırılan liste aynı öğeleri korumalı")'i döndür
})

test_et("satırlara_ayır", fonksiyon olsun {
    satirlar = satırlara_ayır("bir\r\niki\nüç\n") olsun
    iddia_et(["bir", "iki", "üç"], satirlar, "CRLF ve LF satırları ayrılmalı")'i döndür
})

test_raporu()
