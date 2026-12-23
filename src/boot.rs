//! Açılış: systemd-boot menü ayarları (loader.conf) ve UKI açılış resmi (mkinitcpio --splash).
//!
//! Dosyalar root'a ait olduğundan kullanıcı tarafında yeni içerik hazırlanır, yazma ve UKI'yi
//! yeniden oluşturma tek bir `pkexec` çağrısıyla yapılır (şifre bir kez sorulur).

use crate::i18n::{t, tf};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const LOADER: &str = "/boot/loader/loader.conf";
const PRESET_DIR: &str = "/etc/mkinitcpio.d";
pub const ARCH_SPLASH: &str = "/usr/share/systemd/bootctl/splash-arch.bmp";
pub const TEMA_SPLASH: &str = "/usr/local/share/tema/splash.bmp";

/// systemd-boot + mkinitcpio UKI kurulu mu
pub fn available() -> bool {
    Path::new(LOADER).exists()
}

// ------------------------------------------------------------------ loader.conf

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loader {
    pub timeout: Option<u32>,
    pub default: Option<String>,
    pub console_mode: Option<String>,
}

pub fn read_loader_src() -> String {
    fs::read_to_string(LOADER).unwrap_or_default()
}

fn key_re(key: &str) -> Regex {
    Regex::new(&format!(r"(?m)^[ \t]*{}[ \t]+(\S.*?)[ \t]*$", regex::escape(key))).unwrap()
}

pub fn parse_loader(src: &str) -> Loader {
    let get = |k: &str| key_re(k).captures(src).map(|c| c[1].to_string());
    Loader {
        timeout: get("timeout").and_then(|v| v.parse().ok()),
        default: get("default"),
        console_mode: get("console-mode"),
    }
}

/// Anahtarın yorum olmayan satırını değiştirir; None ise siler, yoksa sona ekler.
fn set_key(src: &str, key: &str, val: Option<&str>) -> String {
    let re = Regex::new(&format!(r"(?m)^[ \t]*{}[ \t]+.*$\n?", regex::escape(key))).unwrap();
    match val {
        None => re.replace_all(src, "").to_string(),
        Some(v) if re.is_match(src) => re.replacen(src, 1, format!("{key} {v}\n").as_str()).to_string(),
        Some(v) => {
            let mut out = src.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out + &format!("{key} {v}\n")
        }
    }
}

pub fn render_loader(src: &str, l: &Loader) -> String {
    let timeout = l.timeout.map(|v| v.to_string());
    let out = set_key(src, "timeout", timeout.as_deref());
    let out = set_key(&out, "default", l.default.as_deref());
    set_key(&out, "console-mode", l.console_mode.as_deref())
}

/// Menüdeki girişler: UKI'ler (EFI/Linux/*.efi) ve klasik girişler (loader/entries/*.conf)
pub fn entries() -> Vec<String> {
    let boot = Path::new(LOADER).parent().and_then(Path::parent).unwrap_or(Path::new("/boot"));
    let mut v = Vec::new();
    for (dir, ext) in [("EFI/Linux", "efi"), ("loader/entries", "conf")] {
        for e in fs::read_dir(boot.join(dir)).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
                if let Some(n) = p.file_name().and_then(|n| n.to_str()) {
                    v.push(n.to_string());
                }
            }
        }
    }
    v.sort();
    v
}

// ------------------------------------------------------------------ açılış resmi

/// UKI üreten preset'ler: (ad, içerik)
fn uki_presets() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = fs::read_dir(PRESET_DIR)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?.strip_suffix(".preset")?.to_string();
            let src = fs::read_to_string(&p).ok()?;
            Regex::new(r"(?m)^[ \t]*\w+_uki=").unwrap().is_match(&src).then_some((name, src))
        })
        .collect();
    v.sort();
    v
}

fn opts_re() -> Regex {
    Regex::new(r#"(?m)^([ \t]*default_options=)(["']?)(.*?)(["']?)[ \t]*$"#).unwrap()
}

/// Şu an kullanılan açılış resmi (ilk UKI preset'inin default_options'ındaki --splash)
pub fn current_splash() -> Option<PathBuf> {
    let (_, src) = uki_presets().into_iter().next()?;
    let opts = opts_re().captures(&src)?[3].to_string();
    Regex::new(r"--splash[ \t=]+(\S+)").unwrap().captures(&opts).map(|c| PathBuf::from(&c[1]))
}

/// Preset'in default_options satırındaki --splash'ı değiştirir (None: kaldırır)
pub fn set_splash_in_preset(src: &str, splash: Option<&str>) -> String {
    let strip = Regex::new(r"[ \t]*--splash[ \t=]+\S+").unwrap();
    let re = opts_re();
    if let Some(c) = re.captures(src) {
        let mut opts = strip.replace_all(&c[3], "").trim().to_string();
        if let Some(s) = splash {
            opts = format!("--splash {s} {opts}").trim().to_string();
        }
        let q = if c[2].is_empty() { "\"" } else { &c[2] };
        return re.replacen(src, 1, format!("${{1}}{q}{opts}{q}").as_str()).to_string();
    }
    match splash {
        None => src.to_string(),
        Some(s) => {
            let mut out = src.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out + &format!("default_options=\"--splash {s}\"\n")
        }
    }
}

/// Resmi ekranı kaplayacak şekilde (cover) w×h boyutuna getirip 24 bit BMP olarak yazar.
/// systemd-stub yalnızca sıkıştırılmamış BMP gösterir.
pub fn make_bmp(img: &Path, w: i32, h: i32, out: &Path) -> Result<(), String> {
    use gtk::gdk_pixbuf::{InterpType, Pixbuf};
    let pb = Pixbuf::from_file(img).map_err(|e| e.to_string())?;
    let (iw, ih) = (pb.width() as f64, pb.height() as f64);
    let s = (w as f64 / iw).max(h as f64 / ih);
    let (sw, sh) = (((iw * s).ceil() as i32).max(w), ((ih * s).ceil() as i32).max(h));
    let scaled = pb.scale_simple(sw, sh, InterpType::Hyper).ok_or("scale")?;
    let pb = scaled.new_subpixbuf((sw - w) / 2, (sh - h) / 2, w, h);
    let bytes = pb.read_pixel_bytes();
    let (stride, nc) = (pb.rowstride() as usize, pb.n_channels() as usize);

    let row = (w as usize * 3).div_ceil(4) * 4;
    let size = 54 + row * h as usize;
    let mut b = Vec::with_capacity(size);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&(size as u32).to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&h.to_le_bytes()); // pozitif: satırlar alttan üste
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&[0; 4]); // BI_RGB
    b.extend_from_slice(&((row * h as usize) as u32).to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    for y in (0..h as usize).rev() {
        let line = &bytes[y * stride..];
        let start = b.len();
        for x in 0..w as usize {
            let p = &line[x * nc..x * nc + 3];
            b.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        b.resize(start + row, 0);
    }
    if let Some(d) = out.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(out, b).map_err(|e| e.to_string())
}

/// İlk monitörün fiziksel çözünürlüğü (firmware genelde panelin yerel çözünürlüğünü kullanır)
pub fn screen_size() -> (i32, i32) {
    let out = Command::new("hyprctl")
        .args(["monitors"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    Regex::new(r"(?m)^\s+(\d+)x(\d+)@")
        .unwrap()
        .captures(&out)
        .and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)))
        .unwrap_or((1920, 1080))
}

// ------------------------------------------------------------------ kaydet (root)

#[derive(Clone, Debug)]
pub enum Splash {
    Keep,
    None,
    Arch,
    /// Herhangi bir resim; BMP'ye çevrilip /usr/local/share/tema/splash.bmp olarak kurulur
    Image(PathBuf),
}

/// root olarak çalışan betik. Yalnızca loader.conf'a, tema'nın splash dosyasına ve
/// /etc/mkinitcpio.d/<ad>.preset dosyalarına yazar; ilk yazışta .tema-bak yedeği alır.
const ROOT_SCRIPT: &str = r#"set -eu
while [ $# -gt 0 ]; do
  case "$1" in
    loader)
      dst=/boot/loader/loader.conf
      [ -e "$dst.tema-bak" ] || cp "$dst" "$dst.tema-bak"
      printf '%s' "$2" > "$dst.tema-new"; mv -f "$dst.tema-new" "$dst"
      echo "loader.conf yazıldı"; shift 2 ;;
    splash)
      install -D -m 0644 "$2" /usr/local/share/tema/splash.bmp
      echo "splash kuruldu"; shift 2 ;;
    preset)
      case "$2" in ''|*/*|.*) echo "geçersiz preset: $2" >&2; exit 2 ;; esac
      dst="/etc/mkinitcpio.d/$2.preset"
      [ -f "$dst" ] || { echo "preset yok: $dst" >&2; exit 2; }
      [ -e "$dst.tema-bak" ] || cp -a "$dst" "$dst.tema-bak"
      printf '%s' "$3" > "$dst.tema-new"; mv -f "$dst.tema-new" "$dst"
      mkinitcpio -p "$2"; shift 3 ;;
    *) echo "bilinmeyen işlem: $1" >&2; exit 2 ;;
  esac
done
"#;

/// Polkit kimlik doğrulama ajanı yoksa başlatmayı dener (yoksa pkexec arayüzden şifre soramaz)
fn ensure_polkit_agent() {
    let agents = "polkit-kde-authentication-agent|hyprpolkitagent|polkit-gnome-authentication-agent|\
                  lxqt-policykit-agent|polkit-mate-authentication-agent|xfce-polkit|soteria|polkit-agent-helper";
    let running = || {
        Command::new("pgrep")
            .args(["-f", agents])
            .stdout(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if running() {
        return;
    }
    let started = Command::new("systemctl")
        .args(["--user", "start", "plasma-polkit-agent.service"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !started {
        for bin in [
            "/usr/lib/polkit-kde-authentication-agent-1",
            "/usr/lib/hyprpolkitagent/hyprpolkitagent",
            "/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1",
            "/usr/bin/lxqt-policykit-agent",
        ] {
            if Path::new(bin).exists() {
                let _ = Command::new("setsid").args(["-f", bin]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
                break;
            }
        }
    }
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if running() {
            std::thread::sleep(std::time::Duration::from_millis(300)); // kayıt için
            return;
        }
    }
}

/// Değişen her şeyi tek pkexec çağrısıyla uygular. Ok: yapılanların özeti; Err: hata + çıktı sonu.
pub fn save(loader: Option<String>, splash: Splash) -> Result<String, String> {
    let mut args: Vec<String> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    if let Some(l) = loader {
        args.extend(["loader".into(), l]);
        done.push(t("menü ayarları").into());
    }
    let target = match &splash {
        Splash::Keep => None,
        Splash::None => Some(None),
        Splash::Arch => Some(Some(ARCH_SPLASH.to_string())),
        Splash::Image(img) => {
            let bmp = crate::targets::home().join(".cache/tema/splash.bmp");
            let (w, h) = screen_size();
            make_bmp(img, w, h, &bmp).map_err(|e| tf("resim BMP'ye çevrilemedi: {}", &[&e]))?;
            args.extend(["splash".into(), bmp.display().to_string()]);
            Some(Some(TEMA_SPLASH.to_string()))
        }
    };
    if let Some(sp) = target {
        let presets = uki_presets();
        if presets.is_empty() {
            return Err(t("UKI üreten mkinitcpio preset'i bulunamadı (/etc/mkinitcpio.d)").into());
        }
        for (name, src) in presets {
            let new = set_splash_in_preset(&src, sp.as_deref());
            args.extend(["preset".into(), name, new]);
        }
        done.push(t("açılış resmi (UKI yeniden oluşturuldu)").into());
    }
    if args.is_empty() {
        return Ok(t("değişiklik yok").into());
    }
    ensure_polkit_agent();
    let out = Command::new("pkexec")
        .args(["/bin/sh", "-c", ROOT_SCRIPT, "tema-boot"])
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| tf("pkexec çalıştırılamadı: {}", &[&e]))?;
    if out.status.success() {
        return Ok(done.join(", "));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let tail: Vec<&str> = text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect();
    let why = match out.status.code() {
        Some(126) => t("Yetki verilmedi (şifre penceresi kapatıldı ya da şifre yanlış)."),
        Some(127) if text.contains("authentication agent") => t("Şifre soracak polkit ajanı bulunamadı."),
        _ => t("Komut hata verdi."),
    };
    Err(format!("{why}\n\n{}", tail.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_roundtrip() {
        let src = "timeout 3\n#console-mode keep\n";
        let l = parse_loader(src);
        assert_eq!(l.timeout, Some(3));
        assert_eq!(l.console_mode, None);
        let out = render_loader(src, &Loader { timeout: Some(0), default: Some("@saved".into()), console_mode: Some("max".into()) });
        assert_eq!(out, "timeout 0\n#console-mode keep\ndefault @saved\nconsole-mode max\n");
        let back = render_loader(&out, &Loader { timeout: Some(3), default: None, console_mode: None });
        assert_eq!(back, "timeout 3\n#console-mode keep\n");
    }

    #[test]
    fn preset_splash() {
        let src = "PRESETS=('default')\ndefault_uki=\"/boot/EFI/Linux/arch-linux.efi\"\ndefault_options=\"--splash /usr/share/systemd/bootctl/splash-arch.bmp\"\n";
        let a = set_splash_in_preset(src, Some(TEMA_SPLASH));
        assert!(a.contains("default_options=\"--splash /usr/local/share/tema/splash.bmp\"\n"), "{a}");
        let b = set_splash_in_preset(&a, None);
        assert!(b.contains("default_options=\"\"\n"), "{b}");
        let c = set_splash_in_preset("default_uki=\"x\"\n", Some("/a.bmp"));
        assert_eq!(c, "default_uki=\"x\"\ndefault_options=\"--splash /a.bmp\"\n");
        let d = set_splash_in_preset("default_options=\"-S autodetect\"\n", Some("/a.bmp"));
        assert_eq!(d, "default_options=\"--splash /a.bmp -S autodetect\"\n");
    }
}
