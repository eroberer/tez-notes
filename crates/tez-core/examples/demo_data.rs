//! Demo data for the website screenshots (`scripts/screenshots.sh`):
//! a Turkish first run plus a few notebooks, pages, a board and cards.
//!
//!     cargo run -p tez-core --example demo_data -- <empty folder> [dark]

use tez_core::seed::{seed_first_run, Lang};
use tez_core::time::{local_day_bounds, now_ms, DAY, HOUR};
use tez_core::{DataDirs, Store};
use tez_text::PageKind;
fn main() {
    let root = std::env::args().nth(1).expect("usage: demo_data <empty folder>");
    let dirs = DataDirs::under(std::path::Path::new(&root));
    dirs.create_all().unwrap();
    let mut s = Store::open(&dirs.db_file).unwrap();
    seed_first_run(&mut s, Lang::Tr).unwrap();
    if std::env::args().nth(2).as_deref() == Some("dark") {
        s.set_setting("theme", "dark").unwrap();
    }
    let is = s.create_notebook("İş").unwrap();
    s.create_notebook("Kişisel").unwrap();
    let mt = s.create_page(is, "Müşteri talepleri", PageKind::Rich, "Toplantıda istenen dışa aktarma formatları: PDF, HTML.").unwrap();
    s.set_page_pinned(mt, true).unwrap();
    let tn = s.create_page(is, "Toplantı notları – 2 Aralık", PageKind::Rich, "Müşteriye demo için [[Hızlı not uygulaması]] sayfasındaki hedefleri kullan.").unwrap();
    s.set_page_pinned(tn, true).unwrap();
    let body = "Electron yerine native bir uygulama; her şey GPU'da çiziliyor. Notlar ve kanban panoları tek yerde, açılış 100 ms altında. Detaylar için [[Kanban veri modeli]] notuna bak.\n\n## İlk sürüm hedefleri\n\n- [x] SQLite şeması ve veri katmanı\n- [x] Kenar çubuğu ve sekmeler\n- [ ] Blok tabanlı zengin metin editörü\n- [ ] Kanban sürükle-bırak\n\n```rust\ngpui_platform::application().run(|cx| {\n    cx.open_window(opts, |_, cx| cx.new(|_| Tez::default()));\n});\n```\n";
    let hn = s.create_page(is, "Hızlı not uygulaması", PageKind::Rich, body).unwrap();
    let km = s.create_page(is, "Kanban veri modeli", PageKind::Rich, "Kart sırası için bkz. [[Hızlı not uygulaması]].").unwrap();
    s.create_page(is, "Sprint planı", PageKind::Rich, "## Bu hafta\n\n- [ ] Kart arşivi\n- [ ] Ayarlar ekranı\n").unwrap();
    s.create_page(is, "Haftalık rapor", PageKind::Rich, "Tamamlananlar ve sıradaki işler.").unwrap();
    s.create_page(is, "Sunucu taşıma adımları", PageKind::Rich, "```bash\nsudo systemctl stop app\n```\n").unwrap();
    let kisisel = s.notebooks().unwrap().into_iter().find(|n| n.name == "Kişisel").unwrap().id;
    s.create_page(kisisel, "Alışveriş listesi", PageKind::Rich, "- [ ] Kahve\n- [ ] Defter\n").unwrap();

    std::fs::write(dirs.attachments.join("1-Teklif_2026.pdf"), vec![0u8; 1_250_000]).unwrap();
    s.add_attachment(hn, "Teklif_2026.pdf", "1-Teklif_2026.pdf", 1_250_000).unwrap();
    s.add_attachment(hn, "Gereksinimler.docx", "x", 86_000).unwrap();
    s.add_attachment(hn, "Bütçe.xlsx", "y", 36_000).unwrap();
    let b = s.create_board("Uygulama geliştirme").unwrap();
    s.set_board_pinned(b, true).unwrap();
    s.create_board("Kişisel işler").unwrap();
    let cols = s.columns(b).unwrap();
    let (start, _) = local_day_bounds(now_ms());
    let c = s.create_card(cols[0].id, "Kanban sürükle-bırak").unwrap();
    s.update_card_text(c, "Kanban sürükle-bırak", "Kartlar sütunlar arasında sürüklenebilmeli; bırakılacak yer kesikli kutuyla gösterilsin.").unwrap();
    s.set_alarm(c, Some(start + 17 * HOUR)).unwrap();
    s.link_card_page(c, hn).unwrap(); s.link_card_page(c, km).unwrap();
    let c2 = s.create_card(cols[0].id, "Tam metin arama").unwrap(); s.set_alarm(c2, Some(start + 2 * DAY + 10 * HOUR)).unwrap();
    s.create_card(cols[0].id, "Markdown dışa aktarma").unwrap();
    let c3 = s.create_card(cols[1].id, "Blok tabanlı editör").unwrap(); s.set_alarm(c3, Some(start + 4 * DAY + 9 * HOUR)).unwrap();
    s.create_card(cols[1].id, "Otomatik kayıt ve geri al").unwrap();
    for t in ["SQLite şeması", "Kenar çubuğu ve sekmeler", "Koyu ve açık tema"] { s.create_card(cols[2].id, t).unwrap(); }
    let _ = (tn, mt);
    println!("ok");
}
