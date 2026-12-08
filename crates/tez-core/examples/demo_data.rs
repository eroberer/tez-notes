//! Demo data for the website screenshots (`scripts/screenshots.sh`):
//! a first run plus a few notebooks, pages, a board and cards, in English
//! (default) or Turkish.
//!
//!     cargo run -p tez-core --example demo_data -- <empty folder> [light|dark] [en|tr]
//!
//! The scenes in `TezApp::screenshot_view` look up the app page, the board
//! and a search word by title; keep them in step with the texts here.

use tez_core::seed::{seed_first_run, Lang};
use tez_core::time::{local_day_bounds, now_ms, DAY, HOUR};
use tez_core::{DataDirs, Store};
use tez_text::PageKind;

struct Demo {
    work: &'static str,
    personal: &'static str,
    requests: (&'static str, &'static str),
    meeting: (&'static str, &'static str),
    app_page: (&'static str, &'static str),
    model: (&'static str, &'static str),
    sprint: (&'static str, &'static str),
    report: (&'static str, &'static str),
    server: (&'static str, &'static str),
    shopping: (&'static str, &'static str),
    files: [(&'static str, &'static str, i64); 3],
    board: &'static str,
    board2: &'static str,
    card_drag: (&'static str, &'static str),
    todo: [&'static str; 2],
    doing: [&'static str; 2],
    done: [&'static str; 3],
}

const APP_BODY_EN: &str = "A native app instead of Electron; everything is drawn on the GPU. Notes and kanban boards in one place, opening in under 100 ms. See [[Kanban data model]] for the details.\n\n## First release goals\n\n- [x] SQLite schema and data layer\n- [x] Sidebar and tabs\n- [ ] Block-based rich text editor\n- [ ] Kanban drag and drop\n\n```rust\ngpui_platform::application().run(|cx| {\n    cx.open_window(opts, |_, cx| cx.new(|_| Tez::default()));\n});\n```\n";
const APP_BODY_TR: &str = "Electron yerine native bir uygulama; her şey GPU'da çiziliyor. Notlar ve kanban panoları tek yerde, açılış 100 ms altında. Detaylar için [[Kanban veri modeli]] notuna bak.\n\n## İlk sürüm hedefleri\n\n- [x] SQLite şeması ve veri katmanı\n- [x] Kenar çubuğu ve sekmeler\n- [ ] Blok tabanlı zengin metin editörü\n- [ ] Kanban sürükle-bırak\n\n```rust\ngpui_platform::application().run(|cx| {\n    cx.open_window(opts, |_, cx| cx.new(|_| Tez::default()));\n});\n```\n";

const EN: Demo = Demo {
    work: "Work",
    personal: "Personal",
    requests: ("Customer requests", "Export formats asked for in the meeting: PDF, HTML."),
    meeting: ("Meeting notes – Dec 2", "Use the goals on the [[Quick notes app]] page for the customer demo."),
    app_page: ("Quick notes app", APP_BODY_EN),
    model: ("Kanban data model", "For card order, see [[Quick notes app]]."),
    sprint: ("Sprint plan", "## This week\n\n- [ ] Card archive\n- [ ] Settings screen\n"),
    report: ("Weekly report", "Done and up next."),
    server: ("Server migration steps", "```bash\nsudo systemctl stop app\n```\n"),
    shopping: ("Shopping list", "- [ ] Coffee\n- [ ] Notebook\n"),
    files: [("Proposal_2026.pdf", "1-Proposal_2026.pdf", 1_250_000), ("Requirements.docx", "x", 86_000), ("Budget.xlsx", "y", 36_000)],
    board: "App development",
    board2: "Personal tasks",
    card_drag: ("Kanban drag and drop", "Cards can be dragged between columns; a dashed box shows where they will land."),
    todo: ["Full-text search", "Markdown export"],
    doing: ["Block-based editor", "Autosave and undo"],
    done: ["SQLite schema", "Sidebar and tabs", "Dark and light themes"],
};

const TR: Demo = Demo {
    work: "İş",
    personal: "Kişisel",
    requests: ("Müşteri talepleri", "Toplantıda istenen dışa aktarma formatları: PDF, HTML."),
    meeting: ("Toplantı notları – 2 Aralık", "Müşteriye demo için [[Hızlı not uygulaması]] sayfasındaki hedefleri kullan."),
    app_page: ("Hızlı not uygulaması", APP_BODY_TR),
    model: ("Kanban veri modeli", "Kart sırası için bkz. [[Hızlı not uygulaması]]."),
    sprint: ("Sprint planı", "## Bu hafta\n\n- [ ] Kart arşivi\n- [ ] Ayarlar ekranı\n"),
    report: ("Haftalık rapor", "Tamamlananlar ve sıradaki işler."),
    server: ("Sunucu taşıma adımları", "```bash\nsudo systemctl stop app\n```\n"),
    shopping: ("Alışveriş listesi", "- [ ] Kahve\n- [ ] Defter\n"),
    files: [("Teklif_2026.pdf", "1-Teklif_2026.pdf", 1_250_000), ("Gereksinimler.docx", "x", 86_000), ("Bütçe.xlsx", "y", 36_000)],
    board: "Uygulama geliştirme",
    board2: "Kişisel işler",
    card_drag: ("Kanban sürükle-bırak", "Kartlar sütunlar arasında sürüklenebilmeli; bırakılacak yer kesikli kutuyla gösterilsin."),
    todo: ["Tam metin arama", "Markdown dışa aktarma"],
    doing: ["Blok tabanlı editör", "Otomatik kayıt ve geri al"],
    done: ["SQLite şeması", "Kenar çubuğu ve sekmeler", "Koyu ve açık tema"],
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).expect("usage: demo_data <empty folder> [light|dark] [en|tr]");
    let dark = args.get(2).map(String::as_str) == Some("dark");
    let lang = if args.get(3).map(String::as_str) == Some("tr") { Lang::Tr } else { Lang::En };
    let d = if lang == Lang::Tr { &TR } else { &EN };

    let dirs = DataDirs::under(std::path::Path::new(root));
    dirs.create_all().unwrap();
    let mut s = Store::open(&dirs.db_file).unwrap();
    seed_first_run(&mut s, lang).unwrap();
    if dark {
        s.set_setting("theme", "dark").unwrap();
    }
    let work = s.create_notebook(d.work).unwrap();
    let personal = s.create_notebook(d.personal).unwrap();
    let page = |s: &mut Store, nb, (title, body): (&str, &str)| s.create_page(nb, title, PageKind::Rich, body).unwrap();
    let requests = page(&mut s, work, d.requests);
    s.set_page_pinned(requests, true).unwrap();
    let meeting = page(&mut s, work, d.meeting);
    s.set_page_pinned(meeting, true).unwrap();
    let app_page = page(&mut s, work, d.app_page);
    let model = page(&mut s, work, d.model);
    page(&mut s, work, d.sprint);
    page(&mut s, work, d.report);
    page(&mut s, work, d.server);
    page(&mut s, personal, d.shopping);

    for (i, (name, stored, size)) in d.files.iter().enumerate() {
        if i == 0 {
            std::fs::write(dirs.attachments.join(stored), vec![0u8; *size as usize]).unwrap();
        }
        s.add_attachment(app_page, name, stored, *size).unwrap();
    }
    let b = s.create_board(d.board).unwrap();
    s.set_board_pinned(b, true).unwrap();
    s.create_board(d.board2).unwrap();
    let cols = s.columns(b).unwrap();
    let (start, _) = local_day_bounds(now_ms());
    let c = s.create_card(cols[0].id, d.card_drag.0).unwrap();
    s.update_card_text(c, d.card_drag.0, d.card_drag.1).unwrap();
    s.set_alarm(c, Some(start + 17 * HOUR)).unwrap();
    s.link_card_page(c, app_page).unwrap();
    s.link_card_page(c, model).unwrap();
    let c2 = s.create_card(cols[0].id, d.todo[0]).unwrap();
    s.set_alarm(c2, Some(start + 2 * DAY + 10 * HOUR)).unwrap();
    s.create_card(cols[0].id, d.todo[1]).unwrap();
    let c3 = s.create_card(cols[1].id, d.doing[0]).unwrap();
    s.set_alarm(c3, Some(start + 4 * DAY + 9 * HOUR)).unwrap();
    s.create_card(cols[1].id, d.doing[1]).unwrap();
    for t in d.done {
        s.create_card(cols[2].id, t).unwrap();
    }
    println!("ok");
}
