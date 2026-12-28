// huma_sqlite.hb - Hüma Native SQLite Kütüphanesi
// Sürüm: 2.0.0

Veritabanı sınıf olsun {
    id = 0 olsun
    yol = "" olsun

    kur fonksiyon olsun dosya_yolu alsın {
        kendisi'nin yol'u = dosya_yolu olsun
        kendisi'nin id'i = dahili_sql_bağlan(dosya_yolu) olsun
    }

    yürüt fonksiyon olsun sql alsın {
        dahili_sql_yürüt(kendisi'nin id'i, sql)'ü döndür
    }

    yürüt_parametreli fonksiyon olsun sql, parametreler alsın {
        dahili_sql_yürüt(kendisi'nin id'i, sql, parametreler)'ü döndür
    }

    sorgula fonksiyon olsun sql alsın {
        dahili_sql_sorgula(kendisi'nin id'i, sql)'yı döndür
    }

    sorgula_parametreli fonksiyon olsun sql, parametreler alsın {
        dahili_sql_sorgula(kendisi'nin id'i, sql, parametreler)'yı döndür
    }

    kapat fonksiyon olsun {
        id = kendisi'nin id'i olsun
        id != 0 ise {
            kendisi'nin id'i = 0 olsun
            dahili_sql_kapat(id)'ı döndür
        }
        0'ı döndür
    }
}
