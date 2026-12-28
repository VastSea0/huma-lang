// huma_sunucu.hb - Hüma HTTP Sunucu Kütüphanesi

Yanıt sınıf olsun {
    istek_id = 0 olsun

    metin fonksiyon olsun içerik alsın {
        dahili_sunucu_yanitla(kendisi'nin istek_id'i, içerik, 200, "text/plain; charset=utf-8")
    }

    html fonksiyon olsun içerik alsın {
        dahili_sunucu_yanitla(kendisi'nin istek_id'i, içerik, 200, "text/html; charset=utf-8")
    }

    json fonksiyon olsun nesne alsın {
        dahili_sunucu_yanitla(kendisi'nin istek_id'i, nesneden_metine(nesne), 200, "application/json")
    }

    durum fonksiyon olsun kod alsın {
        dahili_sunucu_yanitla(kendisi'nin istek_id'i, "", kod, "text/plain; charset=utf-8")
    }

    durum_metin fonksiyon olsun kod, içerik alsın {
        dahili_sunucu_yanitla(kendisi'nin istek_id'i, içerik, kod, "text/plain; charset=utf-8")
    }
}

Sunucu sınıf olsun {
    port = 8080 olsun
    __sunucu_id = 0 olsun
    _get_rotaları = metinden_nesneye("{}") olsun
    _post_rotaları = metinden_nesneye("{}") olsun
    _put_rotaları = metinden_nesneye("{}") olsun
    _delete_rotaları = metinden_nesneye("{}") olsun

    kur fonksiyon olsun p alsın {
        kendisi'nin port'u = p olsun
        kendisi'nin __sunucu_id'i = 0 olsun
        kendisi'nin _get_rotaları'sı = metinden_nesneye("{}") olsun
        kendisi'nin _post_rotaları'sı = metinden_nesneye("{}") olsun
        kendisi'nin _put_rotaları'sı = metinden_nesneye("{}") olsun
        kendisi'nin _delete_rotaları'sı = metinden_nesneye("{}") olsun
    }

    getir fonksiyon olsun yol, islem alsın {
        değer_ata(kendisi'nin _get_rotaları'sı, yol, islem)
    }

    gönder fonksiyon olsun yol, islem alsın {
        değer_ata(kendisi'nin _post_rotaları'sı, yol, islem)
    }

    güncelle fonksiyon olsun yol, islem alsın {
        değer_ata(kendisi'nin _put_rotaları'sı, yol, islem)
    }

    sil fonksiyon olsun yol, islem alsın {
        değer_ata(kendisi'nin _delete_rotaları'sı, yol, islem)
    }

    kapat fonksiyon olsun {
        sid = kendisi'nin __sunucu_id'i olsun
        sid != 0 ise {
            kendisi'nin __sunucu_id'i = 0 olsun
            dahili_sunucu_kapat(sid)'i döndür
        }
        0'ı döndür
    }

    __yol_kayitli_mi fonksiyon olsun yol alsın {
        içeriyor(kendisi'nin _get_rotaları'sı, yol) ise { 1'i döndür }
        içeriyor(kendisi'nin _post_rotaları'sı, yol) ise { 1'i döndür }
        içeriyor(kendisi'nin _put_rotaları'sı, yol) ise { 1'i döndür }
        içeriyor(kendisi'nin _delete_rotaları'sı, yol) ise { 1'i döndür }
        0'ı döndür
    }

    __rota_tablosu fonksiyon olsun metot alsın {
        metot == "GET" ise { kendisi._get_rotaları'nı döndür }
        metot == "POST" ise { kendisi._post_rotaları'nı döndür }
        metot == "PUT" ise { kendisi._put_rotaları'nı döndür }
        metot == "DELETE" ise { kendisi._delete_rotaları'nı döndür }
        boş'u döndür
    }

    baslat fonksiyon olsun {
        kendisi.baslat_adres("127.0.0.1")'i döndür
    }

    baslat_adres fonksiyon olsun adres alsın {
        sid = dahili_sunucu_baslat(kendisi'nin port'u, adres) olsun
        sid == boş ise {
            hata_fırlat("Sunucu başlatılamadı")
        }
        kendisi'nin __sunucu_id'i = sid olsun

        ("Hüma HTTP sunucusu " + adres + ":" + (kendisi'nin port'u) + " adresinde çalışıyor")'u yazdır

        kendisi'nin __sunucu_id'i != 0 olduğu sürece {
            istek = bekle dahili_sunucu_bekle(sid) olsun

            istek != boş ise {
                url = (istek'in url'u) olsun
                metot = (istek'in metot'u) olsun

                temiz_yol = url olsun
                içeriyor(url, "?") = 1 ise {
                    temiz_yol = böl(url, "?")[0] olsun
                }

                yanıt = Yanıt() olsun
                yanıt'ın istek_id'i = (istek'in id'i) olsun

                tablo = kendisi.__rota_tablosu(metot) olsun
                tablo != boş ve içeriyor(tablo, temiz_yol) ise {
                    islem = değer_al(tablo, temiz_yol) olsun
                    islem(istek, yanıt)
                } yoksa {
                    kendisi.__yol_kayitli_mi(temiz_yol) ise {
                        dahili_sunucu_yanitla((istek'in id'i), "405 İzin Verilmeyen Yöntem", 405, "text/plain; charset=utf-8")
                    } yoksa {
                        dahili_sunucu_yanitla((istek'in id'i), "404 Sayfa Bulunamadı", 404, "text/plain; charset=utf-8")
                    }
                }
            }
        }
        1'i döndür
    }
}
