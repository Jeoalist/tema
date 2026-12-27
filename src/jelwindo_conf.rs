//! jelwindo ayar dosyasının (~/.config/jelwindo/config.toml) arayüzden bağımsız düzenleme mantığı.
//!
//! Dosya `toml_edit` ile değiştirilir: yorumlar, düzen ve tanınmayan anahtarlar korunur. Arayüzdeki
//! her değişiklik bir `Edit` olarak tutulur; kaydederken dosya diskten yeniden okunur ve değişiklikler
//! onun üstüne uygulanır. Böylece sayfa açıkken başkasının (ör. "Uygula" ile renklerin) yazdığı
//! değerler ezilmez. Bozuk dosyaya asla yazılmaz.

use crate::i18n::{t, tf};
use crate::targets;
use std::path::{Path, PathBuf};
use toml_edit::{Array, ArrayOfTables, Decor, DocumentMut, Item, RawString, Table, TableLike, Value};

pub const ENV: &str = "env";
pub const STARTUP: &str = "startup";
pub const COMMANDS: &str = "commands";

/// jelwindo ile aynı yol: $XDG_CONFIG_HOME/jelwindo/config.toml
pub fn path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| targets::cfg(""))
        .join("jelwindo/config.toml")
}

/// Örnek dosya bulunamazsa yazılan en küçük geçerli ayar
pub const MINIMAL: &str = r##"# jelwindo ayarları (tema tarafından oluşturuldu)
# Kaydedilince jelwindo kendiliğinden yeniden okur.

[general]
gaps_in = 1
gaps_out = 10
border_size = 1
layout = "dwindle"

[colors]
active_border = "#a7c080"
inactive_border = "#374145"

[input]
kb_layout = "tr"

[[output]]
name = "*"
mode = "preferred"
scale = 0
position = "auto"

[[bind]]
key = "SUPER+Q"
action = "exec"
arg = "ghostty"

[[bind]]
key = "SUPER+R"
action = "exec"
arg = "fuzzel"

[[bind]]
key = "SUPER+C"
action = "close"

[[bind]]
key = "SUPER+V"
action = "float"

[[bind]]
key = "SUPER+F"
action = "fullscreen"

[[bind]]
key = "SUPER+1"
action = "workspace"
arg = "1"

[[bind]]
key = "SUPER+2"
action = "workspace"
arg = "2"

[[bind]]
key = "SUPER+SHIFT+1"
action = "movetoworkspace"
arg = "1"

[[bind]]
key = "SUPER+SHIFT+2"
action = "movetoworkspace"
arg = "2"

[[bind]]
key = "SUPER+mouse:272"
action = "movemouse"

[[bind]]
key = "SUPER+mouse:273"
action = "resizemouse"
"##;

/// Kurulu ya da kaynak ağacındaki geçerli config.example.toml
pub fn example() -> Option<PathBuf> {
    [
        targets::home().join(".local/share/jelwindo/config.example.toml"),
        PathBuf::from("/usr/local/share/jelwindo/config.example.toml"),
        PathBuf::from("/usr/share/jelwindo/config.example.toml"),
        PathBuf::from("/usr/share/doc/jelwindo/config.example.toml"),
        targets::home().join("development/jelwindo/config.example.toml"),
    ]
    .into_iter()
    .find(|p| std::fs::read_to_string(p).is_ok_and(|s| parse(&s).is_ok()))
}

/// Dosya yoksa örnekten (yoksa MINIMAL'den) oluşturur; var olan dosyaya dokunmaz.
pub fn create(path: &Path, example: Option<&Path>) -> Result<(), String> {
    if path.exists() {
        return Err(tf("{} zaten var", &[&path.display()]));
    }
    let text = example.and_then(|p| std::fs::read_to_string(p).ok()).filter(|s| parse(s).is_ok());
    targets::write(path, text.as_deref().unwrap_or(MINIMAL))
}

pub fn parse(src: &str) -> Result<DocumentMut, String> {
    src.parse().map_err(|e| tf("config.toml okunamadı (sözdizimi hatası):\n{}", &[&e]))
}

/// Yalnızca [colors] kenarlık renklerini değiştirir (Hedefler → Jelwindo)
pub fn set_colors(src: &str, active: &str, inactive: &str) -> Result<String, String> {
    let mut doc = parse(src)?;
    for (key, v) in [("active_border", active), ("inactive_border", inactive)] {
        Edit::Set { sec: &["colors"], key, val: Val::Str(v.into()) }.apply(&mut doc)?;
    }
    Ok(doc.to_string())
}

// ------------------------------------------------------------------ değerler

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Bool(bool),
    Int(i64),
    Num(f64),
    Nums(Vec<f64>),
    Str(String),
}

impl Val {
    /// `item`ı bu değerle aynı türde okur; tür uymuyorsa None
    fn read_like(&self, item: &Item) -> Option<Val> {
        match self {
            Val::Bool(_) => item.as_bool().map(Val::Bool),
            Val::Int(_) => item.as_integer().map(Val::Int),
            Val::Num(_) => item.as_value().and_then(number).map(Val::Num),
            Val::Nums(_) => item.as_array()?.iter().map(number).collect::<Option<_>>().map(Val::Nums),
            // jelwindo `arg = 3` gibi sayıları da metin sayar
            Val::Str(_) => item.as_str().map(str::to_string).or_else(|| item.as_integer().map(|i| i.to_string())).map(Val::Str),
        }
    }
    fn to_value(&self) -> Value {
        match self {
            Val::Bool(b) => (*b).into(),
            Val::Int(i) => (*i).into(),
            Val::Num(f) => (*f).into(),
            Val::Nums(v) => Value::Array(v.iter().copied().collect()),
            Val::Str(s) => s.as_str().into(),
        }
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).filter(|f| f.is_finite())
}

/// Tablodaki değer; yoksa ya da türü yanlışsa `def`
pub fn value(tbl: Option<&dyn TableLike>, key: &str, def: &Val) -> Val {
    tbl.and_then(|t| t.get(key)).and_then(|i| def.read_like(i)).unwrap_or_else(|| def.clone())
}

/// Anahtar dosyada var ama türü yanlışsa (sayfa varsayılanı gösterir) dosyadaki yazımı
pub fn unreadable(tbl: Option<&dyn TableLike>, key: &str, def: &Val) -> Option<String> {
    let item = tbl?.get(key)?;
    def.read_like(item).is_none().then(|| item.to_string().trim().to_string())
}

/// Ekrandaki yuvarlanmış sayıdan dosyaya yazılacak değer (1/`scale` hassasiyetle). Odak değişince
/// GTK gösterdiği metni yeniden okur; daha hassas olan eski değer bu yüzden değişmesin.
pub fn snap(shown: f64, old: f64, scale: f64) -> f64 {
    if (shown - old).abs() * scale <= 0.5 + 1e-6 { old } else { (shown * scale).round() / scale }
}

/// Oran listesinin ekrandaki yüzde yazımı: [0.5, 0.6667] → "50 66.67"
pub fn percents(v: &[f64]) -> String {
    v.iter().map(|n| ((n * 10_000.0).round() / 100.0).to_string()).collect::<Vec<_>>().join(" ")
}

/// `percents`in tersi; öğeler boşlukla ayrılır, sondaki virgül yok sayılır. "66,67" ondalıktır;
/// "50,100" gibi virgülden sonra ikiden çok basamak ayraç sanılmış olabileceğinden kabul edilmez. `old`daki daha hassas değerler korunur.
pub fn parse_percents(text: &str, old: &[f64], lo: f64, hi: f64) -> Option<Vec<f64>> {
    let v = text
        .split_whitespace()
        .map(|w| {
            let w = w.trim_end_matches([',', ';']);
            if w.split_once(',').is_some_and(|(_, frac)| frac.len() > 2) {
                return None;
            }
            let n = w.replace(',', ".").parse::<f64>().ok()? / 100.0;
            let n = old.iter().map(|o| snap(n, *o, 10_000.0)).find(|s| old.contains(s)).unwrap_or(snap(n, f64::MAX, 10_000.0));
            (lo..=hi).contains(&n).then_some(n)
        })
        .collect::<Option<Vec<_>>>()?;
    (!v.is_empty()).then_some(v)
}

pub fn section<'a>(doc: &'a DocumentMut, sec: &[&str]) -> Option<&'a dyn TableLike> {
    let mut cur: &dyn TableLike = doc.as_table();
    for s in sec {
        cur = cur.get(s)?.as_table_like()?;
    }
    Some(cur)
}

/// `[[bind]]` ya da `bind = [{...}]` girdileri
pub fn entries<'a>(doc: &'a DocumentMut, list: &str) -> Vec<&'a dyn TableLike> {
    match doc.get(list) {
        Some(Item::ArrayOfTables(a)) => a.iter().map(|t| t as &dyn TableLike).collect(),
        Some(Item::Value(Value::Array(a))) => {
            a.iter().filter_map(|v| v.as_inline_table().map(|t| t as &dyn TableLike)).collect()
        }
        _ => vec![],
    }
}

pub fn env(doc: &DocumentMut) -> Vec<(String, String)> {
    section(doc, &[ENV])
        .map(|t| {
            t.iter()
                .map(|(k, v)| {
                    let v = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string().trim().to_string());
                    (k.to_string(), v)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn commands(doc: &DocumentMut) -> Vec<String> {
    section(doc, &[STARTUP])
        .and_then(|s| s.get(COMMANDS))
        .and_then(Item::as_array)
        .map(|a| a.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
        .unwrap_or_default()
}

// ------------------------------------------------------------------ değişiklikler

/// Liste girdisinin bir alanı. `def` None ise her zaman yazılır; değilse dosyada olmayan ve
/// varsayılana eşit olan alan eklenmez.
#[derive(Clone, Debug)]
pub struct FieldVal {
    pub key: &'static str,
    pub val: Val,
    pub def: Option<Val>,
}

#[derive(Clone, Debug)]
pub enum Edit {
    Set { sec: &'static [&'static str], key: &'static str, val: Val },
    /// idx None: sona ekle
    Put { list: &'static str, idx: Option<usize>, fields: Vec<FieldVal> },
    Del { list: &'static str, idx: usize },
    EnvPut { old: Option<String>, key: String, val: String },
    EnvDel { key: String },
    CmdPut { idx: Option<usize>, val: String },
    CmdDel { idx: usize },
}

impl Edit {
    /// Sırası/konumu önemli olan bölüm: diskte değişmişse üstüne uygulanamaz
    fn list(&self) -> Option<&'static str> {
        match self {
            Edit::Set { .. } => None,
            Edit::Put { list, .. } | Edit::Del { list, .. } => Some(list),
            Edit::EnvPut { .. } | Edit::EnvDel { .. } => Some(ENV),
            Edit::CmdPut { .. } | Edit::CmdDel { .. } => Some(STARTUP),
        }
    }

    pub fn apply(&self, doc: &mut DocumentMut) -> Result<(), String> {
        match self {
            Edit::Set { sec, key, val } => {
                put(section_mut(doc, sec)?, key, val);
                Ok(())
            }
            Edit::Put { list, idx, fields } => put_entry(doc, list, *idx, fields),
            Edit::Del { list, idx } => del_entry(doc, list, *idx),
            Edit::EnvPut { old, key, val } => put_env(doc, old.as_deref(), key, val),
            Edit::EnvDel { key } => del_env(doc, key),
            Edit::CmdPut { idx, val } => put_cmd(doc, *idx, val),
            Edit::CmdDel { idx } => del_cmd(doc, *idx),
        }
    }
}

fn gone() -> String {
    t("düzenlenen girdi dosyada bulunamadı").into()
}
fn wrong_type(name: &str) -> String {
    tf("config.toml içindeki \"{}\" beklenen türde değil; elle düzelt", &[&name])
}

/// Değeri yazar; satırdaki yorumu korur. Zaten aynıysa yazım biçimine dokunmaz.
fn put(tbl: &mut dyn TableLike, key: &str, val: &Val) {
    match tbl.get_mut(key) {
        Some(item) if val.read_like(item).as_ref() == Some(val) => {}
        Some(Item::Value(v)) => {
            let decor = v.decor().clone();
            *v = val.to_value();
            *v.decor_mut() = decor;
        }
        _ => {
            tbl.insert(key, Item::Value(val.to_value()));
        }
    }
}

/// Bölümü döner, yoksa oluşturur
fn section_mut<'a>(doc: &'a mut DocumentMut, sec: &[&str]) -> Result<&'a mut dyn TableLike, String> {
    let mut cur: &mut dyn TableLike = doc.as_table_mut();
    for s in sec {
        if cur.get(s).is_none_or(Item::is_none) {
            let mut new = Table::new();
            new.set_dotted(cur.is_dotted());
            cur.insert(s, Item::Table(new));
        }
        cur = cur.get_mut(s).and_then(Item::as_table_like_mut).ok_or_else(|| wrong_type(&sec.join(".")))?;
    }
    Ok(cur)
}

fn put_fields(tbl: &mut dyn TableLike, fields: &[FieldVal]) {
    for f in fields {
        let readable = tbl.get(f.key).and_then(|i| f.val.read_like(i)).is_some();
        if readable || f.def.as_ref() != Some(&f.val) {
            put(tbl, f.key, &f.val);
        }
    }
}

fn put_entry(doc: &mut DocumentMut, list: &str, idx: Option<usize>, fields: &[FieldVal]) -> Result<(), String> {
    if doc.get(list).is_none_or(Item::is_none) {
        doc.insert(list, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    match doc.get_mut(list) {
        Some(Item::ArrayOfTables(a)) => match idx {
            Some(i) => put_fields(a.get_mut(i).ok_or_else(gone)?, fields),
            None => {
                let mut tbl = Table::new();
                put_fields(&mut tbl, fields);
                a.push(tbl);
            }
        },
        Some(Item::Value(Value::Array(a))) if a.iter().all(Value::is_inline_table) => match idx {
            Some(i) => put_fields(a.get_mut(i).and_then(Value::as_inline_table_mut).ok_or_else(gone)?, fields),
            None => {
                let mut tbl = toml_edit::InlineTable::new();
                put_fields(&mut tbl, fields);
                push_value(a, Value::InlineTable(tbl));
            }
        },
        _ => return Err(wrong_type(list)),
    }
    Ok(())
}

fn del_entry(doc: &mut DocumentMut, list: &str, idx: usize) -> Result<(), String> {
    match doc.get_mut(list) {
        Some(Item::ArrayOfTables(a)) => {
            if idx >= a.len() {
                return Err(gone());
            }
            let old = a.remove(idx);
            let text = comments_of(old.decor().prefix());
            if let Some(next) = a.get_mut(idx) {
                prepend(next.decor_mut(), &text);
            } else {
                if a.is_empty() {
                    doc.remove(list);
                }
                carry(doc, old.position(), &text);
            }
            Ok(())
        }
        Some(Item::Value(Value::Array(a))) if a.iter().all(Value::is_inline_table) => remove_value(a, idx),
        Some(_) => Err(wrong_type(list)),
        None => Err(gone()),
    }
}

fn put_env(doc: &mut DocumentMut, old: Option<&str>, key: &str, val: &str) -> Result<(), String> {
    let tbl = section_mut(doc, &[ENV])?;
    let renamed = old.filter(|o| *o != key);
    if (old.is_none() || renamed.is_some()) && tbl.contains_key(key) {
        return Err(tf("{} zaten var", &[&key]));
    }
    if let Some(o) = renamed {
        // Yeni ad sona eklenir; üstündeki ve yanındaki yorumlar birlikte taşınır
        let decor = tbl.key(o).ok_or_else(gone)?.leaf_decor().clone();
        let item = tbl.remove(o).ok_or_else(gone)?;
        tbl.insert(key, item);
        if let Some(mut k) = tbl.key_mut(key) {
            *k.leaf_decor_mut() = decor;
        }
    }
    put(tbl, key, &Val::Str(val.into()));
    Ok(())
}

fn del_env(doc: &mut DocumentMut, key: &str) -> Result<(), String> {
    let pos = doc.get(ENV).and_then(Item::as_table).and_then(Table::position);
    let tbl = section_mut(doc, &[ENV])?;
    let text = comments_of(tbl.key(key).ok_or_else(gone)?.leaf_decor().prefix());
    let next = tbl.iter().map(|(k, _)| k.to_string()).skip_while(|k| k != key).nth(1);
    tbl.remove(key);
    match next.as_deref().and_then(|n| tbl.key_mut(n)) {
        Some(mut k) => {
            let d = k.leaf_decor_mut();
            let cur = raw(d.prefix()).to_string();
            d.set_prefix(text + &cur);
        }
        None => carry(doc, pos, &text),
    }
    Ok(())
}

fn commands_mut(doc: &mut DocumentMut) -> Result<&mut Array, String> {
    let tbl = section_mut(doc, &[STARTUP])?;
    if tbl.get(COMMANDS).is_none_or(Item::is_none) {
        tbl.insert(COMMANDS, Item::Value(Value::Array(Array::new())));
    }
    tbl.get_mut(COMMANDS).and_then(Item::as_array_mut).ok_or_else(|| wrong_type("startup.commands"))
}

fn put_cmd(doc: &mut DocumentMut, idx: Option<usize>, val: &str) -> Result<(), String> {
    let a = commands_mut(doc)?;
    match idx {
        Some(i) => {
            let v = a.get_mut(i).ok_or_else(gone)?;
            if v.as_str() != Some(val) {
                let decor = v.decor().clone();
                *v = val.into();
                *v.decor_mut() = decor;
            }
        }
        None => push_value(a, val.into()),
    }
    Ok(())
}

fn del_cmd(doc: &mut DocumentMut, idx: usize) -> Result<(), String> {
    remove_value(commands_mut(doc)?, idx)
}

// ------------------------------------------------------------------ yorumları taşıma

fn raw(r: Option<&RawString>) -> &str {
    r.and_then(RawString::as_str).unwrap_or("")
}

/// İçinde yorum varsa metnin kendisi, yoksa boş
fn comments_of(r: Option<&RawString>) -> String {
    let s = raw(r);
    if s.contains('#') { s.to_string() } else { String::new() }
}

/// Tablo başlığının üstüne yorum ekler
fn prepend(decor: &mut Decor, text: &str) {
    if !text.is_empty() {
        let cur = decor.prefix().and_then(RawString::as_str).unwrap_or("\n").to_string();
        decor.set_prefix(format!("{text}{cur}"));
    }
}

/// Silinen girdinin üstündeki yorumu, dosyada ondan sonra gelen tabloya (yoksa dosya sonuna) taşır
fn carry(doc: &mut DocumentMut, pos: Option<isize>, text: &str) {
    fn visit(tbl: &mut Table, f: &mut dyn FnMut(&mut Table)) {
        for (_, item) in tbl.iter_mut() {
            match item {
                Item::Table(t) => {
                    f(t);
                    visit(t, f);
                }
                Item::ArrayOfTables(a) => {
                    for t in a.iter_mut() {
                        f(t);
                        visit(t, f);
                    }
                }
                _ => {}
            }
        }
    }
    if text.is_empty() {
        return;
    }
    let mut target: Option<isize> = None;
    visit(doc.as_table_mut(), &mut |t| {
        if let (Some(p), Some(old)) = (t.position(), pos) {
            if p > old && !t.is_implicit() && !t.is_dotted() && target.is_none_or(|x| p < x) {
                target = Some(p);
            }
        }
    });
    match target {
        Some(p) => visit(doc.as_table_mut(), &mut |t| {
            if t.position() == Some(p) && !t.is_implicit() && !t.is_dotted() {
                prepend(t.decor_mut(), text);
            }
        }),
        None => {
            let trailing = format!("{text}{}", raw(Some(doc.trailing())));
            doc.set_trailing(trailing);
        }
    }
}

/// Diziye, çok satırlıysa aynı girintiyle, değer ekler
fn push_value(a: &mut Array, mut v: Value) {
    let trailing = raw(Some(a.trailing())).to_string();
    let last = a.iter().last().map(|v| raw(v.decor().prefix()).to_string());
    let multiline = trailing.contains('\n') || last.as_deref().is_some_and(|p| p.contains('\n'));
    if multiline {
        let indent = match &last {
            Some(p) if p.contains('\n') => p.rsplit('\n').next().unwrap_or("").to_string(),
            _ => "  ".into(),
        };
        // Son öğenin yanındaki yorum yerinde kalsın diye yeni öğenin önüne geçer
        let before = if trailing.contains('#') { trailing.trim_end() } else { "" };
        v.decor_mut().set_prefix(format!("{before}\n{indent}"));
        v.decor_mut().set_suffix("");
        a.push_formatted(v);
        a.set_trailing("\n");
        a.set_trailing_comma(true);
    } else {
        a.push(v);
    }
}

fn remove_value(a: &mut Array, idx: usize) -> Result<(), String> {
    if idx >= a.len() {
        return Err(gone());
    }
    let old = a.remove(idx);
    let text = comments_of(old.decor().prefix()) + &comments_of(old.decor().suffix());
    let join = |text: &str, rest: &str| {
        // Yorum satır sonunda bitmeli, yoksa sonraki öğeyi yutar
        let sep = if rest.trim_start_matches([' ', '\t']).starts_with('\n') { "" } else { "\n" };
        format!("{}{sep}{rest}", text.trim_end())
    };
    if let Some(next) = a.get_mut(idx) {
        let cur = raw(next.decor().prefix()).to_string();
        if !text.is_empty() {
            next.decor_mut().set_prefix(join(&text, &cur));
        } else if idx == 0 && !cur.contains('\n') {
            next.decor_mut().set_prefix(raw(old.decor().prefix()));
        }
    } else if !text.is_empty() {
        let new = join(&text, raw(Some(a.trailing())));
        a.set_trailing(new);
    }
    Ok(())
}

// ------------------------------------------------------------------ oturum

/// Dosyanın yüklendiği hâli + henüz kaydedilmemiş değişiklikler
pub struct Session {
    pub base: String,
    loaded: DocumentMut,
    /// Değişiklikler uygulanmış hâl (arayüz bunu gösterir)
    pub doc: DocumentMut,
    edits: Vec<Edit>,
}

impl Session {
    pub fn open(text: &str) -> Result<Session, String> {
        let loaded = parse(text)?;
        Ok(Session { base: text.into(), doc: loaded.clone(), loaded, edits: vec![] })
    }

    pub fn dirty(&self) -> bool {
        !self.edits.is_empty()
    }

    /// Tek değer. Dosyadaki hâline geri dönülürse değişiklik sayılmaz.
    pub fn set(&mut self, sec: &'static [&'static str], key: &'static str, val: Val, def: &Val) -> Result<(), String> {
        let mut edits = self.edits.clone();
        edits.retain(|e| !matches!(e, Edit::Set { sec: s, key: k, .. } if *s == sec && *k == key));
        if value(section(&self.loaded, sec), key, def) != val {
            edits.push(Edit::Set { sec, key, val });
        }
        self.replay(edits)
    }

    pub fn push(&mut self, e: Edit) -> Result<(), String> {
        let mut edits = self.edits.clone();
        edits.push(e);
        self.replay(edits)
    }

    fn replay(&mut self, edits: Vec<Edit>) -> Result<(), String> {
        let mut doc = self.loaded.clone();
        for e in &edits {
            e.apply(&mut doc)?;
        }
        self.doc = doc;
        self.edits = edits;
        Ok(())
    }

    /// Diskteki güncel dosyanın üstüne yazar. Dönen değer: dosya bu arada başkasınca değişmiş miydi.
    /// Hata olursa dosyaya dokunulmaz ve değişiklikler durur.
    pub fn save(&mut self, path: &Path) -> Result<bool, String> {
        let disk = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut doc = parse(&disk)?;
        for list in self.edits.iter().filter_map(Edit::list) {
            if doc.get(list).map(shape) != self.loaded.get(list).map(shape) {
                return Err(tf(
                    "\"{}\" bölümü bu sayfa açıkken dosyada da değişmiş. Üzerine yazılmadı; \"Vazgeç\" ile dosyayı yeniden yükle.",
                    &[&list],
                ));
            }
        }
        for e in &self.edits {
            e.apply(&mut doc)?;
        }
        let out = doc.to_string();
        let next = Session::open(&out)?; // yazmadan önce: ürettiğimiz dosya geçerli mi
        if out != disk {
            targets::write(path, &out)?;
        }
        let external = disk != self.base;
        *self = next;
        Ok(external)
    }
}

/// İki dosyadaki aynı bölümü karşılaştırmak için metin hâli
fn shape(item: &Item) -> String {
    let mut d = DocumentMut::new();
    d.insert("x", item.clone());
    d.to_string()
}

// ------------------------------------------------------------------ kenarlık anahtarı

/// "Pencere kenarlıkları" anahtarı: jelwindo'da ayrı bir ayar yok, kapalı demek `border_size = 0` demek.
/// Son sıfırdan büyük kalınlığı hatırlar ki yeniden açınca geri gelsin.
#[derive(Clone, Copy, Debug)]
pub struct BorderToggle {
    last: i64,
}

impl Default for BorderToggle {
    fn default() -> Self {
        BorderToggle { last: 1 }
    }
}

impl BorderToggle {
    /// Dosyadan okunan ya da kalınlık satırına yazılan değer. Dönen: anahtar açık mı
    pub fn seen(&mut self, width: i64) -> bool {
        if width > 0 {
            self.last = width;
        }
        width > 0
    }
    /// Anahtar bu hâle gelince kalınlık ne olmalı
    pub fn width(self, on: bool, current: i64) -> i64 {
        match (on, current > 0) {
            (false, _) => 0,
            (true, true) => current,
            (true, false) => self.last,
        }
    }
}

// ------------------------------------------------------------------ tuş yazımı

/// Yakalanan tuşu config yazımına çevirir. `base`: tuşun Shift'siz keysym adı, `code`: XKB tuş kodu.
///
/// Tek harfler okunaklılık için büyük yazılır; `i` hariç: Türkçe düzende `I`, `ı` tuşunun Shift'lisidir.
pub fn combo(sup: bool, shift: bool, ctrl: bool, alt: bool, base: Option<&str>, code: u32) -> String {
    let mut s = String::new();
    for (on, name) in [(sup, "SUPER+"), (shift, "SHIFT+"), (ctrl, "CTRL+"), (alt, "ALT+")] {
        if on {
            s += name;
        }
    }
    match base {
        Some(k) if k.len() == 1 && k != "i" => s + &k.to_ascii_uppercase(),
        Some(k) if !k.is_empty() && !k.starts_with("0x") => s + k,
        _ => s + &format!("code:{code}"),
    }
}

/// Tuş yazımında sorun varsa açıklaması. `known`: keysym adı tanınıyor mu
pub fn key_problem(key: &str, known: impl Fn(&str) -> bool) -> Option<String> {
    let mut parts: Vec<&str> = key.split('+').map(str::trim).collect();
    let last = parts.pop().unwrap_or("");
    if last.is_empty() || parts.iter().any(|p| p.is_empty()) {
        return Some(t("tuş eksik (örn. SUPER+Q)").into());
    }
    // jelwindo'nun kabul ettiği adlar (eş adlarıyla)
    const MODS: [&str; 9] = ["SUPER", "SHIFT", "CTRL", "ALT", "WIN", "LOGO", "MOD4", "CONTROL", "MOD1"];
    if let Some(m) = parts.iter().find(|p| !MODS.contains(&p.to_uppercase().as_str())) {
        return Some(tf("bilinmeyen değiştirici: {}", &[m]));
    }
    let num = |s: &str| s.parse::<u32>().is_ok();
    let ok = match last.split_once(':') {
        Some(("code" | "mouse", n)) => num(n),
        Some(_) => false,
        None => matches!(last, "wheel_up" | "wheel_down") || known(last),
    };
    (!ok).then(|| tf("bilinmeyen tuş: {}", &[&last]))
}

/// Eylemin parametresi jelwindo'nun kabul edeceği gibi mi (değilse kısayol atlanır)
pub fn valid_arg(action: &str, arg: &str) -> bool {
    match action {
        "exec" => !arg.is_empty(),
        "focus" | "movewindow" => ["left", "right", "up", "down"].contains(&arg),
        "workspace" | "movetoworkspace" => regex::Regex::new(r"^(e?[+-])?[1-9]\d*$").unwrap().is_match(arg),
        _ => true,
    }
}

/// "preferred" ya da "1920x1200" / "1920x1200@144"
pub fn valid_mode(s: &str) -> bool {
    s == "preferred" || regex::Regex::new(r"^[1-9]\d{0,4}x[1-9]\d{0,4}(@[1-9]\d{0,3}(\.\d+)?)?$").unwrap().is_match(s)
}

/// "auto" ya da "0x0" / "-1920x0"
pub fn valid_position(s: &str) -> bool {
    s == "auto" || regex::Regex::new(r"^-?\d{1,5}x-?\d{1,5}$").unwrap().is_match(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r##"# benim ayarlarım
[general]
gaps_in = 1      # iç boşluk
gelecek = "x"    # tanınmayan anahtar

[colors] # tema yazar
active_border = '#000000'   # etkin

[env]
# ags için
GEMINI_BACKEND = "layer"
B = "2"

[startup]
commands = [
  "hyprpaper", # duvar kağıdı
  # panel
  "ags-rs", # bar
]

# --- uygulamalar ---
[[bind]]
key = "SUPER+Q" # terminal
action = "exec"
arg = "ghostty"
ozel = 3

# kapat
[[bind]]
key = "SUPER+C"
action = "close"

# --- kurallar ---
[[rule]]
app_id = "^code$"
opacity = 0.8
# dosya sonu
"##;

    fn s(v: &str) -> Val {
        Val::Str(v.into())
    }
    fn bind(key: &str, action: &str, arg: &str) -> Vec<FieldVal> {
        vec![
            FieldVal { key: "key", val: s(key), def: None },
            FieldVal { key: "action", val: s(action), def: None },
            FieldVal { key: "arg", val: s(arg), def: Some(s("")) },
            FieldVal { key: "locked", val: Val::Bool(false), def: Some(Val::Bool(false)) },
        ]
    }
    fn run(src: &str, edits: &[Edit]) -> String {
        let mut d = parse(src).unwrap();
        for e in edits {
            e.apply(&mut d).unwrap();
        }
        let out = d.to_string();
        parse(&out).unwrap_or_else(|e| panic!("{e}\n{out}"));
        out
    }
    /// Kaynaktaki her yorum çıktıda da var mı
    fn assert_comments(src: &str, out: &str) {
        for l in src.lines().filter(|l| l.trim_start().starts_with('#')) {
            assert!(out.contains(l.trim()), "yorum kayboldu: {l}\n{out}");
        }
    }
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tema-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("config.toml")
    }

    #[test]
    fn untouched_file_is_identical() {
        assert_eq!(run(SRC, &[]), SRC);
    }

    #[test]
    fn colors_keep_everything_else() {
        let out = set_colors(SRC, "#a7c080", "#374145").unwrap();
        let want = SRC.replace(
            "active_border = '#000000'   # etkin\n",
            "active_border = \"#a7c080\"   # etkin\ninactive_border = \"#374145\"\n",
        );
        assert_eq!(out, want);
    }

    #[test]
    fn missing_sections_are_created() {
        let out = set_colors("", "#111111", "#222222").unwrap();
        assert_eq!(out, "[colors]\nactive_border = \"#111111\"\ninactive_border = \"#222222\"\n");
        let out = run("[general]\ngaps_in = 1\n# son\n", &[
            Edit::Set { sec: &["input", "touchpad"], key: "tap", val: Val::Bool(false) },
            Edit::EnvPut { old: None, key: "A".into(), val: "1".into() },
            Edit::CmdPut { idx: None, val: "ags-rs".into() },
            Edit::Put { list: "bind", idx: None, fields: bind("SUPER+C", "close", "") },
        ]);
        let d = parse(&out).unwrap();
        assert_eq!(value(section(&d, &["input", "touchpad"]), "tap", &Val::Bool(true)), Val::Bool(false));
        assert_eq!(env(&d), [("A".to_string(), "1".to_string())]);
        assert_eq!(commands(&d), ["ags-rs"]);
        assert!(out.contains("[[bind]]\nkey = \"SUPER+C\"\naction = \"close\"\n"), "{out}");
        assert!(out.contains("# son"), "{out}");
        // Alt bölüm varken üst bölümü eklemek
        let out = run("[input.touchpad]\ntap = true\n", &[Edit::Set { sec: &["input"], key: "kb_layout", val: s("tr") }]);
        assert!(out.contains("[input]\nkb_layout = \"tr\""), "{out}");
    }

    #[test]
    fn bind_add_edit_remove() {
        let out = run(SRC, &[Edit::Put { list: "bind", idx: None, fields: bind("SUPER+T", "exec", "firefox") }]);
        assert_comments(SRC, &out);
        let close = out.find("action = \"close\"").unwrap();
        let new = out.find("SUPER+T").unwrap();
        assert!(close < new && new < out.find("[[rule]]").unwrap(), "{out}");

        // Düzenleme: satır yorumu, sıra ve tanınmayan anahtar durur; varsayılan alan eklenmez
        let out = run(SRC, &[Edit::Put { list: "bind", idx: Some(0), fields: bind("SUPER+Return", "exec", "ghostty") }]);
        assert_eq!(out, SRC.replace("\"SUPER+Q\"", "\"SUPER+Return\""));

        // Silme: üstteki başlık yorumu sonraki girdiye geçer
        let out = run(SRC, &[Edit::Del { list: "bind", idx: 0 }]);
        assert_comments(SRC, &out);
        assert_eq!(entries(&parse(&out).unwrap(), "bind").len(), 1);
        // Hepsi silinince yorumlar sonraki tabloda kalır, sonra yeniden eklenebilir
        let out = run(SRC, &[
            Edit::Del { list: "bind", idx: 1 },
            Edit::Del { list: "bind", idx: 0 },
        ]);
        assert_comments(SRC, &out);
        assert!(!out.contains("[[bind]]"), "{out}");
        let out = run(&out, &[
            Edit::Put { list: "bind", idx: None, fields: bind("SUPER+C", "close", "") },
            Edit::Del { list: "rule", idx: 0 },
        ]);
        assert_comments(SRC, &out);
        assert_eq!(entries(&parse(&out).unwrap(), "bind").len(), 1);
    }

    #[test]
    fn inline_lists_work() {
        let src = "bind = [{ key = \"SUPER+Q\", action = \"exec\", arg = \"a & b\" }]\n";
        let out = run(src, &[
            Edit::Put { list: "bind", idx: None, fields: bind("SUPER+C", "close", "") },
            Edit::Put { list: "bind", idx: Some(0), fields: bind("SUPER+W", "exec", "a & b") },
        ]);
        let d = parse(&out).unwrap();
        let keys: Vec<Val> = entries(&d, "bind").iter().map(|e| value(Some(*e), "key", &s(""))).collect();
        assert_eq!(keys, [s("SUPER+W"), s("SUPER+C")]);
        assert_eq!(entries(&parse(&run(&out, &[Edit::Del { list: "bind", idx: 0 }])).unwrap(), "bind").len(), 1);
    }

    #[test]
    fn env_edits() {
        let out = run(SRC, &[Edit::EnvDel { key: "GEMINI_BACKEND".into() }]);
        assert_comments(SRC, &out);
        let out = run(&out, &[Edit::EnvDel { key: "B".into() }]);
        assert_comments(SRC, &out);
        let out = run(SRC, &[Edit::EnvPut { old: Some("GEMINI_BACKEND".into()), key: "X".into(), val: "y".into() }]);
        assert_comments(SRC, &out);
        assert_eq!(env(&parse(&out).unwrap()), [("B".to_string(), "2".to_string()), ("X".into(), "y".into())]);
        let mut d = parse(SRC).unwrap();
        assert!(Edit::EnvPut { old: None, key: "B".into(), val: "3".into() }.apply(&mut d).is_err());
    }

    #[test]
    fn command_edits() {
        for i in 0..2 {
            let out = run(SRC, &[Edit::CmdDel { idx: i }]);
            assert_comments(SRC, &out);
            assert_eq!(commands(&parse(&out).unwrap()).len(), 1);
        }
        let out = run(SRC, &[Edit::CmdPut { idx: None, val: "nm-applet".into() }, Edit::CmdPut { idx: Some(0), val: "swaybg".into() }]);
        assert_comments(SRC, &out);
        assert!(out.contains("\"swaybg\", # duvar"), "{out}");
        assert!(out.contains("\"ags-rs\", # bar\n  \"nm-applet\",\n]"), "{out}");
        assert!(run("[startup]\ncommands = [\"a\", \"b\"]\n", &[Edit::CmdDel { idx: 0 }]).contains("commands = [\"b\"]"));
    }

    #[test]
    fn malformed_is_reported_and_untouched() {
        let bad = "[general\ngaps_in = 1\n";
        assert!(set_colors(bad, "#111111", "#222222").is_err());
        let p = tmp("bozuk");
        std::fs::write(&p, SRC).unwrap();
        let mut ses = Session::open(SRC).unwrap();
        ses.set(&["general"], "gaps_in", Val::Int(5), &Val::Int(1)).unwrap();
        std::fs::write(&p, bad).unwrap(); // sayfa açıkken bozulmuş
        assert!(ses.save(&p).is_err());
        assert!(ses.dirty());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), bad);
        // Bölüm beklenen türde değilse de hata
        assert!(set_colors("colors = 3\n", "#111111", "#222222").is_err());
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn save_merges_with_disk() {
        let p = tmp("birlesim");
        std::fs::write(&p, SRC).unwrap();
        let mut ses = Session::open(SRC).unwrap();
        ses.set(&["general"], "gaps_in", Val::Int(5), &Val::Int(1)).unwrap();
        ses.push(Edit::Del { list: "bind", idx: 1 }).unwrap();
        // Bu sırada "Uygula" renkleri yazıyor
        std::fs::write(&p, set_colors(SRC, "#aaaaaa", "#bbbbbb").unwrap()).unwrap();
        assert!(ses.save(&p).unwrap());
        let out = std::fs::read_to_string(&p).unwrap();
        assert!(out.contains("gaps_in = 5      # iç boşluk") && out.contains("#aaaaaa"), "{out}");
        assert!(!ses.dirty() && ses.base == out);
        assert!(p.with_file_name("config.toml.tema-bak").exists());
        // Aynı liste diskte de değişmişse yazma
        ses.push(Edit::Del { list: "bind", idx: 0 }).unwrap();
        let other = out.replace("ghostty", "foot");
        std::fs::write(&p, &other).unwrap();
        assert!(ses.save(&p).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), other);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn border_toggle() {
        const DEF: Val = Val::Int(1);
        let src = "[general]\nborder_size = 3 # kalınlık\n";
        let mut ses = Session::open(src).unwrap();
        let mut set = |w: i64| {
            ses.set(&["general"], "border_size", Val::Int(w), &DEF).unwrap();
            (ses.doc.to_string(), ses.dirty())
        };
        let mut b = BorderToggle::default();
        assert!(b.seen(3));
        // Kapat: yalnızca değer 0 olur; aç: önceki kalınlık döner ve değişiklik kalmaz
        assert_eq!(b.width(false, 3), 0);
        assert_eq!(set(0), (src.replace('3', "0"), true));
        assert!(!b.seen(0));
        assert_eq!(b.width(true, 0), 3);
        assert_eq!(set(3), (src.into(), false));
        // Kalınlık satırından gelen değer hatırlanır; açıkken "aç" onu ezmez
        assert!(b.seen(5));
        assert_eq!(b.width(true, 5), 5);
        assert!(!b.seen(0));
        assert_eq!(b.width(true, 0), 5);
        // Dosya zaten 0 ise hatırlanan yok: 1
        let mut b = BorderToggle::default();
        assert!(!b.seen(0));
        assert_eq!(b.width(true, 0), 1);
    }

    #[test]
    fn set_back_is_not_a_change() {
        let mut ses = Session::open(SRC).unwrap();
        ses.set(&["general"], "gaps_in", Val::Int(5), &Val::Int(1)).unwrap();
        assert!(ses.dirty());
        ses.set(&["general"], "gaps_in", Val::Int(1), &Val::Int(1)).unwrap();
        assert!(!ses.dirty() && ses.doc.to_string() == SRC);
        ses.set(&["cursor"], "size", Val::Int(24), &Val::Int(24)).unwrap(); // dosyada yok, varsayılan
        assert!(!ses.dirty());
    }

    #[test]
    fn create_from_minimal_and_example() {
        let p = tmp("olustur");
        create(&p, None).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), MINIMAL);
        assert!(create(&p, None).is_err());
        assert_eq!(entries(&parse(MINIMAL).unwrap(), "bind").len(), 11);
        let ex = p.with_file_name("ornek.toml");
        std::fs::write(&ex, SRC).unwrap();
        std::fs::remove_file(&p).unwrap();
        create(&p, Some(&ex)).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), SRC);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    #[test]
    fn key_syntax() {
        assert_eq!(combo(true, false, false, false, Some("q"), 24), "SUPER+Q");
        assert_eq!(combo(true, true, true, true, Some("Return"), 36), "SUPER+SHIFT+CTRL+ALT+Return");
        // Türkçe düzen
        assert_eq!(combo(true, false, false, false, Some("i"), 48), "SUPER+i");
        assert_eq!(combo(true, true, false, false, Some("idotless"), 31), "SUPER+SHIFT+idotless");
        assert_eq!(combo(false, false, false, false, Some("gbreve"), 34), "gbreve");
        assert_eq!(combo(true, false, false, false, None, 202), "SUPER+code:202");
        let known = |k: &str| ["Q", "i", "plus"].contains(&k);
        for ok in ["SUPER+Q", "super + shift + i", "Q", "SUPER+mouse:272", "code:31", "SUPER+wheel_up", "CTRL+plus"] {
            assert_eq!(key_problem(ok, known), None, "{ok}");
        }
        for bad in ["", "SUPER+", "SUPER++", "HYPER+Q", "SUPER+yok", "code:x"] {
            assert!(key_problem(bad, known).is_some(), "{bad}");
        }
    }

    #[test]
    fn action_args() {
        for (a, v) in [("exec", "a b"), ("focus", "left"), ("workspace", "10"), ("workspace", "e+1"), ("movetoworkspace", "-1"), ("togglespecial", "")] {
            assert!(valid_arg(a, v), "{a} {v}");
        }
        for (a, v) in [("exec", ""), ("focus", "l"), ("workspace", ""), ("workspace", "0"), ("movetoworkspace", "e1")] {
            assert!(!valid_arg(a, v), "{a} {v}");
        }
        let d = parse("arg = 3\n").unwrap();
        assert_eq!(value(Some(d.as_table()), "arg", &s("")), s("3"));
    }

    #[test]
    fn snap_round_trips() {
        for i in 1000..=10_000 {
            let v: f64 = format!("0.{i:04}").parse().unwrap();
            let v = if i == 10_000 { 1.0 } else { v };
            assert_eq!(snap(v * 100.0 / 100.0, 0.0, 10_000.0), v);
        }
        // Ekranda 66,67 görünen 0.666666 dokunulmadan kalır; gerçek değişiklik yazılır
        assert_eq!(snap(0.6667, 0.666666, 10_000.0), 0.666666);
        assert_eq!(snap(0.6767, 0.666666, 10_000.0), 0.6767);
        assert_eq!(snap(1.33, 1.3333, 100.0), 1.3333);
        assert_eq!(snap(1.12, 1.125, 100.0), 1.125);
    }

    #[test]
    fn percent_lists() {
        let old = [0.5, 0.666666, 1.0];
        assert_eq!(percents(&old), "50 66.67 100");
        assert_eq!(parse_percents("50 66.67 100", &old, 0.1, 1.0).unwrap(), old);
        assert_eq!(parse_percents("33.33, 66.67; 80", &old, 0.1, 1.0).unwrap(), [0.3333, 0.666666, 0.8]);
        assert_eq!(parse_percents("50 66,67, 100", &old, 0.1, 1.0).unwrap(), old);
        for bad in ["", "  ", "5", "101", "50 x", "50,100", "50,66,100", "50,6,7", "nan", "inf"] {
            assert_eq!(parse_percents(bad, &old, 0.1, 1.0), None, "{bad}");
        }
        let src = "[scroll]\nwidths = [0.5, 1] # sırayla\n";
        let mut ses = Session::open(src).unwrap();
        let def = Val::Nums(vec![0.5]);
        assert_eq!(value(section(&ses.doc, &["scroll"]), "widths", &def), Val::Nums(vec![0.5, 1.0]));
        ses.set(&["scroll"], "widths", Val::Nums(vec![0.4, 1.0]), &def).unwrap();
        assert_eq!(ses.doc.to_string(), "[scroll]\nwidths = [0.4, 1.0] # sırayla\n");
        assert!(unreadable(section(&parse("w = [1, \"x\"]").unwrap(), &[]), "w", &def).is_some());
    }

    #[test]
    fn unknown_values_are_shown_and_kept() {
        let src = "[general]\nlayout = \"spiral\"\ngaps_in = \"x\"\n[scroll]\ncolumn_width = nan # bozuk\n";
        let mut ses = Session::open(src).unwrap();
        let (general, scr) = (section(&ses.doc, &["general"]), section(&ses.doc, &["scroll"]));
        assert_eq!(value(general, "layout", &s("dwindle")), s("spiral"));
        assert_eq!(unreadable(general, "layout", &s("dwindle")), None);
        assert_eq!(unreadable(general, "gaps_in", &Val::Int(1)).as_deref(), Some("\"x\""));
        assert!(unreadable(scr, "column_width", &Val::Num(0.6667)).is_some());
        assert_eq!(unreadable(general, "yok", &Val::Int(1)), None);
        ses.set(&["general"], "gaps_out", Val::Int(3), &Val::Int(10)).unwrap();
        assert_eq!(ses.doc.to_string(), src.replace("[scroll]", "gaps_out = 3\n[scroll]"));
    }

    #[test]
    fn output_values() {
        assert!(valid_mode("preferred") && valid_mode("1920x1200@144") && valid_mode("2560x1440@59.94") && valid_mode("800x600"));
        assert!(!valid_mode("") && !valid_mode("1920") && !valid_mode("1920x1200@"));
        assert!(valid_position("auto") && valid_position("-1920x0") && !valid_position("0,0"));
    }
}
