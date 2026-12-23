//! Paleti her config dosyasına yazan hedefler.
//! Her dosya ilk değiştirilişinde `<dosya>.tema-bak` olarak yedeklenir.

use crate::i18n::{t, tf};
use crate::palette::{Palette, Rgb};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}
pub fn cfg(rel: &str) -> PathBuf {
    home().join(".config").join(rel)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Target {
    Ags,
    Hyprland,
    Jelwindo,
    Ghostty,
    Waybar,
    Fuzzel,
    Starship,
    Gtk,
    Sddm,
}

pub const ALL: [Target; 9] = [
    Target::Ags,
    Target::Hyprland,
    Target::Jelwindo,
    Target::Ghostty,
    Target::Waybar,
    Target::Fuzzel,
    Target::Starship,
    Target::Gtk,
    Target::Sddm,
];

impl Target {
    pub fn title(self) -> &'static str {
        match self {
            Target::Ags => t("AGS (bar, kontrol merkezi, Gemini)"),
            Target::Hyprland => t("Hyprland pencere kenarlıkları"),
            Target::Jelwindo => t("Jelwindo pencere kenarlıkları"),
            Target::Ghostty => "Ghostty terminal",
            Target::Waybar => "Waybar",
            Target::Fuzzel => t("Fuzzel başlatıcı"),
            Target::Starship => "Starship prompt",
            Target::Gtk => t("GTK teması"),
            Target::Sddm => t("SDDM giriş ekranı"),
        }
    }
    pub fn path(self) -> PathBuf {
        match self {
            Target::Ags => cfg("ags/colors.css"),
            Target::Hyprland => cfg("hypr/hyprland.lua"),
            Target::Jelwindo => crate::jelwindo_conf::path(),
            Target::Ghostty => cfg("ghostty/config.ghostty"),
            Target::Waybar => cfg("waybar/style.css"),
            Target::Fuzzel => cfg("fuzzel/fuzzel.ini"),
            Target::Starship => cfg("starship.toml"),
            Target::Gtk => PathBuf::from("/usr/share/themes"),
            Target::Sddm => PathBuf::from("/etc/systemd/system/sddm-ags-sync.path"),
        }
    }
    pub fn subtitle(self) -> String {
        match self {
            Target::Sddm => t("AGS colors.css değişince sddm-ags-sync otomatik günceller").into(),
            Target::Gtk => t("Seçilen GTK teması, yoksa palete en yakın kurulu tema (GTK3 + GTK4)").into(),
            t => t.path().display().to_string().replace(&home().display().to_string(), "~"),
        }
    }
    pub fn available(self) -> bool {
        self.path().exists()
    }
    /// SDDM AGS'ye bağlı, kendi başına yazılmaz
    pub fn passive(self) -> bool {
        self == Target::Sddm
    }

    pub fn apply(self, p: &Palette, source: &str, gtk_theme: Option<&str>) -> Result<String, String> {
        match self {
            Target::Ags => ags(p, source),
            Target::Hyprland => hyprland(p),
            Target::Jelwindo => jelwindo(p),
            Target::Ghostty => ghostty(p),
            Target::Waybar => waybar(p),
            Target::Fuzzel => fuzzel(p),
            Target::Starship => starship(p),
            Target::Gtk => gtk(p, gtk_theme),
            Target::Sddm => Ok(t("AGS üzerinden senkronlanıyor").into()),
        }
    }
}

// ---------------------------------------------------------------- yardımcılar

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// İlk yazışta yedek alır, sonra atomik olarak (tmp + rename) yazar.
pub fn write(path: &Path, content: &str) -> Result<(), String> {
    if path.exists() {
        let bak = PathBuf::from(format!("{}.tema-bak", path.display()));
        if !bak.exists() {
            fs::copy(path, &bak).map_err(|e| tf("yedek alınamadı: {}", &[&e]))?;
        }
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = PathBuf::from(format!("{}.tema-tmp", path.display()));
    fs::write(&tmp, content).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Komutu arka planda, çıktısız çalıştırır (hata önemsiz).
fn run_quiet(cmd: &str, args: &[&str]) -> bool {
    if std::env::var_os("TEMA_NO_EXEC").is_some() {
        return true;
    }
    Command::new(cmd)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn rgba(c: Rgb, a: &str) -> String {
    format!("rgba({}{a})", c.bare())
}

// ---------------------------------------------------------------- hedefler

fn ags(p: &Palette, source: &str) -> Result<String, String> {
    let colors = p.to_colors_css(source);
    write(&cfg("ags/colors.css"), &colors)?;
    let tpl = cfg("ags/style.template.css");
    if tpl.exists() {
        let style = format!("{colors}\n{}", read(&tpl)?);
        write(&cfg("ags/style.css"), &style)?;
    }
    let a = run_quiet("ags", &["request", "reload-css"]);
    run_quiet("ags", &["request", "-i", "gemini", "reload-css"]);
    Ok(if a { t("yazıldı, CSS canlı yenilendi").into() } else { t("yazıldı (AGS çalışmıyor)").into() })
}

fn hyprland(p: &Palette) -> Result<String, String> {
    let path = cfg("hypr/hyprland.lua");
    let src = read(&path)?;
    let act = Regex::new(r"(?m)^(\s*)active_border\s*=.*$").unwrap();
    let ina = Regex::new(r"(?m)^(\s*)inactive_border\s*=.*$").unwrap();
    if !act.is_match(&src) {
        return Err(t("hyprland.lua içinde active_border satırı bulunamadı").into());
    }
    let a_line = format!(
        "${{1}}active_border   = {{ colors = {{\"{}\", \"{}\"}}, angle = 45 }},",
        rgba(p.accent(), "ee"),
        rgba(p.alt(), "ee")
    );
    let i_line = format!("${{1}}inactive_border = \"{}\",", rgba(p.hover(), "aa"));
    let out = act.replacen(&src, 1, a_line.as_str()).to_string();
    let out = ina.replacen(&out, 1, i_line.as_str()).to_string();
    write(&path, &out)?;
    let ok = run_quiet("hyprctl", &["reload"]);
    Ok(if ok { t("kenarlıklar güncellendi, hyprctl reload") } else { t("yazıldı (Hyprland çalışmıyor)") }.into())
}

/// jelwindo dosyayı izler; yeniden yükleme komutu gerekmez. Tek renk alır, gradyan yok.
fn jelwindo(p: &Palette) -> Result<String, String> {
    let path = crate::jelwindo_conf::path();
    let out = crate::jelwindo_conf::set_colors(&read(&path)?, &p.accent().hex(), &p.hover().hex())?;
    write(&path, &out)?;
    Ok(t("kenarlık renkleri yazıldı, jelwindo kendisi uygular").into())
}

fn ghostty(p: &Palette) -> Result<String, String> {
    let dir = cfg("ghostty");
    let mut s = String::from(t("# tema uygulaması tarafından üretildi — elle düzenleme, üzerine yazılır\n"));
    s += &format!("background = {}\n", p.bg().hex());
    s += &format!("foreground = {}\n", p.text().hex());
    s += &format!("cursor-color = {}\n", p.accent().hex());
    s += &format!("cursor-text = {}\n", p.on_accent().hex());
    s += &format!("selection-background = {}\n", p.hover().hex());
    s += &format!("selection-foreground = {}\n", p.text().hex());
    for (i, c) in p.ansi().iter().enumerate() {
        s += &format!("palette = {i}={}\n", c.hex());
    }
    write(&dir.join("tema-colors.ghostty"), &s)?;

    // Ana config'e bir kez include satırı ekle (en sonda olmalı ki üstüne yazsın)
    let main = dir.join("config.ghostty");
    let src = read(&main)?;
    if !src.contains("tema-colors.ghostty") {
        let mut out = src.clone();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out += t("\n# tema uygulaması renkleri\nconfig-file = ?tema-colors.ghostty\n");
        write(&main, &out)?;
    }
    run_quiet("pkill", &["-USR2", "-x", "ghostty"]);
    Ok(t("renkler yazıldı, açık terminaller yenilendi").into())
}

fn waybar(p: &Palette) -> Result<String, String> {
    let path = cfg("waybar/style.css");
    let mut src = read(&path)?;
    let mut n = 0;
    for (name, c) in p.extended() {
        let re = Regex::new(&format!(r"(?m)^(@define-color\s+{name}\s+)[^;]+;")).unwrap();
        if re.is_match(&src) {
            src = re.replace_all(&src, format!("${{1}}{};", c.hex()).as_str()).to_string();
            n += 1;
        }
    }
    write(&path, &src)?;
    run_quiet("pkill", &["-USR2", "-x", "waybar"]);
    Ok(tf("{} renk değişkeni güncellendi", &[&n]))
}

fn fuzzel(p: &Palette) -> Result<String, String> {
    let path = cfg("fuzzel/fuzzel.ini");
    let mut src = read(&path)?;
    let vals = [
        ("background", format!("{}e0", p.bg().bare())),
        ("text", format!("{}ff", p.text().bare())),
        ("input", format!("{}ff", p.sub().bare())),
        ("match", format!("{}ff", p.accent().bare())),
        ("selection", format!("{}ff", p.hover().bare())),
        ("selection-text", format!("{}ff", p.text().bare())),
        ("selection-match", format!("{}ff", p.accent().bare())),
        ("border", format!("{}ff", p.accent().bare())),
    ];
    for (k, v) in vals {
        let re = Regex::new(&format!(r"(?m)^{}=.*$", regex::escape(k))).unwrap();
        src = re.replace_all(&src, format!("{k}={v}").as_str()).to_string();
    }
    write(&path, &src)?;
    Ok(t("bir sonraki açılışta geçerli").into())
}

fn starship(p: &Palette) -> Result<String, String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let path = cfg("starship.toml");
    let mut doc: DocumentMut = read(&path)?.parse().map_err(|e| format!("starship.toml: {e}"))?;

    // Mevcut paleti temel al (amber gibi özel renkler korunur)
    let current = doc.get("palette").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut table = Table::new();
    if current != "tema" {
        if let Some(t) = doc.get("palettes").and_then(|p| p.get(&current)).and_then(|t| t.as_table()) {
            for (k, v) in t.iter() {
                table.insert(k, v.clone());
            }
        }
    } else if let Some(t) = doc.get("palettes").and_then(|p| p.get("tema")).and_then(|t| t.as_table()) {
        table = t.clone();
    }
    for (name, c) in p.extended() {
        table.insert(name, value(c.hex()));
    }
    // prompt'taki Arch segmenti "amber" kullanıyor → uyarı rengine bağla
    table.insert("amber", value(p.warning().hex()));

    doc["palette"] = value("tema");
    if doc.get("palettes").is_none() {
        let mut pt = Table::new();
        pt.set_implicit(true);
        doc["palettes"] = Item::Table(pt);
    }
    doc["palettes"]["tema"] = Item::Table(table);
    write(&path, &doc.to_string())?;
    Ok("palette = \"tema\"".into())
}

fn gtk(p: &Palette, chosen: Option<&str>) -> Result<String, String> {
    let themes = crate::gtk_themes::scan();
    let theme = match chosen {
        Some(id) => themes.iter().find(|t| t.id == id).ok_or(tf("{} bulunamadı", &[&id]))?,
        // Vurgu rengi ağırlıklı, arka plan da hesaba katılarak en yakın tema
        None => themes
            .iter()
            .min_by_key(|t| t.palette.accent().dist(p.accent()) * 2 + t.palette.bg().dist(p.bg()))
            .ok_or(t("kurulu GTK teması bulunamadı"))?,
    };
    let ok = run_quiet("gsettings", &["set", "org.gnome.desktop.interface", "gtk-theme", &theme.id])
        && run_quiet("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", "prefer-dark"]);
    if !ok {
        return Err(t("gsettings başarısız").into());
    }
    let gtk4 = link_gtk4(&theme.dir);
    Ok(format!("{}{gtk4}", theme.id))
}

/// GTK4/libadwaita uygulamaları gtk-theme ayarını okumaz; temanın gtk-4.0 dosyalarını
/// ~/.config/gtk-4.0'a sembolik bağla. Kullanıcının kendi (gerçek) dosyalarına dokunmaz.
fn link_gtk4(theme_dir: &Path) -> String {
    let src = theme_dir.join("gtk-4.0");
    if !src.is_dir() || std::env::var_os("TEMA_NO_EXEC").is_some() {
        return String::new();
    }
    let dst = cfg("gtk-4.0");
    let _ = fs::create_dir_all(&dst);
    let mut linked = 0;
    for name in ["gtk.css", "gtk-dark.css", "assets"] {
        let from = src.join(name);
        let to = dst.join(name);
        if !from.exists() {
            continue;
        }
        let is_link = fs::symlink_metadata(&to).map(|m| m.file_type().is_symlink()).unwrap_or(false);
        if to.exists() && !is_link {
            return t(" (gtk-4.0'da kendi dosyan var, GTK4'e dokunulmadı)").into();
        }
        let _ = fs::remove_file(&to);
        if std::os::unix::fs::symlink(&from, &to).is_ok() {
            linked += 1;
        }
    }
    if linked > 0 { " + GTK4".into() } else { String::new() }
}

// ---------------------------------------------------------------- duvar kağıdı

const VIDEO_EXT: [&str; 6] = ["mp4", "webm", "mkv", "mov", "m4v", "gif"];

fn has_ext(p: &Path, list: &[&str]) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| list.contains(&e.to_lowercase().as_str()))
}
/// jelpaper'ın oynattığı, resim kitaplıklarının açamadığı dosyalar
pub fn is_video(p: &Path) -> bool {
    has_ext(p, &VIDEO_EXT)
}

/// jelpaper komutunun çıktısı; kurulu ya da çalışır değilse hata
fn jelpaper(args: &[&std::ffi::OsStr]) -> Result<String, String> {
    let o = Command::new("jelpaper").args(args).output().map_err(|e| format!("jelpaper: {e}"))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string());
    }
    Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
}
fn jelpaper_installed() -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("jelpaper").is_file()))
}
fn jelpaper_running() -> bool {
    std::env::var_os("TEMA_NO_EXEC").is_none() && jelpaper(&["status".as_ref()]).is_ok()
}

/// Önizleme ve palet için resim: videoda önbelleğe çıkarılmış bir kare, resimde dosyanın kendisi
pub fn still(p: &Path) -> Result<PathBuf, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    if !is_video(p) {
        return Ok(p.to_path_buf());
    }
    let m = fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = DefaultHasher::new();
    (p, m.len(), m.modified().ok()).hash(&mut h);
    let dir = home().join(".cache/tema/kare");
    let out = dir.join(format!("{:016x}.png", h.finish()));
    if !out.exists() {
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        // Aynı kareyi iki iş parçacığı birden isteyebilir; yarım dosya görünmesin
        static NO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = dir.join(format!("{}-{n}.tmp", std::process::id()));
        let r = jelpaper(&["frame".as_ref(), tmp.as_ref(), "--file".as_ref(), p.as_ref(), "--width".as_ref(), "1920".as_ref()]);
        if let Err(e) = r.and_then(|_| fs::rename(&tmp, &out).map_err(|e| e.to_string())) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    Ok(out)
}

pub fn current_wallpaper() -> Option<PathBuf> {
    if std::env::var_os("TEMA_NO_EXEC").is_none()
        && let Ok(p) = jelpaper(&["current".as_ref()])
    {
        return Some(PathBuf::from(p)).filter(|p| p.exists());
    }
    let conf = fs::read_to_string(cfg("hypr/hyprpaper.conf")).ok()?;
    let re = Regex::new(r"(?m)^\s*path\s*=\s*(\S+)").unwrap();
    re.captures(&conf).map(|c| PathBuf::from(&c[1])).filter(|p| p.exists())
}

pub fn set_wallpaper(img: &Path) -> Result<String, String> {
    let path = cfg("hypr/hyprpaper.conf");
    let video = is_video(img);
    let jel = jelpaper_running();
    // hyprpaper.conf'a videonun karesi yazılır: onu okuyan AGS ve hyprpaper video açamaz
    let shown = still(img)?;
    let src = match read(&path) {
        Err(_) if jel || video => String::new(),
        r => r?,
    };
    let re = Regex::new(r"(?m)^(\s*path\s*=\s*)\S+").unwrap();
    let out = re.replace_all(&src, format!("${{1}}{}", shown.display()).as_str()).to_string();
    if !out.is_empty() {
        write(&path, &out)?;
    }
    let _ = fs::write(home().join(".cache/wallpapers/last"), img.display().to_string());
    if std::env::var_os("TEMA_NO_EXEC").is_some() {
        return Ok(t("(test) hyprpaper yeniden başlatılmadı").into());
    }
    let fit = Regex::new(r"(?m)^\s*fit_mode\s*=\s*(\S+)")
        .unwrap()
        .captures(&out)
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "cover".into());
    let name = img.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    if jel || video {
        if !jel {
            start_jelpaper()?;
        }
        return jelpaper(&["set".as_ref(), img.as_ref(), "--fit".as_ref(), fit.as_ref()]).map(|_| name);
    }
    // Çalışan hyprpaper'a IPC ile söyle: yeniden başlatma yok, siyah boşluk yok
    if hyprpaper_set(img, &fit) {
        return Ok(name);
    }
    // IPC yoksa (kapalı ya da soketi bozuk) yeniden başlat. Eski örnek ölmeden yenisi
    // başlarsa ikisi aynı soketi paylaşır ve biri çıkınca IPC bozulur; önce ölmesini bekle.
    run_quiet("pkill", &["-x", "hyprpaper"]);
    if !wait_until(20, || !run_quiet("pgrep", &["-x", "hyprpaper"])) {
        run_quiet("pkill", &["-9", "-x", "hyprpaper"]);
        wait_until(10, || !run_quiet("pgrep", &["-x", "hyprpaper"]));
    }
    // uwsm varsa kendi systemd birimine koy: tema'yı açan terminal kapanınca hyprpaper ölmesin
    let mut cmd = Command::new("setsid");
    let uwsm = run_quiet("sh", &["-c", "command -v uwsm"]);
    if uwsm {
        cmd.args(["-f", "uwsm", "app", "--", "hyprpaper"]);
    } else {
        cmd.args(["-f", "hyprpaper"]);
    }
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| tf("hyprpaper başlatılamadı: {}", &[&e]))?;
    let alive = || run_quiet("pgrep", &["-x", "hyprpaper"]);
    // uwsm ile başlatılmamış oturumda (ör. jelwindo) uwsm app başarısız olabilir: doğrudan başlat
    if uwsm && !wait_until(20, alive) {
        let _ = Command::new("setsid").args(["-f", "hyprpaper"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    // hyprctl hiç yanıt vermiyorsa IPC ile doğrulanamaz; hyprpaper ayaktaysa resmi conf'tan okumuştur
    if !run_quiet("hyprctl", &["monitors"]) {
        return if wait_until(20, alive) { Ok(name) } else { Err(t("hyprpaper başlatılamadı").into()) };
    }
    // Ayağa kalktığını doğrula; kalkmadıysa sessizce siyah ekran bırakma, hata ver
    if wait_until(40, || run_quiet("hyprctl", &["hyprpaper", "listactive"])) {
        Ok(name)
    } else {
        Err(t("hyprpaper başlatıldı ama yanıt vermiyor (ekran siyah kalmış olabilir)").into())
    }
}

/// Video seçildi ama jelpaper çalışmıyor: hyprpaper'ın yerine onu başlat
fn start_jelpaper() -> Result<(), String> {
    if !jelpaper_installed() {
        return Err(t("video duvar kağıdı için jelpaper gerekir").into());
    }
    run_quiet("pkill", &["-x", "hyprpaper"]);
    wait_until(20, || !run_quiet("pgrep", &["-x", "hyprpaper"]));
    Command::new("setsid")
        .args(["-f", "jelpaper"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("jelpaper: {e}"))?;
    if wait_until(40, jelpaper_running) { Ok(()) } else { Err(t("jelpaper başlatılamadı").into()) }
}

/// hyprctl hyprpaper ile her monitörde duvar kağıdını değiştirir. hyprctl hata durumunda da
/// 0 döndüğünden (ör. boş monitör adını sessizce yok sayar) sonuç `listactive` ile doğrulanır.
fn hyprpaper_set(img: &Path, fit: &str) -> bool {
    let out = |args: &[&str]| -> String {
        Command::new("hyprctl")
            .args(args)
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let mons: Vec<String> = Regex::new(r"(?m)^Monitor (\S+) \(ID")
        .unwrap()
        .captures_iter(&out(&["monitors"]))
        .map(|c| c[1].to_string())
        .collect();
    if mons.is_empty() || !run_quiet("pgrep", &["-x", "hyprpaper"]) {
        return false;
    }
    for m in &mons {
        out(&["hyprpaper", "wallpaper", &format!("{m},{},{fit}", img.display())]);
    }
    let want = img.display().to_string();
    wait_until(20, || {
        let active = out(&["hyprpaper", "listactive"]);
        mons.iter().all(|m| active.lines().any(|l| l.trim() == format!("{m}: {want}")))
    })
}

/// `cond` doğru olana kadar 100 ms aralıklarla en fazla `tries` kez dener
fn wait_until(tries: u32, mut cond: impl FnMut() -> bool) -> bool {
    for _ in 0..tries {
        if cond() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

pub fn list_wallpapers() -> Vec<PathBuf> {
    let videos = jelpaper_installed();
    let mut v: Vec<PathBuf> = fs::read_dir(home().join("wallpapers"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            has_ext(p, &["jpg", "jpeg", "png", "webp"]) || (videos && is_video(p))
        })
        .collect();
    v.sort();
    if let Some(cur) = current_wallpaper() {
        if !v.contains(&cur) {
            v.insert(0, cur);
        }
    }
    v
}

// ---------------------------------------------------------------- mod (AGS'nin otomatik üretimini kilitleme)

pub fn mode_file() -> PathBuf {
    cfg("tema/mode")
}
/// "wallpaper" => AGS duvar kağıdı değişince renk üretir; "manual" => palet kilitli
pub fn set_mode(manual: bool) {
    let _ = fs::create_dir_all(cfg("tema"));
    let _ = fs::write(mode_file(), if manual { "manual\n" } else { "wallpaper\n" });
}
pub fn is_manual() -> bool {
    fs::read_to_string(mode_file()).map(|s| s.trim() == "manual").unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_extensions() {
        assert!(is_video(Path::new("/a/b.MP4")) && is_video(Path::new("x.gif")));
        assert!(!is_video(Path::new("/a/mp4")) && !is_video(Path::new("a.png")));
        assert_eq!(still(Path::new("/yok/a.png")).unwrap(), Path::new("/yok/a.png"));
        assert!(still(Path::new("/yok/a.mp4")).is_err());
    }
}
