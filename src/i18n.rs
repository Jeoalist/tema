//! Basit iki dilli (Türkçe / English) çeviri.
//! Kaynak metinler Türkçe yazılır; İngilizce seçiliyse `t()` tablodan karşılığını döner.
//!
//! Dil önceliği: TEMA_LANG ortam değişkeni → ~/.config/tema/lang (Ayarlar'dan seçilir) → İngilizce (varsayılan).

use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pref {
    En,
    Tr,
}

impl Pref {
    /// Ayarlar'daki sıra
    pub const ALL: [Pref; 2] = [Pref::En, Pref::Tr];
    pub fn code(self) -> &'static str {
        match self {
            Pref::En => "en",
            Pref::Tr => "tr",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Pref::En => "English",
            Pref::Tr => "Türkçe",
        }
    }
    fn from_code(s: &str) -> Option<Pref> {
        match s.trim().to_lowercase() {
            s if s.starts_with("tr") => Some(Pref::Tr),
            s if s.starts_with("en") => Some(Pref::En),
            _ => None,
        }
    }
}

fn pref_file() -> std::path::PathBuf {
    crate::targets::cfg("tema/lang")
}

/// Kaydedilmiş tercih (yoksa İngilizce)
pub fn saved_pref() -> Pref {
    std::fs::read_to_string(pref_file()).ok().and_then(|s| Pref::from_code(&s)).unwrap_or(Pref::En)
}

pub fn save_pref(p: Pref) {
    let _ = std::fs::create_dir_all(crate::targets::cfg("tema"));
    let _ = std::fs::write(pref_file(), format!("{}\n", p.code()));
}

/// Dili tercihe göre ayarlar (TEMA_LANG her şeyi ezer)
pub fn apply_pref(p: Pref) {
    let p = std::env::var("TEMA_LANG").ok().and_then(|v| Pref::from_code(&v)).unwrap_or(p);
    EN.store(p == Pref::En, Ordering::Relaxed);
}

pub fn init() {
    apply_pref(saved_pref());
}

pub fn is_en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Türkçe metni seçili dile çevirir
pub fn t(tr: &'static str) -> &'static str {
    if !is_en() {
        return tr;
    }
    TABLE.iter().find(|(k, _)| *k == tr).map(|(_, v)| *v).unwrap_or(tr)
}

/// Metnin İngilizcesi tabloda var mı
#[cfg(test)]
pub fn has(tr: &str) -> bool {
    TABLE.iter().any(|(k, _)| *k == tr)
}

/// `{}` yer tutucularını sırayla doldurur
pub fn tf(tr: &'static str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = t(tr);
    for a in args {
        match rest.find("{}") {
            Some(i) => {
                out += &rest[..i];
                out += &a.to_string();
                rest = &rest[i + 2..];
            }
            None => break,
        }
    }
    out + rest
}

const TABLE: &[(&str, &str)] = &[
    // --- sekmeler / başlık
    ("Duvar Kağıdı", "Wallpaper"),
    ("Hazır Temalar", "Themes"),
    ("Renkler", "Colors"),
    ("Hedefler", "Targets"),
    ("Uygula", "Apply"),
    // --- önizleme
    ("kullanıcı", "user"),
    ("Kontrol Merkezi", "Control Center"),
    ("Şifre", "Password"),
    ("Giriş", "Log in"),
    ("~/Projeler", "~/Projects"),
    ("kilitli (duvar kağıdı değişse de palet sabit)", "locked (palette stays when the wallpaper changes)"),
    ("otomatik (duvar kağıdından)", "automatic (from wallpaper)"),
    ("  ·  yeni duvar kağıdı bekliyor", "  ·  new wallpaper pending"),
    ("\n<b>GTK:</b> palete en yakın kurulu tema", "\n<b>GTK:</b> closest installed theme to the palette"),
    ("<b>Kaynak:</b> {}\n<b>Mod:</b> {}{}{}", "<b>Source:</b> {}\n<b>Mode:</b> {}{}{}"),
    ("mevcut colors.css", "current colors.css"),
    // --- duvar kağıdı sayfası
    ("Paleti duvar kağıdından üret", "Generate palette from wallpaper"),
    ("AGS'nin theme-generator.py algoritmasıyla", "Using AGS's theme-generator.py algorithm"),
    ("Palet duvar kağıdından üretildi — Uygula'ya bas", "Palette generated from wallpaper — press Apply"),
    ("Palet üretilemedi: {}", "Couldn't generate palette: {}"),
    ("Palet üretilemedi", "Couldn't generate palette"),
    ("Duvar kağıdı bulunamadı", "No wallpaper found"),
    // --- hazır temalar sayfası
    ("Otomatik", "Automatic"),
    ("Otomatik · {}", "Automatic · {}"),
    ("Otomatik mod — Uygula'ya bas", "Automatic mode — press Apply"),
    ("Otomatik (duvar kağıdından)", "Automatic (from wallpaper)"),
    (
        "Renkler duvar kağıdından üretilir; AGS duvar kağıdı her değiştiğinde kendini günceller.",
        "Colors are generated from the wallpaper; AGS updates itself whenever the wallpaper changes.",
    ),
    ("Hazır paletler", "Preset palettes"),
    ("Paleti kilitler; duvar kağıdı değişse de renkler sabit kalır.", "Locks the palette; colors stay even if the wallpaper changes."),
    ("Kurulu GTK temaları", "Installed GTK themes"),
    (
        "/usr/share/themes, ~/.themes ve ~/.local/share/themes izleniyor — yeni kurulan tema burada kendiliğinden belirir. Seçince palet temadan alınır ve o GTK teması uygulanır.",
        "/usr/share/themes, ~/.themes and ~/.local/share/themes are watched — newly installed themes show up here automatically. Picking one takes its palette and applies that GTK theme.",
    ),
    ("{} tema bulundu", "{} themes found"),
    ("● aktif · {}", "● active · {}"),
    ("{} seçildi — Uygula'ya bas", "{} selected — press Apply"),
    ("GTK temaları yeniden tarandı", "GTK themes rescanned"),
    // --- renkler sayfası
    ("Palet", "Palette"),
    (
        "Bir rengi değiştirmek paleti kilitler: AGS artık duvar kağıdından renk üretmez.",
        "Changing a color locks the palette: AGS stops generating colors from the wallpaper.",
    ),
    ("elle düzenlendi", "edited manually"),
    ("Araçlar", "Tools"),
    ("Mevcut colors.css'i yeniden yükle", "Reload current colors.css"),
    ("colors.css yüklendi", "colors.css loaded"),
    ("Kilidi aç: duvar kağıdından otomatik renk", "Unlock: automatic colors from wallpaper"),
    ("Uygula'ya basınca otomatik moda geçer", "Switches to automatic mode when you press Apply"),
    ("Arka plan", "Background"),
    ("Kart", "Card"),
    ("Kart (üzerine gelince)", "Card (hover)"),
    ("Vurgu", "Accent"),
    ("İkincil vurgu", "Secondary accent"),
    ("Yazı", "Text"),
    ("Alt yazı", "Subtext"),
    ("Soluk yazı", "Muted text"),
    ("Vurgu üstündeki yazı", "Text on accent"),
    ("Başarı", "Success"),
    ("Uyarı", "Warning"),
    ("Tehlike", "Danger"),
    // --- hedefler sayfası
    ("Uygulanacak yerler", "Apply to"),
    ("Her dosya ilk değişiklikte &lt;dosya&gt;.tema-bak olarak yedeklenir.", "Every file is backed up as &lt;file&gt;.tema-bak on its first change."),
    ("bulunamadı: {}", "not found: {}"),
    ("Yedekler", "Backups"),
    ("Tüm yedekleri geri yükle (.tema-bak)", "Restore all backups (.tema-bak)"),
    ("{} dosya yedekten geri yüklendi", "{} files restored from backup"),
    // --- ayarlar sayfası
    ("Ayarlar", "Settings"),
    ("Dil", "Language"),
    ("Arayüz dili", "Interface language"),
    ("Değiştirince pencere seçilen dille yeniden açılır.", "The window reopens in the chosen language."),
    ("Hakkında", "About"),
    ("Sürüm", "Version"),
    ("Lisans", "License"),
    ("Kaynak kodu", "Source code"),
    ("Tüm masaüstü config'lerini tek paletten yönetir.", "Theme your whole desktop from a single palette."),
    // --- uygula
    ("Duvar kağıdı", "Wallpaper"),
    ("Tema uygulandı ({} hedef)", "Theme applied ({} targets)"),
    ("Bazı hedefler uygulanamadı", "Some targets failed"),
    ("Tamam", "OK"),
    // --- CLI
    (
        "tema                  arayüzü açar\ntema --list           hazır temaları listeler\ntema --apply <tema>   hazır temayı arayüzsüz uygular (palet kilitlenir)\ntema --page <wall|presets|colors|targets|boot|panel|jelwindo|settings>  arayüzü o sayfada açar\ntema --apply auto     mevcut duvar kağıdından üretip uygular (otomatik mod)\ntema --apply gtk:<id>   kurulu GTK temasını ve paletini uygular\ntema --install        ~/.local/bin + uygulama menüsüne (fuzzel vb.) kurar\ntema --uninstall      menü kaydını, ikonu ve ~/.local/bin/tema dosyasını kaldırır\n\nDil: TEMA_LANG=tr|en",
        "tema                  open the UI\ntema --list           list presets and installed GTK themes\ntema --apply <theme>  apply a preset headless (locks the palette)\ntema --page <wall|presets|colors|targets|boot|panel|jelwindo|settings>  open the UI on a page\ntema --apply auto     generate from current wallpaper and apply (automatic mode)\ntema --apply gtk:<id>   apply an installed GTK theme and its palette\ntema --install        install to ~/.local/bin and the app menu (fuzzel, …)\ntema --uninstall      remove the menu entry, icon and ~/.local/bin/tema\n\nLanguage: TEMA_LANG=tr|en",
    ),
    ("Tema artık uygulama menüsünde (fuzzel, rofi, wofi…).", "Tema is now in your app menu (fuzzel, rofi, wofi…)."),
    ("kaldırılacak bir şey bulunamadı", "nothing to remove"),
    ("çalışan binary'nin yolu bulunamadı", "couldn't find the running binary's path"),
    ("menü kaydı → {}", "menu entry → {}"),
    ("ikon → {}", "icon → {}"),
    ("not: ~/.local/bin PATH'te değil; terminalden `tema` yazmak için PATH'e ekle (menü yine de çalışır)", "note: ~/.local/bin is not in PATH; add it to run `tema` from a terminal (the menu works anyway)"),
    ("silindi: {}", "removed: {}"),
    ("kullanım: tema --apply <tema adı | auto | gtk:<id>>", "usage: tema --apply <theme name | auto | gtk:<id>>"),
    ("duvar kağıdı bulunamadı", "no wallpaper found"),
    ("GTK teması bulunamadı: {} (tema --list)", "GTK theme not found: {} (tema --list)"),
    ("bilinmeyen tema: {} (tema --list)", "unknown theme: {} (tema --list)"),
    // --- hedefler (targets.rs)
    ("video duvar kağıdı için jelpaper gerekir", "video wallpapers need jelpaper"),
    ("jelpaper başlatılamadı", "couldn't start jelpaper"),
    ("AGS (bar, kontrol merkezi, Gemini)", "AGS (bar, control center, Gemini)"),
    ("Hyprland pencere kenarlıkları", "Hyprland window borders"),
    ("Fuzzel başlatıcı", "Fuzzel launcher"),
    ("GTK teması", "GTK theme"),
    ("SDDM giriş ekranı", "SDDM login screen"),
    ("AGS colors.css değişince sddm-ags-sync otomatik günceller", "sddm-ags-sync updates it automatically when AGS colors.css changes"),
    (
        "Seçilen GTK teması, yoksa palete en yakın kurulu tema (GTK3 + GTK4)",
        "The chosen GTK theme, otherwise the closest installed theme (GTK3 + GTK4)",
    ),
    ("AGS üzerinden senkronlanıyor", "synced via AGS"),
    ("yedek alınamadı: {}", "backup failed: {}"),
    ("yazıldı, CSS canlı yenilendi", "written, CSS reloaded live"),
    ("yazıldı (AGS çalışmıyor)", "written (AGS not running)"),
    ("hyprland.lua içinde active_border satırı bulunamadı", "no active_border line found in hyprland.lua"),
    ("kenarlıklar güncellendi, hyprctl reload", "borders updated, hyprctl reload"),
    ("# tema uygulaması tarafından üretildi — elle düzenleme, üzerine yazılır\n", "# generated by tema — do not edit, it gets overwritten\n"),
    ("\n# tema uygulaması renkleri\nconfig-file = ?tema-colors.ghostty\n", "\n# tema colors\nconfig-file = ?tema-colors.ghostty\n"),
    ("renkler yazıldı, açık terminaller yenilendi", "colors written, open terminals reloaded"),
    ("{} renk değişkeni güncellendi", "{} color variables updated"),
    ("bir sonraki açılışta geçerli", "takes effect on next launch"),
    ("{} bulunamadı", "{} not found"),
    ("kurulu GTK teması bulunamadı", "no installed GTK theme found"),
    ("gsettings başarısız", "gsettings failed"),
    (" (gtk-4.0'da kendi dosyan var, GTK4'e dokunulmadı)", " (you have your own files in gtk-4.0, GTK4 left untouched)"),
    ("(test) hyprpaper yeniden başlatılmadı", "(test) hyprpaper not restarted"),
    ("hyprpaper başlatılamadı: {}", "couldn't start hyprpaper: {}"),
    ("hyprpaper başlatıldı ama yanıt vermiyor (ekran siyah kalmış olabilir)", "hyprpaper started but isn't responding (the screen may be black)"),
    ("python3 çalıştırılamadı: {}", "couldn't run python3: {}"),
    // --- açılış
    ("Açılış", "Boot"),
    ("systemd-boot bulunamadı ({}). Şimdilik yalnızca systemd-boot + UKI destekleniyor.", "systemd-boot not found ({}). Only systemd-boot + UKI is supported for now."),
    ("Açılış resmi", "Boot splash"),
    ("Önyükleyiciden sonra, sistem yüklenirken ekranda görünen resim. Kaydedince UKI yeniden oluşturulur.", "The image shown after the boot menu while the system loads. Saving rebuilds the UKI."),
    ("Arch logosu", "Arch logo"),
    ("Seçili duvar kağıdı", "Selected wallpaper"),
    ("Başka bir resim…", "Another image…"),
    ("Resim yok", "No image"),
    ("Resim", "Image"),
    ("şu an resim yok", "no image right now"),
    ("Açılış resmi seç", "Choose boot splash"),
    ("Resimler", "Images"),
    ("Önyükleme menüsü", "Boot menu"),
    ("Bekleme süresi (saniye)", "Timeout (seconds)"),
    ("0: menü gizli; açılışta Boşluk'a basılı tutunca görünür", "0: menu hidden; hold Space while booting to show it"),
    ("İlk giriş (sistem varsayılanı)", "First entry (system default)"),
    ("Son seçilen", "Last selected"),
    ("Varsayılan giriş", "Default entry"),
    ("Firmware'e bırak", "Leave to firmware"),
    ("En yüksek çözünürlük", "Highest resolution"),
    ("Menü ekran modu", "Menu console mode"),
    ("Yönetici şifresi sorulur. Değiştirilen dosyalar ilk seferde .tema-bak olarak yedeklenir.", "Asks for the administrator password. Changed files are backed up as .tema-bak the first time."),
    ("Açılış ayarlarını kaydet", "Save boot settings"),
    ("Kaydediliyor… (UKI yeniden oluşturuluyor)", "Saving… (rebuilding UKI)"),
    ("Kaydediliyor…", "Saving…"),
    ("beklenmeyen hata", "unexpected error"),
    ("Kaydedildi: {}", "Saved: {}"),
    ("Açılış ayarları kaydedilemedi", "Couldn't save boot settings"),
    ("menü ayarları", "menu settings"),
    ("açılış resmi (UKI yeniden oluşturuldu)", "boot splash (UKI rebuilt)"),
    ("değişiklik yok", "nothing changed"),
    ("resim BMP'ye çevrilemedi: {}", "couldn't convert image to BMP: {}"),
    ("UKI üreten mkinitcpio preset'i bulunamadı (/etc/mkinitcpio.d)", "no mkinitcpio preset that builds a UKI was found (/etc/mkinitcpio.d)"),
    ("pkexec çalıştırılamadı: {}", "couldn't run pkexec: {}"),
    ("Yetki verilmedi (şifre penceresi kapatıldı ya da şifre yanlış).", "Not authorized (the password dialog was closed or the password was wrong)."),
    ("Şifre soracak polkit ajanı bulunamadı.", "No polkit agent found to ask for the password."),
    ("Komut hata verdi.", "The command failed."),
    // --- panel (ags-rs)
    ("Panel", "Panel"),
    ("Panel (ags-rs)", "Panel (ags-rs)"),
    ("Kaydedince panel kendini yeniden yükler.", "The panel reloads itself when saved."),
    ("Bar davranışı", "Bar behavior"),
    ("Üst barın gizlenip açılması", "How the top bar hides and shows"),
    ("Otomatik gizle", "Auto-hide"),
    ("Kapalıysa bar hep görünür, pencereler altından başlar", "When off the bar stays visible and windows start below it"),
    ("Algılama şeridi (px)", "Hot zone (px)"),
    ("Gizliyken fareyi algılayan üst şeridin yüksekliği", "Height of the top strip that detects the pointer while hidden"),
    ("Açılma süresi (ms)", "Show duration (ms)"),
    ("Kapanma süresi (ms)", "Hide duration (ms)"),
    ("Gizlenme gecikmesi (ms)", "Hide delay (ms)"),
    ("Fare bardan çıktıktan sonra beklenecek süre", "Wait after the pointer leaves the bar"),
    ("Bar modülleri", "Bar modules"),
    ("Çalışma alanları", "Workspaces"),
    ("Saat", "Clock"),
    ("Çalan medya", "Now playing"),
    ("Ses", "Volume"),
    ("Batarya", "Battery"),
    ("Kontrol merkezi modülleri", "Control center modules"),
    ("ASUS fan modu", "ASUS fan mode"),
    ("Geçiş", "Geçiş"),
    ("Uygulama ses kaydırıcıları", "Per-app volume sliders"),
    ("Mikrofon", "Microphone"),
    ("Parlaklık", "Brightness"),
    ("Orta pencere modülleri", "Center window modules"),
    ("Ajanda (Google Takvim)", "Agenda (Google Calendar)"),
    ("Medya paneli", "Media panel"),
    ("Genel", "General"),
    ("Çalışma alanı sayısı", "Number of workspaces"),
    ("Saatte saniyeyi göster", "Show seconds"),
    ("Ses üst sınırı (%)", "Volume limit (%)"),
    ("CPU / RAM / GPU yenileme (ms)", "CPU / RAM / GPU refresh (ms)"),
    ("Başlangıç", "Startup"),
    ("ags-rs başlarken çalışır (ayar değişikliğiyle yeniden yüklenince çalışmaz)", "Runs when ags-rs starts (not when it reloads after a settings change)"),
    ("nm-applet'i başlat", "Start nm-applet"),
    ("Gemini'yi başlat", "Start Gemini"),
    ("Ek başlangıç komutları", "Extra startup commands"),
    ("Her satıra bir komut. Örn: swaync", "One command per line, e.g. swaync"),
    ("Panel ayarlarını kaydet", "Save panel settings"),
    ("Varsayılanlara dön", "Reset to defaults"),
    ("Panel ayarları kaydedildi", "Panel settings saved"),
    ("Kaydedilemedi", "Couldn't save"),
    // --- jelwindo sayfası
    ("hyprpaper başlatılamadı", "couldn't start hyprpaper"),
    ("Jelwindo pencere kenarlıkları", "Jelwindo window borders"),
    ("yazıldı (Hyprland çalışmıyor)", "written (Hyprland isn't running)"),
    ("kenarlık renkleri yazıldı, jelwindo kendisi uygular", "border colors written, jelwindo applies them itself"),
    ("{} zaten var", "{} already exists"),
    ("config.toml okunamadı (sözdizimi hatası):\n{}", "Couldn't read config.toml (syntax error):\n{}"),
    ("düzenlenen girdi dosyada bulunamadı", "the edited entry wasn't found in the file"),
    ("config.toml içindeki \"{}\" beklenen türde değil; elle düzelt", "\"{}\" in config.toml has an unexpected type; fix it by hand"),
    ("\"{}\" bölümü bu sayfa açıkken dosyada da değişmiş. Üzerine yazılmadı; \"Vazgeç\" ile dosyayı yeniden yükle.", "The \"{}\" section also changed on disk while this page was open. Nothing was written; use \"Discard\" to reload the file."),
    ("tuş eksik (örn. SUPER+Q)", "key is missing (e.g. SUPER+Q)"),
    ("bilinmeyen değiştirici: {}", "unknown modifier: {}"),
    ("bilinmeyen tuş: {}", "unknown key: {}"),
    ("Yerleşim", "Layout"),
    ("Yeni pencerelerin nasıl döşeneceği", "How new windows are tiled"),
    ("İç boşluk (px)", "Inner gap (px)"),
    ("Her pencerenin çevresindeki boşluk", "Space around each window"),
    ("Dış boşluk (px)", "Outer gap (px)"),
    ("Ekran kenarındaki boşluk", "Space at the screen edge"),
    ("Kenarlık kalınlığı (px)", "Border width (px)"),
    ("Pencere kenarlıkları", "Window borders"),
    ("Kapalıyken pencerelerin çevresinde çizgi çizilmez", "When off, no line is drawn around windows"),
    ("Odak fareyi izlesin", "Focus follows mouse"),
    ("İkiye bölen", "Splitting"),
    ("Ana pencere ve yığın", "Main window and stack"),
    ("Yana kayan", "Scrolling"),
    ("Alandan sonra pencere seç", "Pick a window after the workspace"),
    ("SUPER basılıyken 2, sonra 4: 2. çalışma alanının 4. penceresi", "While holding SUPER, 2 then 4: 4th window of workspace 2"),
    ("Yana kayan yerleşim", "Scrolling layout"),
    ("Yalnızca \"Yana kayan\" yerleşimde etkilidir.", "Only used by the \"Scrolling\" layout."),
    ("Sütun genişliği (%)", "Column width (%)"),
    ("Sırayla geçilen genişlikler (%), boşlukla ayır (ör. 50 66.67 100)", "Widths to cycle through (%), separated by spaces (e.g. 50 66.67 100)"),
    ("X11 programları", "X11 apps"),
    ("Steam ve eski oyunlar gibi X11 programları için; xwayland-satellite ve Xwayland kurulu olmalı.", "For X11 apps such as Steam and older games; needs xwayland-satellite and Xwayland installed."),
    ("X11 desteği", "X11 support"),
    ("Değişiklik sonraki oturumda geçerli olur", "Takes effect in the next session"),
    ("xwayland-satellite komutu ya da yolu", "xwayland-satellite command or path"),
    ("Yeni pencerenin ekrana göre genişliği", "Width of a new window relative to the screen"),
    ("Sütun genişliğini değiştir", "Cycle column width"),
    ("Dosyadaki değer geçersiz: {}", "Invalid value in the file: {}"),
    ("Arka plan rengi", "Background color"),
    ("Duvar kağıdı yokken görünür", "Shown when there is no wallpaper"),
    ("Kenarlık renkleri", "Border colors"),
    ("Hedefler sekmesinde Jelwindo açıksa \"Uygula\" bunları paletten yeniden yazar.", "If Jelwindo is on in the Targets tab, \"Apply\" rewrites these from the palette."),
    ("Etkin pencere", "Active window"),
    ("Etkin olmayan pencere", "Inactive window"),
    ("Klavye ve fare", "Keyboard and mouse"),
    ("Klavye düzeni", "Keyboard layout"),
    ("Düzen çeşidi (ör. f)", "Layout variant (e.g. f)"),
    ("XKB seçenekleri (ör. caps:escape)", "XKB options (e.g. caps:escape)"),
    ("Tuş yineleme hızı", "Key repeat rate"),
    ("Saniyedeki yineleme; 0 = kapalı", "Repeats per second; 0 = off"),
    ("Yineleme gecikmesi (ms)", "Repeat delay (ms)"),
    ("Fare hassasiyeti", "Mouse sensitivity"),
    ("-1 (yavaş) ile 1 (hızlı) arası", "From -1 (slow) to 1 (fast)"),
    ("Doğal kaydırma (fare)", "Natural scrolling (mouse)"),
    ("Dokunmatik yüzey", "Touchpad"),
    ("Doğal kaydırma", "Natural scrolling"),
    ("Dokunarak tıkla", "Tap to click"),
    ("Kaydırma çarpanı", "Scroll factor"),
    ("Yazarken devre dışı bırak", "Disable while typing"),
    ("Üç parmakla çalışma alanı değiştir", "Switch workspaces with three fingers"),
    ("İmleç", "Cursor"),
    ("İmleç teması", "Cursor theme"),
    ("İmleç boyutu", "Cursor size"),
    ("Komut çalıştır", "Run command"),
    ("Komut (ör. ghostty)", "Command (e.g. ghostty)"),
    ("Pencereyi kapat", "Close window"),
    ("Yüzen / döşeli", "Toggle floating"),
    ("Tam ekran", "Fullscreen"),
    ("Bölme yönünü değiştir", "Toggle split direction"),
    ("Pseudo döşeme", "Pseudo-tile"),
    ("Odağı taşı", "Move focus"),
    ("left, right, up ya da down", "left, right, up or down"),
    ("Pencereyi taşı", "Move window"),
    ("Çalışma alanına geç", "Go to workspace"),
    ("Numara ya da e+1 / e-1", "Number or e+1 / e-1"),
    ("Pencereyi çalışma alanına gönder", "Send window to workspace"),
    ("Özel alanı aç / kapat", "Toggle special workspace"),
    ("Özel alanın adı (ör. magic)", "Special workspace name (e.g. magic)"),
    ("Pencereyi özel alana gönder", "Send window to special workspace"),
    ("Fareyle taşı", "Move with mouse"),
    ("Fareyle boyutlandır", "Resize with mouse"),
    ("Ayarları yeniden yükle", "Reload config"),
    ("Oturumu kapat", "Quit session"),
    ("{} henüz yok. Örnek ayardan oluşturulabilir:\n{}", "{} doesn't exist yet. It can be created from the example config:\n{}"),
    ("{} henüz yok. Temel kısayollarla küçük bir dosya oluşturulabilir.", "{} doesn't exist yet. A small file with basic shortcuts can be created."),
    ("Ayar dosyasını oluştur", "Create config file"),
    ("Ayar dosyası oluşturuldu", "Config file created"),
    ("Ayar dosyası yok", "No config file"),
    ("Yeniden dene", "Try again"),
    ("Dosyaya dokunulmadı. Hatayı bir metin düzenleyicide düzeltip yeniden dene.", "The file was not touched. Fix the error in a text editor and try again."),
    ("Ayar dosyası okunamadı", "Couldn't read the config file"),
    ("Kaydedince jelwindo hemen uygular.", "jelwindo applies changes as soon as you save."),
    ("Kaydedilmemiş değişiklikler", "Unsaved changes"),
    ("Kaydet", "Save"),
    ("Vazgeç", "Discard"),
    ("Jelwindo ayarları kaydedildi", "Jelwindo settings saved"),
    ("Ekranlar", "Displays"),
    ("\"*\" adı, kendi girdisi olmayan her ekrana uygulanır.", "The name \"*\" applies to every display without its own entry."),
    ("Kısayollar", "Shortcuts"),
    ("Aynı tuşa birden çok kısayol verilirse hepsi çalışır.", "If a key has several shortcuts, all of them run."),
    ("Pencere kuralları", "Window rules"),
    ("Eşleşen pencerelere uygulanır.", "Applied to matching windows."),
    ("Ortam değişkenleri", "Environment variables"),
    ("jelwindo'nun başlattığı uygulamalara verilir; ~ ve $HOME açılır.", "Passed to apps started by jelwindo; ~ and $HOME are expanded."),
    ("Başlangıç komutları", "Startup commands"),
    ("jelwindo açılırken çalışır.", "Run when jelwindo starts."),
    ("Ekle", "Add"),
    ("Sil", "Remove"),
    ("Düzenle", "Edit"),
    ("Henüz yok", "None yet"),
    ("otomatik ölçek", "automatic scale"),
    ("başlık: {}", "title: {}"),
    ("eşleşme yok (atlanır)", "no match (skipped)"),
    ("uygulama kimliği ya da başlık gerekli", "an app ID or a title is required"),
    ("fareyle taşıma ve boyutlandırma bir fare düğmesi ister (örn. SUPER+mouse:272)", "moving and resizing with the mouse needs a mouse button (e.g. SUPER+mouse:272)"),
    ("opaklık {}", "opacity {}"),
    ("yüzen", "floating"),
    ("sabitlenmiş", "pinned"),
    ("tam ekran", "fullscreen"),
    ("kenarlıksız", "no border"),
    ("çalışma alanı {}", "workspace {}"),
    ("Kısayol", "Shortcut"),
    ("Pencere kuralı", "Window rule"),
    ("Ekran", "Display"),
    ("Ortam değişkeni", "Environment variable"),
    ("Başlangıç komutu", "Startup command"),
    ("İptal", "Cancel"),
    ("Ayar dosyası bu sırada değişti; pencereyi kapatıp yeniden aç", "The config file changed in the meantime; close this dialog and open it again"),
    ("Tuşları yakala ya da elle yaz: SUPER+Q, SUPER+mouse:272, SUPER+wheel_up, code:31", "Capture the keys or type them: SUPER+Q, SUPER+mouse:272, SUPER+wheel_up, code:31"),
    ("Tuş", "Key"),
    ("Eylem", "Action"),
    ("Parametre", "Parameter"),
    ("Basılı tutunca yinele", "Repeat while held"),
    ("Ekran kilitliyken de çalış", "Also run while the screen is locked"),
    ("bu eylem için değer gerekli: {}", "this action needs a value: {}"),
    ("Eşleşme", "Match"),
    ("Yalnızca ^ $ ve .* desteklenir. Boş alana bakılmaz; tüm pencereler için .* yaz.", "Only ^ $ and .* are supported. Empty fields are ignored; use .* for every window."),
    ("Uygulama kimliği (app_id, ör. ^code$)", "App ID (app_id, e.g. ^code$)"),
    ("Pencere başlığı", "Window title"),
    ("Uygulanacaklar", "Effects"),
    ("Opaklık", "Opacity"),
    ("Yüzen aç", "Open floating"),
    ("Sabitle", "Pin"),
    ("Her çalışma alanında görünür", "Visible on every workspace"),
    ("Kenarlık", "Border"),
    ("Tam ekran aç", "Open fullscreen"),
    ("Çalışma alanı", "Workspace"),
    ("0: değiştirme", "0: don't change"),
    ("Bağlı ekranlar: {}", "Connected displays: {}"),
    ("Ad (\"*\" = tüm ekranlar)", "Name (\"*\" = all displays)"),
    ("Kip (preferred ya da 1920x1200@144)", "Mode (preferred or 1920x1200@144)"),
    ("Ölçek", "Scale"),
    ("0: otomatik", "0: automatic"),
    ("Konum (auto ya da 0x0)", "Position (auto or 0x0)"),
    ("ölçek 0 (otomatik) ya da en az 0,5 olmalı", "scale must be 0 (automatic) or at least 0.5"),
    ("ekran adı boş olamaz", "display name can't be empty"),
    ("geçersiz kip: {}", "invalid mode: {}"),
    ("geçersiz konum: {}", "invalid position: {}"),
    ("Ad", "Name"),
    ("Değer", "Value"),
    ("geçersiz değişken adı", "invalid variable name"),
    ("komut boş olamaz", "command can't be empty"),
    ("Yakala", "Capture"),
    ("Tıkla, sonra tuşlara bas (Esc: vazgeç)", "Click, then press the keys (Esc: cancel)"),
    ("Tuşlara bas…", "Press keys…"),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tf_fills_placeholders() {
        EN.store(true, Ordering::Relaxed);
        assert_eq!(t("Ayarlar"), "Settings");
        assert_eq!(tf("{} tema bulundu", &[&3]), "3 themes found");
        EN.store(false, Ordering::Relaxed);
        assert_eq!(tf("{} tema bulundu", &[&3]), "3 tema bulundu");
    }
    #[test]
    fn no_duplicate_keys() {
        for (i, (k, _)) in TABLE.iter().enumerate() {
            assert!(!TABLE[i + 1..].iter().any(|(k2, _)| k2 == k), "çift anahtar: {k}");
        }
    }
}
