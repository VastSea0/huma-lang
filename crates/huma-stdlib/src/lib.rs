//! Gömülü Hüma kaynak envanteri.
//!
//! Kütüphane API'leri henüz kararlı değildir; bu paket yalnız kaynakların
//! runtime ve araçlardan bağımsız bir sınırda taşınmasını sağlar.

pub fn get_lib_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("birim_test.hb", include_str!("../../../lib/birim_test.hb")),
        ("dizgi.hb", include_str!("../../../lib/dizgi.hb")),
        ("dosya.hb", include_str!("../../../lib/dosya.hb")),
        ("istatistik.hb", include_str!("../../../lib/istatistik.hb")),
        ("liste.hb", include_str!("../../../lib/liste.hb")),
        ("matematik.hb", include_str!("../../../lib/matematik.hb")),
        ("rastgele.hb", include_str!("../../../lib/rastgele.hb")),
        ("renkler.hb", include_str!("../../../lib/renkler.hb")),
        ("zaman.hb", include_str!("../../../lib/zaman.hb")),
    ]
}
