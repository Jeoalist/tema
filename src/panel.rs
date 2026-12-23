//! "Panel" sekmesi: ags-rs ayarlarını (~/.config/ags-rs/config.toml) düzenler.
//!
//! Dosyadaki yorumlar ve düzen korunur (toml_edit); yalnızca değerler değişir.
//! ags-rs dosyayı izlediği için kaydedince ayarlar anında uygulanır.

use crate::i18n::t;
use adw::prelude::*;
use std::path::PathBuf;
use std::rc::Rc;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

enum Kind {
    Bool(bool),
    /// varsayılan, alt sınır, üst sınır, adım
    Int(i64, i64, i64, i64),
}

struct Field {
    sec: &'static str,
    key: &'static str,
    title: &'static str,
    sub: &'static str,
    kind: Kind,
}

const fn b(sec: &'static str, key: &'static str, title: &'static str, sub: &'static str, def: bool) -> Field {
    Field { sec, key, title, sub, kind: Kind::Bool(def) }
}

#[allow(clippy::too_many_arguments)]
const fn n(
    sec: &'static str,
    key: &'static str,
    title: &'static str,
    sub: &'static str,
    def: i64,
    lo: i64,
    hi: i64,
    step: i64,
) -> Field {
    Field { sec, key, title, sub, kind: Kind::Int(def, lo, hi, step) }
}

/// (grup başlığı, açıklama, alanlar)
const GROUPS: &[(&str, &str, &[Field])] = &[
    (
        "Bar davranışı",
        "Üst barın gizlenip açılması",
        &[
            b("bar", "autohide", "Otomatik gizle", "Kapalıysa bar hep görünür, pencereler altından başlar", true),
            n("bar", "hot_zone", "Algılama şeridi (px)", "Gizliyken fareyi algılayan üst şeridin yüksekliği", 4, 1, 40, 1),
            n("bar", "show_ms", "Açılma süresi (ms)", "", 220, 0, 2000, 10),
            n("bar", "hide_ms", "Kapanma süresi (ms)", "", 200, 0, 2000, 10),
            n("bar", "hide_delay_ms", "Gizlenme gecikmesi (ms)", "Fare bardan çıktıktan sonra beklenecek süre", 400, 0, 5000, 50),
        ],
    ),
    (
        "Bar modülleri",
        "",
        &[
            b("modules", "workspaces", "Çalışma alanları", "", true),
            b("modules", "clock", "Saat", "", true),
            b("modules", "media", "Çalan medya", "", true),
            b("modules", "volume", "Ses", "", true),
            b("modules", "wifi", "Wi-Fi", "", true),
            b("modules", "battery", "Batarya", "", true),
            b("modules", "bluetooth", "Bluetooth", "", true),
        ],
    ),
    (
        "Kontrol merkezi modülleri",
        "",
        &[
            b("modules", "fan", "ASUS fan modu", "", true),
            b("modules", "zapret", "Zapret", "", true),
            b("modules", "gecis", "Geçiş", "", true),
            b("modules", "app_streams", "Uygulama ses kaydırıcıları", "", true),
            b("modules", "mic", "Mikrofon", "", true),
            b("modules", "brightness", "Parlaklık", "", true),
            b("modules", "hardware", "CPU / RAM / GPU", "", true),
        ],
    ),
    (
        "Orta pencere modülleri",
        "",
        &[
            b("modules", "agenda", "Ajanda (Google Takvim)", "", true),
            b("modules", "media_panel", "Medya paneli", "", true),
        ],
    ),
    (
        "Genel",
        "",
        &[
            n("general", "workspaces", "Çalışma alanı sayısı", "", 5, 1, 20, 1),
            b("general", "clock_seconds", "Saatte saniyeyi göster", "", false),
            n("general", "volume_max", "Ses üst sınırı (%)", "", 200, 100, 200, 5),
            n("general", "stats_interval_ms", "CPU / RAM / GPU yenileme (ms)", "", 2000, 500, 60000, 500),
        ],
    ),
    (
        "Başlangıç",
        "ags-rs başlarken çalışır (ayar değişikliğiyle yeniden yüklenince çalışmaz)",
        &[
            b("startup", "nm_applet", "nm-applet'i başlat", "", true),
            b("startup", "gemini", "Gemini'yi başlat", "", true),
        ],
    ),
];

pub fn path() -> PathBuf {
    crate::targets::cfg("ags-rs/config.toml")
}

pub fn available() -> bool {
    path().exists() || which("ags-rs")
}

pub fn which(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

fn read_doc() -> DocumentMut {
    std::fs::read_to_string(path()).ok().and_then(|s| s.parse().ok()).unwrap_or_default()
}

fn get<'a>(doc: &'a DocumentMut, sec: &str, key: &str) -> Option<&'a Item> {
    doc.get(sec).and_then(|t| t.get(key))
}

/// Değeri, varsa satırdaki yorumu koruyarak yazar.
fn set(doc: &mut DocumentMut, sec: &str, key: &str, new: Value) {
    if !doc.contains_key(sec) {
        doc.insert(sec, Item::Table(Table::new()));
    }
    let Some(tbl) = doc.get_mut(sec).and_then(Item::as_table_like_mut) else { return };
    match tbl.get_mut(key).and_then(Item::as_value_mut) {
        Some(v) => {
            let decor = v.decor().clone();
            *v = new;
            *v.decor_mut() = decor;
        }
        None => {
            tbl.insert(key, Item::Value(new));
        }
    }
}

enum Row {
    Switch(adw::SwitchRow),
    Spin(adw::SpinRow),
}

pub fn page(toast: impl Fn(&str) + 'static) -> gtk::Widget {
    let page = adw::PreferencesPage::new();
    let doc = read_doc();

    let head = adw::PreferencesGroup::builder()
        .title(t("Panel (ags-rs)"))
        .description(&format!("{} · {}", path().display(), t("Kaydedince panel kendini yeniden yükler.")))
        .build();
    page.add(&head);

    let mut rows: Vec<(&'static Field, Row)> = Vec::new();
    for (title, desc, fields) in GROUPS {
        let g = adw::PreferencesGroup::builder().title(t(title)).build();
        if !desc.is_empty() {
            g.set_description(Some(t(desc)));
        }
        for f in fields.iter() {
            let row = match f.kind {
                Kind::Bool(def) => {
                    let r = adw::SwitchRow::builder().title(t(f.title)).build();
                    r.set_active(get(&doc, f.sec, f.key).and_then(Item::as_bool).unwrap_or(def));
                    g.add(&r);
                    Row::Switch(r)
                }
                Kind::Int(def, lo, hi, step) => {
                    let v = get(&doc, f.sec, f.key).and_then(Item::as_integer).unwrap_or(def).clamp(lo, hi);
                    let adj = gtk::Adjustment::new(v as f64, lo as f64, hi as f64, step as f64, (step * 10) as f64, 0.0);
                    let r = adw::SpinRow::builder().title(t(f.title)).adjustment(&adj).build();
                    g.add(&r);
                    Row::Spin(r)
                }
            };
            if !f.sub.is_empty() {
                match &row {
                    Row::Switch(r) => r.set_subtitle(t(f.sub)),
                    Row::Spin(r) => r.set_subtitle(t(f.sub)),
                }
            }
            rows.push((f, row));
        }
        page.add(&g);
    }

    // Ek açılış komutları: her satıra bir komut
    let cmd_g = adw::PreferencesGroup::builder()
        .title(t("Ek başlangıç komutları"))
        .description(t("Her satıra bir komut. Örn: swaync"))
        .build();
    let buf = gtk::TextBuffer::new(None);
    let cmds: Vec<String> = get(&doc, "startup", "commands")
        .and_then(Item::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    buf.set_text(&cmds.join("\n"));
    let tv = gtk::TextView::with_buffer(&buf);
    tv.set_monospace(true);
    tv.set_top_margin(8);
    tv.set_bottom_margin(8);
    tv.set_left_margin(10);
    tv.set_right_margin(10);
    let frame = gtk::Frame::new(None);
    frame.add_css_class("card");
    let sw = gtk::ScrolledWindow::builder()
        .child(&tv)
        .min_content_height(90)
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .build();
    frame.set_child(Some(&sw));
    cmd_g.add(&frame);
    page.add(&cmd_g);

    // Kaydet / varsayılanlar
    let act = adw::PreferencesGroup::new();
    let save = adw::ButtonRow::builder().title(t("Panel ayarlarını kaydet")).start_icon_name("document-save-symbolic").build();
    save.add_css_class("suggested-action");
    let reset = adw::ButtonRow::builder().title(t("Varsayılanlara dön")).start_icon_name("edit-undo-symbolic").build();
    act.add(&save);
    act.add(&reset);
    page.add(&act);

    let rows = Rc::new(rows);
    {
        let rows = rows.clone();
        let buf = buf.clone();
        reset.connect_activated(move |_| {
            for (f, row) in rows.iter() {
                match (&f.kind, row) {
                    (Kind::Bool(d), Row::Switch(r)) => r.set_active(*d),
                    (Kind::Int(d, ..), Row::Spin(r)) => r.set_value(*d as f64),
                    _ => {}
                }
            }
            buf.set_text("");
        });
    }
    save.connect_activated(move |_| {
        let mut doc = read_doc();
        for (f, row) in rows.iter() {
            let v: Value = match row {
                Row::Switch(r) => r.is_active().into(),
                Row::Spin(r) => (r.value().round() as i64).into(),
            };
            set(&mut doc, f.sec, f.key, v);
        }
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        let arr: Array = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        set(&mut doc, "startup", "commands", Value::Array(arr));
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&p, doc.to_string()) {
            Ok(()) => toast(t("Panel ayarları kaydedildi")),
            Err(e) => toast(&format!("{}: {e}", t("Kaydedilemedi"))),
        }
    });

    page.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set_keeps_comments() {
        let mut doc: DocumentMut = "[bar]\nautohide = true        # yorum\n\n[startup]\ncommands = []  # ek\n".parse().unwrap();
        set(&mut doc, "bar", "autohide", false.into());
        set(&mut doc, "bar", "hot_zone", 8i64.into());
        let arr: Array = ["swaync", "udiskie &"].into_iter().collect();
        set(&mut doc, "startup", "commands", Value::Array(arr));
        set(&mut doc, "general", "workspaces", 7i64.into());
        let s = doc.to_string();
        assert!(s.contains("autohide = false        # yorum"), "{s}");
        assert!(s.contains("hot_zone = 8"), "{s}");
        assert!(s.contains(r#"commands = ["swaync", "udiskie &"]  # ek"#), "{s}");
        assert!(s.contains("[general]\nworkspaces = 7"), "{s}");
    }
}
