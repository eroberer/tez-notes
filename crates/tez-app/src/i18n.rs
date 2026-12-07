//! Interface strings. Plain structs for now; can move to Fluent files when
//! the number of strings grows.

use tez_core::seed::Lang;

pub struct Labels {
    pub new_page: &'static str,
    pub today: &'static str,
    pub overdue: &'static str,
    pub notebooks: &'static str,
    pub boards: &'static str,
    pub add_notebook: &'static str,
    pub add_board: &'static str,
    pub trash: &'static str,
    pub settings: &'static str,
    pub linked_here: &'static str,
    pub add_card: &'static str,
    pub empty: &'static str,
    pub find_in_page: &'static str,
    pub replace_with: &'static str,
    pub replace: &'static str,
    pub replace_all: &'static str,
}

pub const TR: Labels = Labels {
    new_page: "Yeni sayfa",
    today: "Bugün",
    overdue: "Gecikenler",
    notebooks: "Defterler",
    boards: "Panolar",
    add_notebook: "Defter ekle",
    add_board: "Pano ekle",
    trash: "Çöp kutusu",
    settings: "Ayarlar",
    linked_here: "Bu sayfaya bağlananlar",
    add_card: "Kart ekle",
    empty: "Soldan bir sayfa veya pano seç",
    find_in_page: "Notta bul",
    replace_with: "Yerine",
    replace: "Değiştir",
    replace_all: "Tümünü değiştir",
};

pub const EN: Labels = Labels {
    new_page: "New page",
    today: "Today",
    overdue: "Overdue",
    notebooks: "Notebooks",
    boards: "Boards",
    add_notebook: "Add notebook",
    add_board: "Add board",
    trash: "Trash",
    settings: "Settings",
    linked_here: "Linked to this page",
    add_card: "Add card",
    empty: "Pick a page or a board on the left",
    find_in_page: "Find in page",
    replace_with: "Replace with",
    replace: "Replace",
    replace_all: "Replace all",
};

pub fn labels(lang: Lang) -> &'static Labels {
    match lang {
        Lang::Tr => &TR,
        Lang::En => &EN,
    }
}

/// Turkish if the system language is Turkish, English otherwise.
pub fn system_lang() -> Lang {
    let vars = ["LANG", "LC_ALL", "LC_MESSAGES"];
    let is_tr = vars.iter().filter_map(|v| std::env::var(v).ok()).any(|v| v.to_lowercase().starts_with("tr"));
    if is_tr || cfg!(windows) {
        // TODO(windows): read GetUserDefaultUILanguage instead of assuming
        // Turkish; Windows has no LANG variable.
        Lang::Tr
    } else {
        Lang::En
    }
}
