//! Sample content for the first launch: one notebook with two pages, one
//! board, and a card whose alarm is already in the past (so "Overdue" shows
//! how missed alarms look). Everything can be deleted by the user.

use tez_text::PageKind;

use crate::store::Store;
use crate::time::{now_ms, DAY};
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Tr,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }
}

struct Texts {
    notebook: &'static str,
    welcome_title: &'static str,
    welcome_body: &'static str,
    keys_title: &'static str,
    keys_body: &'static str,
    board: &'static str,
    card_drag: &'static str,
    card_alarm: &'static str,
    card_done: &'static str,
}

const TR: Texts = Texts {
    notebook: "Başlangıç",
    welcome_title: "Tez'e hoş geldin",
    welcome_body: "Bu defter, panosu ve alarmı örnek olarak eklendi. İşin bitince silebilirsin.\n\n\
- [ ] Yeni sayfa oluştur (Ctrl N)\n\
- [ ] Her yerde ara (Ctrl P)\n\
- [ ] Başka bir sayfaya bağlantı ver: [[Kısayollar]]\n\
- [ ] Bir dosyayı bu sayfaya sürükle\n",
    keys_title: "Kısayollar",
    keys_body: "| Kısayol | İşlev |\n| --- | --- |\n| Ctrl N | Yeni sayfa |\n| Ctrl P | Ara |\n| Ctrl T | Yeni sekme |\n| Ctrl F | Sayfada bul |\n| F2 | Yeniden adlandır |\n",
    board: "İlk panom",
    card_drag: "Bu kartı In Progress'e sürükle",
    card_alarm: "Örnek alarm",
    card_done: "Tez'i kur",
};

const EN: Texts = Texts {
    notebook: "Getting started",
    welcome_title: "Welcome to Tez",
    welcome_body: "This notebook, its board and the alarm are samples. Delete them when you're done.\n\n\
- [ ] Create a page (Ctrl N)\n\
- [ ] Search everything (Ctrl P)\n\
- [ ] Link to another page: [[Shortcuts]]\n\
- [ ] Drag a file onto this page\n",
    keys_title: "Shortcuts",
    keys_body: "| Shortcut | Action |\n| --- | --- |\n| Ctrl N | New page |\n| Ctrl P | Search |\n| Ctrl T | New tab |\n| Ctrl F | Find in page |\n| F2 | Rename |\n",
    board: "My first board",
    card_drag: "Drag this card to In Progress",
    card_alarm: "Sample alarm",
    card_done: "Install Tez",
};

/// Add the sample content once. Safe to call on every launch.
pub fn seed_first_run(store: &mut Store, lang: Lang) -> Result<bool> {
    if store.setting("seeded")?.is_some() {
        return Ok(false);
    }
    let t = match lang {
        Lang::Tr => &TR,
        Lang::En => &EN,
    };
    let nb = store.create_notebook(t.notebook)?;
    // Shortcuts first so the welcome page's link resolves immediately.
    store.create_page(nb, t.keys_title, PageKind::Rich, t.keys_body)?;
    let welcome = store.create_page(nb, t.welcome_title, PageKind::Rich, t.welcome_body)?;
    store.set_page_pinned(welcome, true)?;

    let board = store.create_board(t.board)?;
    let cols = store.columns(board)?;
    store.create_card(cols[0].id, t.card_drag)?;
    let alarm = store.create_card(cols[0].id, t.card_alarm)?;
    store.set_alarm(alarm, Some(now_ms() - DAY))?;
    store.link_card_page(alarm, welcome)?;
    store.create_card(cols[2].id, t.card_done)?;

    store.set_setting("theme", "light")?;
    store.set_setting("lang", lang.code())?;
    store.set_setting("seeded", "1")?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_once_with_overdue_alarm() {
        let mut s = Store::open_in_memory().unwrap();
        assert!(seed_first_run(&mut s, Lang::Tr).unwrap());
        assert!(!seed_first_run(&mut s, Lang::Tr).unwrap());
        assert_eq!(s.notebooks().unwrap().len(), 1);
        assert_eq!(s.boards().unwrap().len(), 1);
        assert_eq!(s.due_alarms(now_ms()).unwrap().len(), 1);
        assert_eq!(s.setting("theme").unwrap().as_deref(), Some("light"));
        // Welcome page links to the shortcuts page.
        let nb = s.notebooks().unwrap()[0].id;
        let keys = s.pages(nb).unwrap().into_iter().find(|p| p.title == "Kısayollar").unwrap();
        assert_eq!(s.backlinks(keys.id).unwrap().len(), 1);
    }
}
