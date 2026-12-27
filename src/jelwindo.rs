//! "Jelwindo" sekmesi: jelwindo pencere yöneticisinin tüm ayarları.
//!
//! Dosya düzenleme mantığı `jelwindo_conf`'ta; burada yalnızca arayüz var. Değişiklikler "Kaydet"e
//! basılınca yazılır; jelwindo dosyayı izlediği için hemen uygular.

use crate::i18n::{t, tf};
use crate::jelwindo_conf::{self as conf, Edit, FieldVal, Session, Val};
use crate::palette::Rgb;
use adw::prelude::*;
use gtk::glib::translate::IntoGlib;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use toml_edit::TableLike;

// ------------------------------------------------------------------ tek değerli ayarlar

enum Kind {
    Bool(bool),
    /// varsayılan, alt sınır, üst sınır, adım
    Int(i64, i64, i64, i64),
    /// varsayılan, alt sınır, üst sınır, adım
    Num(f64, f64, f64, f64),
    /// Dosyada 0..1 arası oran, ekranda yüzde. Varsayılan, alt sınır, üst sınır (oran olarak)
    Percent(f64, f64, f64),
    /// Dosyada oran listesi, ekranda boşlukla ayrılmış yüzdeler. Varsayılan, alt sınır, üst sınır
    Percents(&'static [f64], f64, f64),
    Text(&'static str),
    /// varsayılan, (config değeri, açıklama)
    Choice(&'static str, &'static [(&'static str, &'static str)]),
    Color(&'static str),
}

impl Kind {
    fn default(&self) -> Val {
        match self {
            Kind::Bool(b) => Val::Bool(*b),
            Kind::Int(d, ..) => Val::Int(*d),
            Kind::Num(d, ..) | Kind::Percent(d, ..) => Val::Num(*d),
            Kind::Percents(d, ..) => Val::Nums(d.to_vec()),
            Kind::Text(d) | Kind::Choice(d, _) | Kind::Color(d) => Val::Str((*d).into()),
        }
    }
}

struct Field {
    key: &'static str,
    title: &'static str,
    sub: &'static str,
    kind: Kind,
}

const fn f(key: &'static str, title: &'static str, sub: &'static str, kind: Kind) -> Field {
    Field { key, title, sub, kind }
}

struct Group {
    sec: &'static [&'static str],
    title: &'static str,
    sub: &'static str,
    fields: &'static [Field],
}

/// Yalnızca bu yerleşimde etkili olan grup diğerlerinde devre dışı kalır
const SCROLL: &str = "scroll";

const LAYOUTS: &[(&str, &str)] =
    &[("dwindle", "İkiye bölen"), ("master", "Ana pencere ve yığın"), (SCROLL, "Yana kayan")];

const GROUPS: &[Group] = &[
    Group {
        sec: &["general"],
        title: "Genel",
        sub: "",
        fields: &[
            f("layout", "Yerleşim", "Yeni pencerelerin nasıl döşeneceği", Kind::Choice("dwindle", LAYOUTS)),
            f("gaps_in", "İç boşluk (px)", "Her pencerenin çevresindeki boşluk", Kind::Int(1, 0, 100, 1)),
            f("gaps_out", "Dış boşluk (px)", "Ekran kenarındaki boşluk", Kind::Int(10, 0, 200, 1)),
            f("border_size", "Kenarlık kalınlığı (px)", "", Kind::Int(1, 0, 20, 1)),
            f("workspaces", "Çalışma alanı sayısı", "", Kind::Int(10, 1, 100, 1)),
            f("focus_follows_mouse", "Odak fareyi izlesin", "", Kind::Bool(true)),
            f(
                "workspace_then_window",
                "Alandan sonra pencere seç",
                "SUPER basılıyken 2, sonra 4: 2. çalışma alanının 4. penceresi",
                Kind::Bool(true),
            ),
            f("background", "Arka plan rengi", "Duvar kağıdı yokken görünür", Kind::Color("#1e2326")),
        ],
    },
    Group {
        sec: &["scroll"],
        title: "Yana kayan yerleşim",
        sub: "Yalnızca \"Yana kayan\" yerleşimde etkilidir.",
        fields: &[
            f(
                "column_width",
                "Sütun genişliği (%)",
                "Yeni pencerenin ekrana göre genişliği",
                Kind::Percent(0.6667, 0.1, 1.0),
            ),
            f(
                "widths",
                "Sırayla geçilen genişlikler (%), boşlukla ayır (ör. 50 66.67 100)",
                "",
                Kind::Percents(&[0.5, 0.6667, 1.0], 0.1, 1.0),
            ),
        ],
    },
    Group {
        sec: &["colors"],
        title: "Kenarlık renkleri",
        sub: "Hedefler sekmesinde Jelwindo açıksa \"Uygula\" bunları paletten yeniden yazar.",
        fields: &[
            f("active_border", "Etkin pencere", "", Kind::Color("#a7c080")),
            f("inactive_border", "Etkin olmayan pencere", "", Kind::Color("#374145")),
        ],
    },
    Group {
        sec: &["input"],
        title: "Klavye ve fare",
        sub: "",
        fields: &[
            f("kb_layout", "Klavye düzeni", "", Kind::Text("tr")),
            f("kb_variant", "Düzen çeşidi (ör. f)", "", Kind::Text("")),
            f("kb_options", "XKB seçenekleri (ör. caps:escape)", "", Kind::Text("")),
            f("repeat_rate", "Tuş yineleme hızı", "Saniyedeki yineleme; 0 = kapalı", Kind::Int(25, 0, 200, 1)),
            f("repeat_delay", "Yineleme gecikmesi (ms)", "", Kind::Int(600, 50, 5000, 50)),
            f("sensitivity", "Fare hassasiyeti", "-1 (yavaş) ile 1 (hızlı) arası", Kind::Num(0.0, -1.0, 1.0, 0.05)),
            f("natural_scroll", "Doğal kaydırma (fare)", "", Kind::Bool(false)),
        ],
    },
    Group {
        sec: &["input", "touchpad"],
        title: "Dokunmatik yüzey",
        sub: "",
        fields: &[
            f("natural_scroll", "Doğal kaydırma", "", Kind::Bool(false)),
            f("tap", "Dokunarak tıkla", "", Kind::Bool(true)),
            f("scroll_factor", "Kaydırma çarpanı", "", Kind::Num(1.0, 0.1, 10.0, 0.1)),
            f("disable_while_typing", "Yazarken devre dışı bırak", "", Kind::Bool(true)),
            f("workspace_swipe", "Üç parmakla çalışma alanı değiştir", "", Kind::Bool(true)),
        ],
    },
    Group {
        sec: &["xwayland"],
        title: "X11 programları",
        sub: "Steam ve eski oyunlar gibi X11 programları için; xwayland-satellite ve Xwayland kurulu olmalı.",
        fields: &[
            f("enabled", "X11 desteği", "Değişiklik sonraki oturumda geçerli olur", Kind::Bool(true)),
            f("path", "xwayland-satellite komutu ya da yolu", "", Kind::Text("xwayland-satellite")),
        ],
    },
    Group {
        sec: &["cursor"],
        title: "İmleç",
        sub: "",
        fields: &[
            f("theme", "İmleç teması", "", Kind::Text("default")),
            f("size", "İmleç boyutu", "", Kind::Int(24, 8, 256, 2)),
        ],
    },
];

/// (config adı, açıklama, arg ipucu; boşsa arg kullanılmaz)
const ACTIONS: &[(&str, &str, &str)] = &[
    ("exec", "Komut çalıştır", "Komut (ör. ghostty)"),
    ("close", "Pencereyi kapat", ""),
    ("float", "Yüzen / döşeli", ""),
    ("fullscreen", "Tam ekran", ""),
    ("togglesplit", "Bölme yönünü değiştir", ""),
    ("cyclewidth", "Sütun genişliğini değiştir", ""),
    ("pseudo", "Pseudo döşeme", ""),
    ("focus", "Odağı taşı", "left, right, up ya da down"),
    ("movewindow", "Pencereyi taşı", "left, right, up ya da down"),
    ("workspace", "Çalışma alanına geç", "Numara ya da e+1 / e-1"),
    ("movetoworkspace", "Pencereyi çalışma alanına gönder", "Numara ya da e+1 / e-1"),
    ("togglespecial", "Özel alanı aç / kapat", "Özel alanın adı (ör. magic)"),
    ("movetospecial", "Pencereyi özel alana gönder", "Özel alanın adı (ör. magic)"),
    ("movemouse", "Fareyle taşı", ""),
    ("resizemouse", "Fareyle boyutlandır", ""),
    ("reload", "Ayarları yeniden yükle", ""),
    ("quit", "Oturumu kapat", ""),
];

pub fn available() -> bool {
    let running = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_lowercase().contains("jelwindo"));
    conf::path().exists() || running || crate::panel::which("jelwindo") || conf::example().is_some()
}

// ------------------------------------------------------------------ sayfa durumu

#[derive(Clone, Copy, PartialEq)]
enum List {
    Output,
    Bind,
    Rule,
    Env,
    Startup,
}

struct ListUi {
    kind: List,
    group: adw::PreferencesGroup,
    rows: Vec<adw::ActionRow>,
}

struct Page {
    root: adw::Bin,
    toast: Box<dyn Fn(&str)>,
    session: RefCell<Option<Session>>,
    view: RefCell<Option<adw::ToolbarView>>,
    lists: RefCell<Vec<ListUi>>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    /// Her yeniden yüklemede artar; açık kalmış bir düzenleme penceresi eski sırayla yazamasın
    generation: Cell<u32>,
    /// Sayfa açık kaldıkça son kenarlık kalınlığını hatırlar (yeniden yüklemede de)
    border: Cell<conf::BorderToggle>,
    /// Kenarlık kapalıyken devre dışı kalan renk grubu
    border_colors: RefCell<Option<adw::PreferencesGroup>>,
    /// Yerleşim "scroll" değilken devre dışı kalan grup
    scroll_group: RefCell<Option<adw::PreferencesGroup>>,
}
type P = Rc<Page>;

pub fn page(toast: impl Fn(&str) + 'static) -> gtk::Widget {
    let p: P = Rc::new(Page {
        root: adw::Bin::new(),
        toast: Box::new(toast),
        session: RefCell::new(None),
        view: RefCell::new(None),
        lists: RefCell::new(vec![]),
        monitor: RefCell::new(None),
        generation: Cell::new(0),
        border: Cell::default(),
        border_colors: RefCell::new(None),
        scroll_group: RefCell::new(None),
    });
    load(&p);
    watch(&p);
    p.root.clone().upcast()
}

/// Dosya dışarıdan değişince (Uygula, elle düzenleme) kaydedilmemiş değişiklik yoksa yeniden yükler
fn watch(p: &P) {
    let file = gio::File::for_path(conf::path());
    let Ok(mon) = file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) else { return };
    let pending = Rc::new(Cell::new(false));
    let p2 = p.clone();
    mon.connect_changed(move |_, _, _, _| {
        if pending.replace(true) {
            return;
        }
        let (p, pending) = (p2.clone(), pending.clone());
        glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
            pending.set(false);
            if p.root.root().is_none() {
                p.monitor.take(); // pencere kapandı (ör. dil değişti)
                return;
            }
            let text = std::fs::read_to_string(conf::path()).ok();
            let keep = p.session.borrow().as_ref().is_some_and(|s| s.dirty() || Some(&s.base) == text.as_ref());
            if !keep {
                load(&p);
            }
        });
    });
    *p.monitor.borrow_mut() = Some(mon);
}

fn load(p: &P) {
    p.generation.set(p.generation.get() + 1);
    p.session.take();
    p.view.take();
    p.lists.borrow_mut().clear();
    p.border_colors.take();
    p.scroll_group.take();
    let path = conf::path();
    let opened = match std::fs::read_to_string(&path) {
        Ok(text) => Session::open(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            p.root.set_child(Some(&missing_view(p)));
            return;
        }
        Err(e) => Err(format!("{}: {e}", path.display())),
    };
    match opened {
        Ok(s) => {
            *p.session.borrow_mut() = Some(s);
            let v = form(p);
            p.root.set_child(Some(&v));
        }
        Err(e) => p.root.set_child(Some(&error_view(p, &e))),
    }
}

fn missing_view(p: &P) -> gtk::Widget {
    let example = conf::example();
    let desc = match &example {
        Some(e) => tf("{} henüz yok. Örnek ayardan oluşturulabilir:\n{}", &[&conf::path().display(), &e.display()]),
        None => tf("{} henüz yok. Temel kısayollarla küçük bir dosya oluşturulabilir.", &[&conf::path().display()]),
    };
    let btn = pill(t("Ayar dosyasını oluştur"));
    let p = p.clone();
    btn.connect_clicked(move |_| {
        match conf::create(&conf::path(), example.as_deref()) {
            Ok(()) => (p.toast)(t("Ayar dosyası oluşturuldu")),
            Err(e) => (p.toast)(&format!("{}: {e}", t("Kaydedilemedi"))),
        }
        load(&p);
    });
    status("document-new-symbolic", t("Ayar dosyası yok"), &desc, &btn)
}

fn error_view(p: &P, err: &str) -> gtk::Widget {
    let btn = pill(t("Yeniden dene"));
    let desc = format!("{}\n{}", conf::path().display(), t("Dosyaya dokunulmadı. Hatayı bir metin düzenleyicide düzeltip yeniden dene."));
    let col = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let l = gtk::Label::builder().label(err).wrap(true).xalign(0.0).halign(gtk::Align::Center).build();
    l.add_css_class("monospace");
    col.append(&l);
    col.append(&btn);
    let p = p.clone();
    btn.connect_clicked(move |_| load(&p));
    status("dialog-warning-symbolic", t("Ayar dosyası okunamadı"), &desc, &col)
}

fn pill(label: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(label).halign(gtk::Align::Center).build();
    b.add_css_class("pill");
    b.add_css_class("suggested-action");
    b
}

fn status(icon: &str, title: &str, desc: &str, child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(glib::markup_escape_text(desc).as_str())
        .child(child)
        .build()
        .upcast()
}

// ------------------------------------------------------------------ form

fn form(p: &P) -> gtk::Widget {
    let page = adw::PreferencesPage::new();
    let head = adw::PreferencesGroup::builder()
        .title("Jelwindo")
        .description(&format!(
            "{} · {}",
            glib::markup_escape_text(&conf::path().display().to_string()),
            t("Kaydedince jelwindo hemen uygular.")
        ))
        .build();
    page.add(&head);

    for g in GROUPS {
        let group = scalar_group(p, g);
        page.add(&group);
        if g.sec == ["colors"] {
            // Genel grubu daha önce kuruldu; anahtarın hâlini session'dan al
            let on = p.session.borrow().as_ref().is_some_and(|s| border_width(s) > 0);
            group.set_sensitive(on);
            *p.border_colors.borrow_mut() = Some(group);
        } else if g.sec == [SCROLL] {
            *p.scroll_group.borrow_mut() = Some(group);
            update_scroll(p);
        }
        if g.title == "İmleç" {
            for kind in [List::Output, List::Bind, List::Rule, List::Env, List::Startup] {
                let group = list_group(p, kind);
                page.add(&group);
                p.lists.borrow_mut().push(ListUi { kind, group, rows: vec![] });
                fill_list(p, kind);
            }
        }
    }

    // Kaydedilmemiş değişiklik varken görünen alt çubuk
    let bar = gtk::ActionBar::new();
    let l = gtk::Label::new(Some(t("Kaydedilmemiş değişiklikler")));
    l.add_css_class("dim-label");
    bar.pack_start(&l);
    let save_btn = gtk::Button::with_label(t("Kaydet"));
    save_btn.add_css_class("suggested-action");
    let discard = gtk::Button::with_label(t("Vazgeç"));
    bar.pack_end(&save_btn);
    bar.pack_end(&discard);
    {
        let p = p.clone();
        save_btn.connect_clicked(move |_| save(&p));
    }
    {
        let p = p.clone();
        discard.connect_clicked(move |_| load(&p));
    }

    let view = adw::ToolbarView::new();
    view.set_content(Some(&page));
    view.add_bottom_bar(&bar);
    view.set_reveal_bottom_bars(false);
    *p.view.borrow_mut() = Some(view.clone());
    view.upcast()
}

fn save(p: &P) {
    let res = match p.session.borrow_mut().as_mut() {
        Some(s) => s.save(&conf::path()),
        None => return,
    };
    match res {
        Ok(external) => {
            (p.toast)(t("Jelwindo ayarları kaydedildi"));
            if external {
                load(p); // başkasının yazdığı değerler de görünsün
            } else {
                update_bar(p);
            }
        }
        Err(e) => {
            let d = adw::AlertDialog::new(Some(t("Kaydedilemedi")), Some(&e));
            d.add_response("ok", t("Tamam"));
            d.present(Some(&p.root));
        }
    }
}

fn update_bar(p: &P) {
    let dirty = p.session.borrow().as_ref().is_some_and(Session::dirty);
    if let Some(v) = p.view.borrow().as_ref() {
        v.set_reveal_bottom_bars(dirty);
    }
}

/// Oturumda değişiklik yapar; hata varsa bildirir
fn change(p: &P, f: impl FnOnce(&mut Session) -> Result<(), String>) -> Result<(), String> {
    let res = p.session.borrow_mut().as_mut().map(f).unwrap_or(Ok(()));
    update_bar(p);
    res
}

fn border_width(s: &Session) -> i64 {
    match conf::value(conf::section(&s.doc, &["general"]), "border_size", &Val::Int(1)) {
        Val::Int(w) => w,
        _ => 1,
    }
}

/// Yana kayan yerleşimin grubunu seçili yerleşime göre açar / kapatır
fn update_scroll(p: &P) {
    let on = p.session.borrow().as_ref().and_then(|s| conf::section(&s.doc, &["general"])).is_some_and(|g| text(g, "layout").trim() == SCROLL);
    if let Some(g) = p.scroll_group.borrow().as_ref() {
        g.set_sensitive(on);
    }
}

/// Anahtar ile kalınlık satırını iki yönlü bağlar. Dosyaya yazan yalnızca kalınlık satırıdır.
fn link_border(p: &P, on: &adw::SwitchRow, width: &adw::SpinRow) {
    let show = {
        let (p, on) = (p.clone(), on.clone());
        move |w: &adw::SpinRow| {
            let mut b = p.border.get();
            let active = b.seen(w.value().round() as i64);
            p.border.set(b);
            on.set_active(active);
            w.set_sensitive(active); // gizlenseydi art arda "−" basışı alttaki satıra giderdi
            if let Some(g) = p.border_colors.borrow().as_ref() {
                g.set_sensitive(active);
            }
        }
    };
    show(width);
    width.connect_value_notify(show);
    let (p, width) = (p.clone(), width.clone());
    on.connect_active_notify(move |r| {
        width.set_value(p.border.get().width(r.is_active(), width.value().round() as i64) as f64);
    });
}

fn scalar_group(p: &P, g: &'static Group) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(t(g.title)).build();
    if !g.sub.is_empty() {
        group.set_description(Some(t(g.sub)));
    }
    let session = p.session.borrow();
    let tbl = session.as_ref().and_then(|s| conf::section(&s.doc, g.sec));
    let border = adw::SwitchRow::builder()
        .title(t("Pencere kenarlıkları"))
        .subtitle(t("Kapalıyken pencerelerin çevresinde çizgi çizilmez"))
        .build();
    if g.fields.iter().any(|f| f.key == "border_size") {
        group.add(&border);
    }
    for fld in g.fields {
        let def = fld.kind.default();
        let cur = conf::value(tbl, fld.key, &def);
        let set = {
            let p = p.clone();
            move |v: Val| {
                if let Err(e) = change(&p, |s| s.set(g.sec, fld.key, v, &fld.kind.default())) {
                    (p.toast)(&e);
                }
                if fld.key == "layout" {
                    update_scroll(&p);
                }
            }
        };
        let mut sub = if fld.sub.is_empty() { String::new() } else { t(fld.sub).to_string() };
        if let Some(raw) = conf::unreadable(tbl, fld.key, &def) {
            // Satır varsayılanı gösterir; dosyadaki değer elle değiştirilene kadar durur
            sub = tf("Dosyadaki değer geçersiz: {}", &[&glib::markup_escape_text(&raw)]);
        }
        let row = scalar_row(&fld.kind, t(fld.title), &sub, cur, set);
        group.add(&row);
        if let (true, Some(w)) = (fld.key == "border_size", row.downcast_ref::<adw::SpinRow>()) {
            link_border(p, &border, w);
        }
    }
    group
}

fn scalar_row(kind: &Kind, title: &str, sub: &str, cur: Val, set: impl Fn(Val) + 'static) -> gtk::Widget {
    match (kind, cur) {
        (Kind::Bool(_), Val::Bool(b)) => {
            let r = adw::SwitchRow::builder().title(title).subtitle(sub).active(b).build();
            r.connect_active_notify(move |r| set(Val::Bool(r.is_active())));
            r.upcast()
        }
        (Kind::Int(_, lo, hi, step), Val::Int(v)) => {
            let r = spin(title, sub, v as f64, *lo as f64, *hi as f64, *step as f64, 0);
            r.connect_value_notify(move |r| set(Val::Int(r.value().round() as i64)));
            r.upcast()
        }
        (Kind::Num(_, lo, hi, step), Val::Num(v)) => {
            let r = spin(title, sub, v, *lo, *hi, *step, 2);
            r.connect_value_notify(move |r| set(Val::Num(conf::snap(r.value(), v, 100.0))));
            r.upcast()
        }
        (Kind::Percent(_, lo, hi), Val::Num(v)) => {
            let r = spin(title, sub, v * 100.0, lo * 100.0, hi * 100.0, 1.0, 2);
            r.connect_value_notify(move |r| set(Val::Num(conf::snap(r.value() / 100.0, v, 10_000.0))));
            r.upcast()
        }
        (Kind::Percents(_, lo, hi), Val::Nums(v)) => {
            let r = entry(title, &conf::percents(&v));
            if !sub.is_empty() {
                r.set_tooltip_markup(Some(sub)); // EntryRow'da alt yazı yok
                r.add_css_class("error");
            }
            let (lo, hi) = (*lo, *hi);
            r.connect_changed(move |r| {
                let new = conf::parse_percents(&r.text(), &v, lo, hi);
                if new.is_some() {
                    r.remove_css_class("error");
                } else {
                    r.add_css_class("error");
                }
                // Geçersizken dosyadaki değere dön: yarım yazılmış bir liste kaydedilmesin
                set(Val::Nums(new.unwrap_or_else(|| v.clone())));
            });
            r.upcast()
        }
        (Kind::Choice(_, opts), Val::Str(v)) => {
            let mut names: Vec<String> = opts.iter().map(|o| o.0.to_string()).collect();
            let mut labels: Vec<String> = opts.iter().map(|o| format!("{} ({})", t(o.1), o.0)).collect();
            if !names.contains(&v) {
                names.push(v.clone());
                labels.push(v.clone());
            }
            let strs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let r = adw::ComboRow::builder()
                .title(title)
                .subtitle(sub)
                .model(&gtk::StringList::new(&strs))
                .selected(names.iter().position(|n| *n == v).unwrap_or(0) as u32)
                .build();
            r.connect_selected_notify(move |r| {
                if let Some(n) = names.get(r.selected() as usize) {
                    set(Val::Str(n.clone()));
                }
            });
            r.upcast()
        }
        (Kind::Color(def), Val::Str(v)) => {
            let r = adw::ActionRow::builder().title(title).subtitle(sub).build();
            let hex = gtk::Label::new(Some(&v));
            hex.add_css_class("mono");
            hex.add_css_class("dim-label");
            let btn = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::builder().with_alpha(false).build()));
            btn.set_valign(gtk::Align::Center);
            if let Some(c) = parse_color(&v).or_else(|| parse_color(def)) {
                btn.set_rgba(&c);
            }
            let hex2 = hex.clone();
            btn.connect_rgba_notify(move |b| {
                let c = b.rgba();
                let to = |x: f32| (x * 255.0).round() as u8;
                let s = Rgb(to(c.red()), to(c.green()), to(c.blue())).hex();
                hex2.set_text(&s);
                set(Val::Str(s));
            });
            r.add_suffix(&hex);
            r.add_suffix(&btn);
            r.set_activatable_widget(Some(&btn));
            r.upcast()
        }
        (_, v) => {
            let r = entry(title, if let Val::Str(s) = &v { s } else { "" });
            r.connect_changed(move |r| set(Val::Str(r.text().trim().into())));
            r.upcast()
        }
    }
}

/// #rgb, #rrggbb, #rrggbbaa (jelwindo'nun kabul ettikleri)
fn parse_color(s: &str) -> Option<gdk::RGBA> {
    let s = s.trim();
    s.starts_with('#').then(|| gdk::RGBA::parse(s).ok()).flatten()
}

fn spin(title: &str, sub: &str, v: f64, lo: f64, hi: f64, step: f64, digits: u32) -> adw::SpinRow {
    // Dosyadaki değer sınır dışındaysa sınırı ona göre genişlet: göstermek değeri değiştirmesin
    let adj = gtk::Adjustment::new(v, lo.min(v), hi.max(v), step, step * 10.0, 0.0);
    adw::SpinRow::builder().title(title).subtitle(sub).adjustment(&adj).digits(digits).build()
}

fn entry(title: &str, text: &str) -> adw::EntryRow {
    let r = adw::EntryRow::builder().title(title).build();
    r.set_text(text);
    r
}

// ------------------------------------------------------------------ listeler

fn list_group(p: &P, kind: List) -> adw::PreferencesGroup {
    let (title, desc) = match kind {
        List::Output => (t("Ekranlar"), t("\"*\" adı, kendi girdisi olmayan her ekrana uygulanır.")),
        List::Bind => (t("Kısayollar"), t("Aynı tuşa birden çok kısayol verilirse hepsi çalışır.")),
        List::Rule => (t("Pencere kuralları"), t("Eşleşen pencerelere uygulanır.")),
        List::Env => (t("Ortam değişkenleri"), t("jelwindo'nun başlattığı uygulamalara verilir; ~ ve $HOME açılır.")),
        List::Startup => (t("Başlangıç komutları"), t("jelwindo açılırken çalışır.")),
    };
    let g = adw::PreferencesGroup::builder().title(title).description(desc).build();
    let add = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text(t("Ekle"))
        .valign(gtk::Align::Center)
        .build();
    add.add_css_class("flat");
    let p = p.clone();
    add.connect_clicked(move |_| edit_dialog(&p, kind, None));
    g.set_header_suffix(Some(&add));
    g
}

fn text(tbl: &dyn TableLike, key: &str) -> String {
    match conf::value(Some(tbl), key, &Val::Str(String::new())) {
        Val::Str(s) => s,
        _ => String::new(),
    }
}

/// Listenin satırları: (başlık, alt yazı)
fn list_items(s: &Session, kind: List) -> Vec<(String, String)> {
    let doc = &s.doc;
    match kind {
        List::Bind => conf::entries(doc, "bind")
            .iter()
            .map(|e| {
                let (action, arg) = (text(*e, "action"), text(*e, "arg"));
                let name = ACTIONS.iter().find(|a| a.0 == action).map(|a| t(a.1).to_string()).unwrap_or(action);
                (text(*e, "key"), if arg.is_empty() { name } else { format!("{name}: {arg}") })
            })
            .collect(),
        List::Rule => conf::entries(doc, "rule").iter().map(|e| rule_summary(*e)).collect(),
        List::Output => conf::entries(doc, "output")
            .iter()
            .map(|e| {
                let scale = match conf::value(Some(*e), "scale", &Val::Num(0.0)) {
                    Val::Num(n) if n > 0.0 => format!("{n}×"),
                    _ => t("otomatik ölçek").into(),
                };
                let or = |k: &str, d: &str| Some(text(*e, k)).filter(|s| !s.is_empty()).unwrap_or(d.into());
                (text(*e, "name"), format!("{} · {scale} · {}", or("mode", "preferred"), or("position", "auto")))
            })
            .collect(),
        List::Env => conf::env(doc),
        List::Startup => conf::commands(doc).into_iter().map(|c| (c, String::new())).collect(),
    }
}

fn rule_summary(e: &dyn TableLike) -> (String, String) {
    let (app, title) = (text(e, "app_id"), text(e, "title"));
    let name = match (app.is_empty(), title.is_empty()) {
        (false, false) => format!("{app} · {title}"),
        (false, true) => app,
        (true, false) => tf("başlık: {}", &[&title]),
        (true, true) => t("eşleşme yok (atlanır)").into(),
    };
    let on = |k: &str, d: bool| conf::value(Some(e), k, &Val::Bool(d)) == Val::Bool(true);
    let mut what: Vec<String> = Vec::new();
    if let Val::Num(o) = conf::value(Some(e), "opacity", &Val::Num(1.0)) {
        if o != 1.0 {
            what.push(tf("opaklık {}", &[&o]));
        }
    }
    for (k, label) in [("float", "yüzen"), ("pin", "sabitlenmiş"), ("fullscreen", "tam ekran")] {
        if on(k, false) {
            what.push(t(label).into());
        }
    }
    if !on("border", true) {
        what.push(t("kenarlıksız").into());
    }
    if let Val::Int(w) = conf::value(Some(e), "workspace", &Val::Int(0)) {
        if w != 0 {
            what.push(tf("çalışma alanı {}", &[&w]));
        }
    }
    (name, what.join(", "))
}

fn fill_list(p: &P, kind: List) {
    let items = p.session.borrow().as_ref().map(|s| list_items(s, kind)).unwrap_or_default();
    let mut lists = p.lists.borrow_mut();
    let Some(l) = lists.iter_mut().find(|l| l.kind == kind) else { return };
    for r in l.rows.drain(..) {
        l.group.remove(&r);
    }
    if items.is_empty() {
        let r = adw::ActionRow::builder().title(t("Henüz yok")).build();
        r.add_css_class("dim-label");
        l.group.add(&r);
        l.rows.push(r);
    }
    for (i, (title, sub)) in items.into_iter().enumerate() {
        // Komutlarda & ve < olabilir: işaretleme kapalı
        let r = adw::ActionRow::builder().use_markup(false).activatable(true).build();
        r.set_title(&title);
        r.set_subtitle(&sub);
        let del = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .tooltip_text(t("Sil"))
            .valign(gtk::Align::Center)
            .build();
        del.add_css_class("flat");
        {
            let p = p.clone();
            del.connect_clicked(move |_| {
                let e = match kind {
                    List::Bind => Edit::Del { list: "bind", idx: i },
                    List::Rule => Edit::Del { list: "rule", idx: i },
                    List::Output => Edit::Del { list: "output", idx: i },
                    List::Env => Edit::EnvDel { key: title.clone() },
                    List::Startup => Edit::CmdDel { idx: i },
                };
                if let Err(e) = change(&p, |s| s.push(e)) {
                    (p.toast)(&e);
                }
                // Tıklanan düğme listeden silineceği için sinyal bittikten sonra yenile
                let p = p.clone();
                glib::idle_add_local_once(move || fill_list(&p, kind));
            });
        }
        let edit = gtk::Button::builder()
            .icon_name("document-edit-symbolic")
            .tooltip_text(t("Düzenle"))
            .valign(gtk::Align::Center)
            .build();
        edit.add_css_class("flat");
        {
            let p = p.clone();
            edit.connect_clicked(move |_| edit_dialog(&p, kind, Some(i)));
        }
        r.add_suffix(&edit);
        r.add_suffix(&del);
        let p = p.clone();
        r.connect_activated(move |_| edit_dialog(&p, kind, Some(i)));
        l.group.add(&r);
        l.rows.push(r);
    }
}

// ------------------------------------------------------------------ düzenleme pencereleri

/// Pencerenin alanları + "Tamam"a basınca üretilecek değişiklik
type Form = (Vec<adw::PreferencesGroup>, Box<dyn Fn() -> Result<Edit, String>>);

fn edit_dialog(p: &P, kind: List, idx: Option<usize>) {
    let (groups, make): Form = {
        let session = p.session.borrow();
        let Some(s) = session.as_ref() else { return };
        let item = |list: &str| idx.and_then(|i| conf::entries(&s.doc, list).get(i).copied());
        match kind {
            List::Bind => bind_form(item("bind"), idx),
            List::Rule => rule_form(item("rule"), idx),
            List::Output => output_form(item("output"), idx),
            List::Env => env_form(idx.and_then(|i| conf::env(&s.doc).into_iter().nth(i))),
            List::Startup => startup_form(idx.and_then(|i| conf::commands(&s.doc).into_iter().nth(i)), idx),
        }
    };
    let title = match kind {
        List::Bind => t("Kısayol"),
        List::Rule => t("Pencere kuralı"),
        List::Output => t("Ekran"),
        List::Env => t("Ortam değişkeni"),
        List::Startup => t("Başlangıç komutu"),
    };

    let page = adw::PreferencesPage::new();
    for g in &groups {
        page.add(g);
    }
    let header = adw::HeaderBar::builder().show_end_title_buttons(false).show_start_title_buttons(false).build();
    let cancel = gtk::Button::with_label(t("İptal"));
    let ok = gtk::Button::with_label(t("Tamam"));
    ok.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&ok);
    let error = adw::Banner::new("");
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&error);
    view.set_content(Some(&page));
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(520)
        .content_height(if matches!(kind, List::Env | List::Startup) { 260 } else { 560 })
        .child(&view)
        .build();

    let d = dialog.clone();
    cancel.connect_clicked(move |_| {
        d.close();
    });
    let generation = p.generation.get();
    let d = dialog.clone();
    let p2 = p.clone();
    ok.connect_clicked(move |_| {
        let res = if p2.generation.get() != generation {
            Err(t("Ayar dosyası bu sırada değişti; pencereyi kapatıp yeniden aç").into())
        } else {
            make().and_then(|e| change(&p2, |s| s.push(e)))
        };
        match res {
            Ok(()) => {
                d.close();
                fill_list(&p2, kind);
            }
            Err(e) => {
                error.set_use_markup(false);
                error.set_title(&e);
                error.set_revealed(true);
            }
        }
    });
    dialog.present(Some(&p.root));
}

fn field(key: &'static str, val: Val, def: Option<Val>) -> FieldVal {
    FieldVal { key, val, def }
}
fn str_field(key: &'static str, row: &adw::EntryRow) -> FieldVal {
    field(key, Val::Str(row.text().trim().into()), Some(Val::Str(String::new())))
}
fn text_of(e: Option<&dyn TableLike>, key: &str, def: &str) -> String {
    match conf::value(e, key, &Val::Str(def.into())) {
        Val::Str(s) => s,
        _ => def.into(),
    }
}
fn switch(e: Option<&dyn TableLike>, key: &str, def: bool, title: &str, sub: &str) -> adw::SwitchRow {
    let on = conf::value(e, key, &Val::Bool(def)) == Val::Bool(true);
    adw::SwitchRow::builder().title(title).subtitle(sub).active(on).build()
}
fn num_of(e: Option<&dyn TableLike>, key: &str, def: f64) -> f64 {
    match conf::value(e, key, &Val::Num(def)) {
        Val::Num(n) => n,
        _ => def,
    }
}

fn bind_form(e: Option<&dyn TableLike>, idx: Option<usize>) -> Form {
    let g = adw::PreferencesGroup::builder()
        .description(t("Tuşları yakala ya da elle yaz: SUPER+Q, SUPER+mouse:272, SUPER+wheel_up, code:31"))
        .build();
    let key = entry(t("Tuş"), &text_of(e, "key", ""));
    let warn = gtk::Label::builder().xalign(0.0).wrap(true).margin_top(6).margin_start(12).visible(false).build();
    warn.add_css_class("warning");
    warn.add_css_class("caption");
    key.add_suffix(&capture_button(&key));
    let check = {
        let warn = warn.clone();
        move |k: &adw::EntryRow| {
            let msg = Some(k.text()).filter(|s| !s.is_empty()).and_then(|s| conf::key_problem(&s, known_keysym));
            warn.set_visible(msg.is_some());
            warn.set_text(&msg.unwrap_or_default());
        }
    };
    check(&key);
    key.connect_changed(check);
    g.add(&key);
    g.add(&warn);

    let cur = text_of(e, "action", "exec");
    let mut names: Vec<String> = ACTIONS.iter().map(|a| a.0.to_string()).collect();
    let mut labels: Vec<String> = ACTIONS.iter().map(|a| format!("{} ({})", t(a.1), a.0)).collect();
    if !names.contains(&cur) {
        names.push(cur.clone());
        labels.push(cur.clone());
    }
    let strs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let g2 = adw::PreferencesGroup::new();
    let action = adw::ComboRow::builder()
        .title(t("Eylem"))
        .model(&gtk::StringList::new(&strs))
        .selected(names.iter().position(|n| *n == cur).unwrap_or(0) as u32)
        .build();
    g2.add(&action);
    let arg = entry("", &text_of(e, "arg", ""));
    g2.add(&arg);
    // Eyleme göre arg alanının adı değişir; parametresiz eylemde gizlenir (ve boş yazılır)
    let hint = {
        let arg = arg.clone();
        move |r: &adw::ComboRow| {
            let h = ACTIONS.get(r.selected() as usize).map(|a| a.2);
            arg.set_title(match h {
                Some(h) if !h.is_empty() => t(h),
                _ => t("Parametre"),
            });
            arg.set_visible(h != Some(""));
        }
    };
    hint(&action);
    action.connect_selected_notify(hint);
    let repeat = switch(e, "repeat", false, t("Basılı tutunca yinele"), "");
    let locked = switch(e, "locked", false, t("Ekran kilitliyken de çalış"), "");
    g2.add(&repeat);
    g2.add(&locked);

    let make = move || {
        let k = key.text().trim().to_string();
        if k.is_empty() || k.ends_with('+') {
            return Err(t("tuş eksik (örn. SUPER+Q)").to_string());
        }
        let act = names.get(action.selected() as usize).cloned().unwrap_or_default();
        let value = if arg.get_visible() { arg.text().trim().to_string() } else { String::new() };
        if !conf::valid_arg(&act, &value) {
            return Err(tf("bu eylem için değer gerekli: {}", &[&arg.title()]));
        }
        if matches!(act.as_str(), "movemouse" | "resizemouse") && !k.contains("mouse:") {
            return Err(t("fareyle taşıma ve boyutlandırma bir fare düğmesi ister (örn. SUPER+mouse:272)").to_string());
        }
        Ok(Edit::Put {
            list: "bind",
            idx,
            fields: vec![
                field("key", Val::Str(k), None),
                field("action", Val::Str(act), None),
                field("arg", Val::Str(value), Some(Val::Str(String::new()))),
                field("repeat", Val::Bool(repeat.is_active()), Some(Val::Bool(false))),
                field("locked", Val::Bool(locked.is_active()), Some(Val::Bool(false))),
            ],
        })
    };
    (vec![g, g2], Box::new(make))
}

fn rule_form(e: Option<&dyn TableLike>, idx: Option<usize>) -> Form {
    let g = adw::PreferencesGroup::builder()
        .title(t("Eşleşme"))
        .description(t("Yalnızca ^ $ ve .* desteklenir. Boş alana bakılmaz; tüm pencereler için .* yaz."))
        .build();
    let app = entry(t("Uygulama kimliği (app_id, ör. ^code$)"), &text_of(e, "app_id", ""));
    let title = entry(t("Pencere başlığı"), &text_of(e, "title", ""));
    g.add(&app);
    g.add(&title);
    let g2 = adw::PreferencesGroup::builder().title(t("Uygulanacaklar")).build();
    let old_opacity = num_of(e, "opacity", 1.0);
    let opacity = spin(t("Opaklık"), "", old_opacity, 0.0, 1.0, 0.05, 2);
    let float = switch(e, "float", false, t("Yüzen aç"), "");
    let pin = switch(e, "pin", false, t("Sabitle"), t("Her çalışma alanında görünür"));
    let border = switch(e, "border", true, t("Kenarlık"), "");
    let full = switch(e, "fullscreen", false, t("Tam ekran aç"), "");
    let ws = match conf::value(e, "workspace", &Val::Int(0)) {
        Val::Int(n) => n as f64,
        _ => 0.0,
    };
    let ws = spin(t("Çalışma alanı"), t("0: değiştirme"), ws, 0.0, 99.0, 1.0, 0);
    g2.add(&opacity);
    for r in [&float, &pin, &border, &full] {
        g2.add(r);
    }
    g2.add(&ws);
    let make = move || {
        if app.text().trim().is_empty() && title.text().trim().is_empty() {
            return Err(t("uygulama kimliği ya da başlık gerekli").to_string()); // jelwindo böyle kuralı atlar
        }
        Ok(Edit::Put {
            list: "rule",
            idx,
            fields: vec![
                str_field("app_id", &app),
                str_field("title", &title),
                field("opacity", Val::Num(conf::snap(opacity.value(), old_opacity, 100.0)), Some(Val::Num(1.0))),
                field("float", Val::Bool(float.is_active()), Some(Val::Bool(false))),
                field("pin", Val::Bool(pin.is_active()), Some(Val::Bool(false))),
                field("border", Val::Bool(border.is_active()), Some(Val::Bool(true))),
                field("fullscreen", Val::Bool(full.is_active()), Some(Val::Bool(false))),
                field("workspace", Val::Int(ws.value().round() as i64), Some(Val::Int(0))),
            ],
        })
    };
    (vec![g, g2], Box::new(make))
}

/// Bağlı ekranlar: "eDP-2"
fn connectors() -> Vec<String> {
    let Some(d) = gdk::Display::default() else { return vec![] };
    let mons = d.monitors();
    (0..mons.n_items())
        .filter_map(|i| mons.item(i).and_downcast::<gdk::Monitor>()?.connector().map(|c| c.to_string()))
        .collect()
}

fn output_form(e: Option<&dyn TableLike>, idx: Option<usize>) -> Form {
    let g = adw::PreferencesGroup::builder().description(tf("Bağlı ekranlar: {}", &[&connectors().join(", ")])).build();
    let name = entry(t("Ad (\"*\" = tüm ekranlar)"), &text_of(e, "name", "*"));
    let mode = entry(t("Kip (preferred ya da 1920x1200@144)"), &text_of(e, "mode", "preferred"));
    let old_scale = num_of(e, "scale", 0.0);
    let scale = spin(t("Ölçek"), t("0: otomatik"), old_scale, 0.0, 4.0, 0.25, 2);
    let pos = entry(t("Konum (auto ya da 0x0)"), &text_of(e, "position", "auto"));
    g.add(&name);
    g.add(&mode);
    g.add(&scale);
    g.add(&pos);
    let make = move || {
        let get = |r: &adw::EntryRow| r.text().trim().to_string();
        let (n, m, ps) = (get(&name), get(&mode), get(&pos));
        if n.is_empty() {
            return Err(t("ekran adı boş olamaz").to_string());
        }
        if !conf::valid_mode(&m) {
            return Err(tf("geçersiz kip: {}", &[&m]));
        }
        if scale.value() > 0.0 && scale.value() < 0.5 {
            return Err(t("ölçek 0 (otomatik) ya da en az 0,5 olmalı").to_string());
        }
        if !conf::valid_position(&ps) {
            return Err(tf("geçersiz konum: {}", &[&ps]));
        }
        Ok(Edit::Put {
            list: "output",
            idx,
            fields: vec![
                field("name", Val::Str(n), None),
                field("mode", Val::Str(m), Some(Val::Str("preferred".into()))),
                field("scale", Val::Num(conf::snap(scale.value(), old_scale, 100.0)), Some(Val::Num(0.0))),
                field("position", Val::Str(ps), Some(Val::Str("auto".into()))),
            ],
        })
    };
    (vec![g], Box::new(make))
}

fn env_form(cur: Option<(String, String)>) -> Form {
    let g = adw::PreferencesGroup::new();
    let old = cur.as_ref().map(|c| c.0.clone());
    let (k, v) = cur.unwrap_or_default();
    let key = entry(t("Ad"), &k);
    let val = entry(t("Değer"), &v);
    g.add(&key);
    g.add(&val);
    let make = move || {
        let k = key.text().trim().to_string();
        if k.is_empty() || k.contains(['=', ' ', '\t']) {
            return Err(t("geçersiz değişken adı").to_string());
        }
        Ok(Edit::EnvPut { old: old.clone(), key: k, val: val.text().into() })
    };
    (vec![g], Box::new(make))
}

fn startup_form(cur: Option<String>, idx: Option<usize>) -> Form {
    let g = adw::PreferencesGroup::new();
    let cmd = entry(t("Komut (ör. ghostty)"), &cur.unwrap_or_default());
    g.add(&cmd);
    let make = move || {
        let c = cmd.text().trim().to_string();
        if c.is_empty() {
            return Err(t("komut boş olamaz").to_string());
        }
        Ok(Edit::CmdPut { idx, val: c })
    };
    (vec![g], Box::new(make))
}

// ------------------------------------------------------------------ tuş yakalama

/// GDK, XF86 tuşlarının adını öneksiz de verebiliyor; jelwindo (xkb) adıyla döner
fn keysym_name(k: gdk::Key) -> Option<String> {
    let n = k.name()?.to_string();
    let xf86 = (0x1008_0000..0x1009_0000).contains(&k.into_glib());
    Some(if xf86 && !n.starts_with("XF86") { format!("XF86{n}") } else { n })
}

fn known_keysym(name: &str) -> bool {
    let known = |n: &str| gdk::Key::from_name(n).is_some_and(|k| k != gdk::Key::VoidSymbol);
    known(name) || name.strip_prefix("XF86").is_some_and(known)
}

/// "Tuşlara bas" düğmesi: etkinken basılan ilk (değiştirici olmayan) tuşu `row`a yazar.
/// Yakalarken pencere yöneticisinin kendi kısayollarını durdurmasını ister, yoksa SUPER+Q bize ulaşmaz.
fn capture_button(row: &adw::EntryRow) -> gtk::ToggleButton {
    let btn = gtk::ToggleButton::builder()
        .label(t("Yakala"))
        .tooltip_text(t("Tıkla, sonra tuşlara bas (Esc: vazgeç)"))
        .valign(gtk::Align::Center)
        .build();
    let toplevel = |b: &gtk::ToggleButton| b.native().and_then(|n| n.surface()).and_downcast::<gdk::Toplevel>();
    btn.connect_toggled(move |b| {
        b.set_label(if b.is_active() { t("Tuşlara bas…") } else { t("Yakala") });
        if let Some(tl) = toplevel(b) {
            if b.is_active() {
                tl.inhibit_system_shortcuts(None::<gdk::Event>);
            } else {
                tl.restore_system_shortcuts();
            }
        }
        if b.is_active() {
            b.grab_focus();
        }
    });
    btn.connect_unmap(|b| b.set_active(false)); // pencere kapanınca kısayollar geri gelsin

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (b, row) = (btn.clone(), row.downgrade());
    keys.connect_key_pressed(move |c, keyval, code, mods| {
        if !b.is_active() {
            return glib::Propagation::Proceed;
        }
        let ev = c.current_event().and_then(|e| e.downcast::<gdk::KeyEvent>().ok());
        if ev.as_ref().is_some_and(|e| e.is_modifier()) {
            return glib::Propagation::Stop;
        }
        let m = |x| mods.contains(x);
        use gdk::ModifierType as M;
        let (sup, shift, ctrl, alt) =
            (m(M::SUPER_MASK), m(M::SHIFT_MASK), m(M::CONTROL_MASK), m(M::ALT_MASK));
        if keyval == gdk::Key::Escape && !(sup || shift || ctrl || alt) {
            b.set_active(false);
            return glib::Propagation::Stop;
        }
        // Shift/AltGr'siz keysym: SUPER+SHIFT+1, "SUPER+SHIFT+exclam" olmasın
        let group = ev.map(|e| e.layout() as i32).unwrap_or(0);
        let base = b.display().translate_key(code, M::empty(), group).map(|r| r.0).unwrap_or(keyval);
        let name = keysym_name(base);
        if let Some(r) = row.upgrade() {
            r.set_text(&conf::combo(sup, shift, ctrl, alt, name.as_deref(), code));
        }
        b.set_active(false);
        glib::Propagation::Stop
    });
    btn.add_controller(keys);
    btn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysym_names() {
        for (k, want) in [
            (gdk::Key::q, "q"),
            (gdk::Key::idotless, "idotless"),
            (gdk::Key::Iabovedot, "Iabovedot"),
            (gdk::Key::Return, "Return"),
            (gdk::Key::AudioRaiseVolume, "XF86AudioRaiseVolume"),
        ] {
            assert_eq!(keysym_name(k).as_deref(), Some(want));
            assert!(known_keysym(want), "{want}");
        }
        assert!(known_keysym("Q") && known_keysym("XF86MonBrightnessUp") && !known_keysym("yoktus"));
    }

    const CONFIG: &str = r##"# üst yorum
[general]
bilinmeyen = [1, 2]   # tanınmayan
gaps_out = 1               # dış
layout = "scroll"             # yerleşim
workspace_then_window = true  # rakamlar

# şerit
[scroll]
column_width = 0.6667         # oran
widths = [0.5, 0.6667, 1.0]   # sırayla
yeni = "x"

[colors]
active_border = "#a7c080"

[input.touchpad]
scroll_factor = 1.0

[[bind]]
key = "SUPER+W"
action = "cyclewidth"
"##;

    /// Alanın şimdikinden farklı bir değeri
    fn other(kind: &Kind, cur: &Val) -> Val {
        match (kind, cur) {
            (Kind::Choice(_, o), Val::Str(c)) => Val::Str(o.iter().find(|o| o.0 != c).unwrap().0.into()),
            (Kind::Color(_), _) => Val::Str("#123456".into()),
            (_, Val::Bool(b)) => Val::Bool(!b),
            (_, Val::Int(i)) => Val::Int(i + 1),
            (_, Val::Num(n)) => Val::Num(if *n == 0.5 { 0.6 } else { 0.5 }),
            (_, Val::Nums(_)) => Val::Nums(vec![0.25, 0.75]),
            (_, Val::Str(s)) => Val::Str(format!("{s}x")),
        }
    }

    /// Dokunulmayan dosya aynı kalır; her alanı tek tek değiştirmek yalnızca o satırı değiştirir.
    fn check_every_field(src: &str, mut each: impl FnMut(&str, &str)) {
        assert_eq!(Session::open(src).unwrap().doc.to_string(), src);
        for g in GROUPS {
            for fld in g.fields {
                let def = fld.kind.default();
                let mut s = Session::open(src).unwrap();
                let tbl = conf::section(&s.doc, g.sec);
                let present = tbl.is_some_and(|t| t.contains_key(fld.key));
                let cur = conf::value(tbl, fld.key, &def);
                s.set(g.sec, fld.key, cur.clone(), &def).unwrap();
                assert!(!s.dirty(), "{}", fld.key);
                let new = other(&fld.kind, &cur);
                s.set(g.sec, fld.key, new.clone(), &def).unwrap();
                let out = s.doc.to_string();
                assert_eq!(conf::value(conf::section(&s.doc, g.sec), fld.key, &def), new);
                let (a, b): (Vec<&str>, Vec<&str>) = (src.lines().collect(), out.lines().collect());
                if present {
                    assert_eq!(a.len(), b.len());
                    let diff: Vec<_> = a.iter().zip(&b).filter(|(x, y)| x != y).collect();
                    assert_eq!(diff.len(), 1, "{diff:?}");
                    assert!(diff[0].1.starts_with(fld.key), "{diff:?}");
                    let comment = |l: &str| l.split_once(" #").map(|c| c.1.to_string());
                    if !matches!(fld.kind, Kind::Color(_)) {
                        assert_eq!(comment(diff[0].0), comment(diff[0].1));
                    }
                } else {
                    // Yalnızca ekleme: eski satırların hepsi aynı sırayla durur
                    let mut it = b.iter();
                    assert!(a.iter().all(|l| it.any(|x| x == l)), "{}\n{out}", fld.key);
                }
                each(&format!("{}.{}", g.sec.join("."), fld.key), &out);
                s.set(g.sec, fld.key, cur, &def).unwrap();
                assert_eq!(s.doc.to_string(), src);
            }
        }
    }

    #[test]
    fn one_field_changes_one_line() {
        check_every_field(CONFIG, |_, _| ());
    }

    /// Gerçek bir ayar dosyasının kopyasıyla aynı denetim; sonuçları TEMA_TEST_OUT dizinine yazar:
    /// `TEMA_TEST_CONFIG=kopya.toml TEMA_TEST_OUT=dizin cargo test real_config -- --ignored`
    #[test]
    #[ignore]
    fn real_config() {
        let src = std::fs::read_to_string(std::env::var("TEMA_TEST_CONFIG").unwrap()).unwrap();
        let out = std::path::PathBuf::from(std::env::var("TEMA_TEST_OUT").unwrap());
        check_every_field(&src, |name, text| std::fs::write(out.join(format!("{name}.toml")), text).unwrap());
    }

    /// Bu iki dosyadaki her arayüz metninin İngilizcesi tabloda olmalı
    #[test]
    fn all_strings_translated() {
        let re = regex::Regex::new(r#"\btf?\(\s*("(?:[^"\\]|\\.)*")"#).unwrap();
        let mut keys: Vec<String> = Vec::new();
        for src in [include_str!("jelwindo.rs"), include_str!("jelwindo_conf.rs")] {
            let code = src.split("#[cfg(test)]").next().unwrap();
            keys.extend(re.captures_iter(code).map(|c| c[1][1..c[1].len() - 1].replace("\\\"", "\"").replace("\\n", "\n")));
        }
        for g in GROUPS {
            keys.extend([g.title, g.sub].map(String::from));
            keys.extend(g.fields.iter().flat_map(|f| [f.title, f.sub]).map(String::from));
        }
        keys.extend(LAYOUTS.iter().map(|l| l.1.to_string()));
        keys.extend(ACTIONS.iter().flat_map(|a| [a.1, a.2]).map(String::from));
        keys.extend(["yüzen", "sabitlenmiş", "tam ekran"].map(String::from));
        let missing: Vec<&String> = keys.iter().filter(|k| !k.is_empty() && !crate::i18n::has(k)).collect();
        assert!(missing.is_empty(), "çevirisi yok: {missing:#?}");
    }
}
