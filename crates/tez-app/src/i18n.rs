//! Interface strings. Plain structs for now; can move to Fluent files when
//! the number of strings grows.

use tez_core::seed::Lang;

pub struct Labels {
    pub tr: bool,
    // sidebar
    pub new_page: &'static str,
    pub today: &'static str,
    pub overdue: &'static str,
    pub notebooks: &'static str,
    pub boards: &'static str,
    pub add_notebook: &'static str,
    pub add_board: &'static str,
    pub new_notebook_name: &'static str,
    pub new_board_name: &'static str,
    pub trash: &'static str,
    pub settings: &'static str,
    pub more_pages: &'static str,
    pub fewer_pages: &'static str,
    pub collapse_all: &'static str,
    pub empty_notebook: &'static str,
    // title bar
    pub search_everywhere: &'static str,
    pub new_tab: &'static str,
    pub empty: &'static str,
    // page
    pub linked_here: &'static str,
    pub no_backlinks: &'static str,
    pub linked_card: &'static str,
    pub attachments: &'static str,
    pub click_to_open: &'static str,
    pub add_attachment: &'static str,
    pub untitled: &'static str,
    pub bold: &'static str,
    pub italic: &'static str,
    pub underline: &'static str,
    pub heading1: &'static str,
    pub heading2: &'static str,
    pub todo: &'static str,
    pub page_link: &'static str,
    pub code_block: &'static str,
    pub plain_text: &'static str,
    pub insert_image: &'static str,
    pub image: &'static str,
    pub copy: &'static str,
    // menus
    pub pin: &'static str,
    pub unpin: &'static str,
    pub rename: &'static str,
    pub move_to_notebook: &'static str,
    pub duplicate: &'static str,
    pub copy_suffix: &'static str,
    pub export: &'static str,
    pub export_md: &'static str,
    pub export_html: &'static str,
    pub export_pdf: &'static str,
    pub copy_for_mail: &'static str,
    pub move_to_trash: &'static str,
    pub new_page_here: &'static str,
    pub archive_column: &'static str,
    pub delete_column: &'static str,
    // board
    pub cards_count: &'static str,
    pub archive: &'static str,
    pub save: &'static str,
    pub invalid_alarm: &'static str,
    pub add_column: &'static str,
    pub new_card: &'static str,
    pub add_card: &'static str,
    pub new_column_name: &'static str,
    pub card_title_placeholder: &'static str,
    pub archived_cards: &'static str,
    pub no_archived: &'static str,
    pub restore: &'static str,
    pub delete_forever: &'static str,
    pub today_short: &'static str,
    pub tomorrow_short: &'static str,
    pub yesterday_short: &'static str,
    // card detail
    pub column: &'static str,
    pub alarm: &'static str,
    pub add_alarm: &'static str,
    pub short_description: &'static str,
    pub linked_pages: &'static str,
    pub link_page: &'static str,
    pub created: &'static str,
    pub search_pages: &'static str,
    pub date_placeholder: &'static str,
    pub time_placeholder: &'static str,
    // palette
    pub all: &'static str,
    pub kind_page: &'static str,
    pub kind_card: &'static str,
    pub commands_chip: &'static str,
    pub pages: &'static str,
    pub cards: &'static str,
    pub commands: &'static str,
    pub recent: &'static str,
    pub select_hint: &'static str,
    pub open_hint: &'static str,
    pub open_new_tab_hint: &'static str,
    pub new_page_named: &'static str,
    pub no_results: &'static str,
    pub cmd_new_board: &'static str,
    pub cmd_new_notebook: &'static str,
    pub cmd_export_all: &'static str,
    pub cmd_switch_lang: &'static str,
    // lists
    pub nothing_today: &'static str,
    pub nothing_overdue: &'static str,
    pub done_ack: &'static str,
    pub empty_trash: &'static str,
    pub trash_empty: &'static str,
    pub trash_note: &'static str,
    pub missed_alarms: &'static str,
    pub alarm_now: &'static str,
    pub open: &'static str,
    pub close: &'static str,
    pub cancel: &'static str,
    pub delete: &'static str,
    pub confirm_delete_column: &'static str,
    pub confirm_empty_trash: &'static str,
    // settings
    pub language: &'static str,
    pub theme: &'static str,
    pub dark: &'static str,
    pub light: &'static str,
    pub locations: &'static str,
    pub database: &'static str,
    pub attachments_folder: &'static str,
    pub backup_folder: &'static str,
    pub change: &'static str,
    pub moved: &'static str,
    pub db_exists: &'static str,
    pub about: &'static str,
    pub license: &'static str,
    pub third_party: &'static str,
    pub open_folder: &'static str,
    pub synced_warning: &'static str,
    pub backups: &'static str,
    pub backup_now: &'static str,
    pub export_all: &'static str,
    pub restore_backup: &'static str,
    pub backups_note: &'static str,
    // toasts
    pub exported: &'static str,
    pub copied: &'static str,
    pub backup_done: &'static str,
    pub restored: &'static str,
    // errors
    pub err_database: &'static str,
    pub err_file: &'static str,
    pub err_backup: &'static str,
    pub err_no_documents: &'static str,
    pub err_not_found: &'static str,
    pub err_empty_name: &'static str,
    // errors that stop the app (message box)
    pub fatal_folders: &'static str,
    pub fatal_database: &'static str,
    pub fatal_window: &'static str,
    pub fatal_crash: &'static str,
    pub already_open: &'static str,
    pub newer_data: &'static str,
    pub save_failed: &'static str,
    // find bar
    pub find_in_page: &'static str,
    pub replace_with: &'static str,
    pub replace: &'static str,
    pub replace_all: &'static str,
}

pub const TR: Labels = Labels {
    tr: true,
    new_page: "Yeni sayfa",
    today: "Bugün",
    overdue: "Gecikenler",
    notebooks: "Defterler",
    boards: "Panolar",
    add_notebook: "Defter ekle",
    add_board: "Pano ekle",
    new_notebook_name: "Yeni defter",
    new_board_name: "Yeni pano",
    trash: "Çöp kutusu",
    settings: "Ayarlar",
    more_pages: "sayfa daha göster",
    fewer_pages: "Daha az göster",
    collapse_all: "Tümünü daralt",
    empty_notebook: "Boş defter",
    search_everywhere: "Her yerde ara",
    new_tab: "Yeni sekme",
    empty: "Soldan bir sayfa veya pano seç",
    linked_here: "Bu sayfaya bağlananlar",
    no_backlinks: "Henüz bağlantı yok",
    linked_card: "Bağlı kart",
    attachments: "Ekler",
    click_to_open: "Açmak için tıkla",
    add_attachment: "Dosya ekle",
    untitled: "Adsız",
    bold: "Kalın (Ctrl B)",
    italic: "İtalik (Ctrl I)",
    underline: "Altı çizili (Ctrl U)",
    heading1: "Başlık 1 (Ctrl 1)",
    heading2: "Başlık 2 (Ctrl 2)",
    todo: "Yapılacak",
    page_link: "Sayfaya bağla ([[) · tıklayınca açılır",
    code_block: "Kod bloğu (```)",
    plain_text: "Düz metin",
    insert_image: "Resim ekle",
    image: "resim",
    copy: "Kopyala",
    pin: "Sabitle",
    unpin: "Sabitlemeyi kaldır",
    rename: "Yeniden adlandır",
    move_to_notebook: "Başka deftere taşı",
    duplicate: "Kopyasını oluştur",
    copy_suffix: "(kopya)",
    export: "Dışa aktar",
    export_md: "Markdown (.md)",
    export_html: "HTML (.html)",
    export_pdf: "PDF",
    copy_for_mail: "Outlook / Word için kopyala",
    move_to_trash: "Çöp kutusuna taşı",
    new_page_here: "Yeni sayfa",
    archive_column: "Kartları arşivle",
    delete_column: "Sütunu sil",
    cards_count: "kart",
    archive: "Arşiv",
    save: "Kaydet",
    invalid_alarm: "Alarm tarihi veya saati geçersiz",
    add_column: "Sütun ekle",
    new_card: "Yeni kart",
    add_card: "Kart ekle",
    new_column_name: "Sütun adı",
    card_title_placeholder: "Kart başlığı",
    archived_cards: "Arşivlenen kartlar",
    no_archived: "Arşiv boş",
    restore: "Geri yükle",
    delete_forever: "Kalıcı sil",
    today_short: "Bugün",
    tomorrow_short: "Yarın",
    yesterday_short: "Dün",
    column: "Sütun",
    alarm: "Alarm",
    add_alarm: "Alarm ekle",
    short_description: "Kısa açıklama",
    linked_pages: "Bağlı sayfalar",
    link_page: "Sayfa bağla",
    created: "Oluşturuldu",
    search_pages: "Sayfa ara",
    date_placeholder: "6.12.2026",
    time_placeholder: "17:00",
    all: "Tümü",
    kind_page: "tür:sayfa",
    kind_card: "tür:kart",
    commands_chip: "> komutlar",
    pages: "Sayfalar",
    cards: "Kartlar",
    commands: "Komutlar",
    recent: "Son açılanlar",
    select_hint: "seç",
    open_hint: "aç",
    open_new_tab_hint: "yeni sekmede aç",
    new_page_named: "Yeni sayfa",
    no_results: "Sonuç yok",
    cmd_new_board: "Yeni pano",
    cmd_new_notebook: "Yeni defter",
    cmd_export_all: "Her şeyi dışa aktar (.zip)",
    cmd_switch_lang: "Dil: English",
    nothing_today: "Bugün için alarm yok",
    nothing_overdue: "Geciken kart yok",
    done_ack: "Tamam",
    empty_trash: "Çöpü boşalt",
    trash_empty: "Çöp kutusu boş",
    trash_note: "30 gün sonra kalıcı silinir",
    missed_alarms: "Kaçırılan alarmlar",
    alarm_now: "Alarm",
    open: "Aç",
    close: "Kapat",
    cancel: "Vazgeç",
    delete: "Sil",
    confirm_delete_column: "Sütun ve içindeki kartlar silinsin mi?",
    confirm_empty_trash: "Çöp kutusundaki her şey kalıcı olarak silinsin mi?",
    language: "Dil",
    theme: "Tema",
    dark: "Koyu",
    light: "Açık",
    locations: "Konumlar",
    database: "Veritabanı",
    attachments_folder: "Ekler",
    backup_folder: "Yedekler",
    change: "Değiştir…",
    moved: "Taşındı",
    db_exists: "Seçilen klasörde zaten bir tez.db var",
    about: "Hakkında",
    license: "Lisans",
    third_party: "Üçüncü taraf",
    open_folder: "Klasörü aç",
    synced_warning: "Bu klasör OneDrive/iCloud ile eşitleniyor; veritabanı bozulabilir.",
    backups: "Yedekler",
    backup_now: "Şimdi yedekle",
    export_all: "Her şeyi dışa aktar (.zip)",
    restore_backup: "Yedekten geri yükle",
    backups_note: "Her gün otomatik yedek alınır, son 14 gün saklanır.",
    exported: "Dışa aktarıldı",
    copied: "Kopyalandı",
    backup_done: "Yedek alındı",
    restored: "Geri yüklendi",
    err_database: "Veritabanı hatası",
    err_file: "Dosya hatası",
    err_backup: "Geçerli bir Tez yedeği değil",
    err_no_documents: "Belgeler klasörü bulunamadı",
    err_not_found: "Bulunamadı",
    err_empty_name: "Ad boş olamaz",
    fatal_folders: "Tez klasörü oluşturulamadı",
    fatal_database: "Veritabanı açılamadı",
    fatal_window: "Tez penceresi açılamadı",
    fatal_crash: "Tez beklenmeyen bir hata nedeniyle kapandı",
    already_open: "Tez zaten açık",
    newer_data: "Bu veri daha yeni bir Tez sürümüyle oluşturulmuş, lütfen Tez'i güncelleyin.",
    save_failed: "Son değişiklikler kaydedilemedi",
    find_in_page: "Notta bul",
    replace_with: "Yerine",
    replace: "Değiştir",
    replace_all: "Tümünü değiştir",
};

pub const EN: Labels = Labels {
    tr: false,
    new_page: "New page",
    today: "Today",
    overdue: "Overdue",
    notebooks: "Notebooks",
    boards: "Boards",
    add_notebook: "Add notebook",
    add_board: "Add board",
    new_notebook_name: "New notebook",
    new_board_name: "New board",
    trash: "Trash",
    settings: "Settings",
    more_pages: "more pages",
    fewer_pages: "Show less",
    collapse_all: "Collapse all",
    empty_notebook: "Empty notebook",
    search_everywhere: "Search everywhere",
    new_tab: "New tab",
    empty: "Pick a page or a board on the left",
    linked_here: "Linked to this page",
    no_backlinks: "No links yet",
    linked_card: "Linked card",
    attachments: "Attachments",
    click_to_open: "Click to open",
    add_attachment: "Attach file",
    untitled: "Untitled",
    bold: "Bold (Ctrl B)",
    italic: "Italic (Ctrl I)",
    underline: "Underline (Ctrl U)",
    heading1: "Heading 1 (Ctrl 1)",
    heading2: "Heading 2 (Ctrl 2)",
    todo: "To-do",
    page_link: "Link to a page ([[) · click to open",
    code_block: "Code block (```)",
    plain_text: "Plain text",
    insert_image: "Insert image",
    image: "image",
    copy: "Copy",
    pin: "Pin",
    unpin: "Unpin",
    rename: "Rename",
    move_to_notebook: "Move to notebook",
    duplicate: "Duplicate",
    copy_suffix: "(copy)",
    export: "Export",
    export_md: "Markdown (.md)",
    export_html: "HTML (.html)",
    export_pdf: "PDF",
    copy_for_mail: "Copy for Outlook / Word",
    move_to_trash: "Move to trash",
    new_page_here: "New page",
    archive_column: "Archive cards",
    delete_column: "Delete column",
    cards_count: "cards",
    archive: "Archive",
    save: "Save",
    invalid_alarm: "Alarm date or time is not valid",
    add_column: "Add column",
    new_card: "New card",
    add_card: "Add card",
    new_column_name: "Column name",
    card_title_placeholder: "Card title",
    archived_cards: "Archived cards",
    no_archived: "Archive is empty",
    restore: "Restore",
    delete_forever: "Delete forever",
    today_short: "Today",
    tomorrow_short: "Tomorrow",
    yesterday_short: "Yesterday",
    column: "Column",
    alarm: "Alarm",
    add_alarm: "Add alarm",
    short_description: "Short description",
    linked_pages: "Linked pages",
    link_page: "Link page",
    created: "Created",
    search_pages: "Search pages",
    date_placeholder: "12/6/2026",
    time_placeholder: "17:00",
    all: "All",
    kind_page: "type:page",
    kind_card: "type:card",
    commands_chip: "> commands",
    pages: "Pages",
    cards: "Cards",
    commands: "Commands",
    recent: "Recent",
    select_hint: "select",
    open_hint: "open",
    open_new_tab_hint: "open in new tab",
    new_page_named: "New page",
    no_results: "No results",
    cmd_new_board: "New board",
    cmd_new_notebook: "New notebook",
    cmd_export_all: "Export everything (.zip)",
    cmd_switch_lang: "Dil: Türkçe",
    nothing_today: "No alarms today",
    nothing_overdue: "Nothing overdue",
    done_ack: "Done",
    empty_trash: "Empty trash",
    trash_empty: "Trash is empty",
    trash_note: "Deleted for good after 30 days",
    missed_alarms: "Missed alarms",
    alarm_now: "Alarm",
    open: "Open",
    close: "Close",
    cancel: "Cancel",
    delete: "Delete",
    confirm_delete_column: "Delete the column and its cards?",
    confirm_empty_trash: "Delete everything in the trash for good?",
    language: "Language",
    theme: "Theme",
    dark: "Dark",
    light: "Light",
    locations: "Locations",
    database: "Database",
    attachments_folder: "Attachments",
    backup_folder: "Backups",
    change: "Change…",
    moved: "Moved",
    db_exists: "The chosen folder already has a tez.db",
    about: "About",
    license: "License",
    third_party: "Third-party",
    open_folder: "Open folder",
    synced_warning: "This folder is synced by OneDrive/iCloud; the database may get corrupted.",
    backups: "Backups",
    backup_now: "Back up now",
    export_all: "Export everything (.zip)",
    restore_backup: "Restore from backup",
    backups_note: "A backup is made every day; the last 14 are kept.",
    exported: "Exported",
    copied: "Copied",
    backup_done: "Backup saved",
    restored: "Restored",
    err_database: "Database error",
    err_file: "File error",
    err_backup: "Not a valid Tez backup",
    err_no_documents: "The Documents folder could not be found",
    err_not_found: "Not found",
    err_empty_name: "A name cannot be empty",
    fatal_folders: "Could not create a Tez folder",
    fatal_database: "Could not open the database",
    fatal_window: "Could not open the Tez window",
    fatal_crash: "Tez stopped because of an unexpected error",
    already_open: "Tez is already open",
    newer_data: "This data was made by a newer version of Tez. Please update Tez.",
    save_failed: "The latest changes could not be saved",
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
/// An error in the interface language, with the system's detail.
pub fn error_text(t: &Labels, e: impl Into<tez_core::Error>) -> String {
    use tez_core::Error::*;
    match e.into() {
        Sqlite(e) => format!("{}: {e}", t.err_database),
        Io(e) => format!("{}: {e}", t.err_file),
        Zip(e) => format!("{}: zip: {e}", t.err_file),
        NoDocumentsDir => t.err_no_documents.to_string(),
        InvalidBackup(_) => t.err_backup.to_string(),
        NotFound => t.err_not_found.to_string(),
        EmptyName => t.err_empty_name.to_string(),
        AlreadyOpen => t.already_open.to_string(),
        NewerSchema { .. } => t.newer_data.to_string(),
    }
}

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

/// Dates for the interface, in local time.
pub mod fmt {
    use tez_core::time::{local_day_bounds, to_local, Millis, DAY};
    use tez_text::dates::{month_long, month_short};

    use super::Labels;

    /// "Bugün 17:00", "Yarın 09:00", "8 Ara", "8 Ara 2027".
    pub fn alarm_short(t: &Labels, at: Millis, now: Millis) -> String {
        let (start, end) = local_day_bounds(now);
        let lt = to_local(at);
        let hm = format!("{:02}:{:02}", lt.hour, lt.minute);
        if at >= start && at < end {
            format!("{} {hm}", t.today_short)
        } else if at >= end && at < local_day_bounds(end + 1).1 {
            format!("{} {hm}", t.tomorrow_short)
        } else if at < start && at >= local_day_bounds(start - DAY / 2).0 {
            format!("{} {hm}", t.yesterday_short)
        } else if lt.year == to_local(now).year {
            day_month(t, at)
        } else {
            format!("{} {}", day_month(t, at), lt.year)
        }
    }

    /// "8 Ara" / "Dec 8".
    pub fn day_month(t: &Labels, at: Millis) -> String {
        let lt = to_local(at);
        if t.tr {
            format!("{} {}", lt.day, month_short(lt.month, true))
        } else {
            format!("{} {}", month_short(lt.month, false), lt.day)
        }
    }

    /// "3 Aralık" / "December 3".
    pub fn day_month_long(t: &Labels, at: Millis) -> String {
        let lt = to_local(at);
        if t.tr {
            format!("{} {}", lt.day, month_long(lt.month, true))
        } else {
            format!("{} {}", month_long(lt.month, false), lt.day)
        }
    }

    /// "6 Ara 2026" / "Dec 6, 2026".
    pub fn date(t: &Labels, at: Millis) -> String {
        let lt = to_local(at);
        if t.tr {
            format!("{} {} {}", lt.day, month_short(lt.month, true), lt.year)
        } else {
            format!("{} {}, {}", month_short(lt.month, false), lt.day, lt.year)
        }
    }

    pub fn time(at: Millis) -> String {
        let lt = to_local(at);
        format!("{:02}:{:02}", lt.hour, lt.minute)
    }

    /// "3 Ara 2026, 14:20".
    pub fn date_time(t: &Labels, at: Millis) -> String {
        format!("{}, {}", date(t, at), time(at))
    }

    /// "1,2 MB", "84 KB".
    pub fn size(t: &Labels, bytes: i64) -> String {
        let (v, unit) = if bytes >= 1024 * 1024 {
            (bytes as f64 / (1024.0 * 1024.0), "MB")
        } else if bytes >= 1024 {
            (bytes as f64 / 1024.0, "KB")
        } else {
            return format!("{bytes} B");
        };
        let s = if v >= 10.0 { format!("{v:.0}") } else { format!("{v:.1}") };
        let s = if t.tr { s.replace('.', ",") } else { s };
        format!("{s} {unit}")
    }
}
