// Rastgele İşlemler

r_tamsayı fonksiyon olsun min, max alsın {
    rastgele_tamsayi(min, max)'ı döndür
}

r_seç fonksiyon olsun d alsın {
    boy = uzunluk(d) olsun
    boy = 0 ise { Boş'u döndür }
    idx = r_tamsayı(0, boy - 1) olsun
    d[idx]'i döndür
}

r_karıştır fonksiyon olsun d alsın {
    yeni = [] olsun
    boy = uzunluk(d) olsun
    i = 0 olsun
    i < boy olduğu sürece {
        yeni = listeye_ekle(yeni, d[i]) olsun
        i = i + 1 olsun
    }
    i = boy - 1 olsun
    i > 0 olduğu sürece {
        j = r_tamsayı(0, i) olsun
        gecici = yeni[i] olsun
        yeni[i] = yeni[j] olsun
        yeni[j] = gecici olsun
        i = i - 1 olsun
    }
    yeni'yi döndür
}
