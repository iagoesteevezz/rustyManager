//! What the user chose, in `settings.json`. Unknown fields are kept, and a damaged file is set aside.
use crate::{lang::Lang, ui::{Material, theme::Mode}};
use serde_json::{Value, json};
use std::{fs, io, path::{Path, PathBuf}};

const THEMES: [(&str, Mode); 3] = [("system", Mode::System), ("light", Mode::Light), ("dark", Mode::Dark)];
const MATERIALS: [(&str, Material); 4] = [("mica", Material::Mica), ("mica_alt", Material::MicaAlt), ("acrylic", Material::Acrylic), ("solid", Material::Solid)];
const LANGS: [(&str, Lang); 10] = [("system", Lang::System), ("en", Lang::English), ("es", Lang::Spanish), ("fr", Lang::French), ("de", Lang::German), ("it", Lang::Italian), ("pt", Lang::Portuguese), ("ja", Lang::Japanese), ("zh", Lang::Chinese), ("uk", Lang::Ukrainian)];
/// Days a temporary file must have been left alone.
pub const AGES: [u32; 3] = [1, 7, 30];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub theme: Mode,
    pub material: Material,
    pub lang: Lang,
    pub temp_days: u32,
    /// What the user switched on or off, by `FLAGS`.
    pub flags: [bool; FLAGS.len()],
    /// Name and address of the user's own links in Tools.
    pub links: Vec<(String, String)>,
    /// When Health check was last used, in seconds since 1970; 0 is never.
    pub checked: u64,
}

/// Name in the file and default. What works by itself is off until the user asks for it, except telling of new versions.
/// 0.2.0 wrote `check_updates` as off for everyone, so that name no longer says what the user chose.
const FLAGS: [(&str, bool); 10] = [
    ("smart_boost", false), ("usage", false), ("block_popups", false), ("toolbar", false),
    ("remind_documents", false), ("remind_leftovers", false), ("boost_explained", false), ("select_toolbar", false), ("capture_key", false), ("tell_updates", true),
];

/// Places in `Settings::flags`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    /// Boost by itself with much memory in use or 1 GB of temporary files.
    SmartBoost,
    /// Count how long each app is used.
    Usage,
    BlockPopups,
    /// The bar over the desktop.
    Toolbar,
    /// Tell when a document finishes downloading.
    RemindDocuments,
    /// Tell when an uninstalled app leaves things behind.
    RemindLeftovers,
    /// The user knows what Boost does.
    BoostExplained,
    /// Offer tools next to a text just selected.
    SelectToolbar,
    /// Ctrl + Alt + C takes a part of the screen from anywhere.
    CaptureKey,
    /// Ask GitHub for a new version once a day.
    CheckUpdates,
}

impl Settings {
    pub fn on(&self, f: Flag) -> bool {
        self.flags[f as usize]
    }
    pub fn turn(&mut self, f: Flag, on: bool) {
        self.flags[f as usize] = on;
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self { theme: Mode::System, material: Material::Mica, lang: Lang::English, temp_days: 1, flags: FLAGS.map(|f| f.1), links: vec![], checked: 0 }
    }
}

fn word<T: PartialEq + Copy>(table: &[(&'static str, T)], v: T) -> &'static str {
    table.iter().find(|t| t.1 == v).map_or(table[0].0, |t| t.0)
}

impl Settings {
    fn from_json(v: &Value) -> Self {
        fn pick<T: Copy>(table: &[(&str, T)], v: &Value, default: T) -> T {
            table.iter().find(|t| v.as_str() == Some(t.0)).map_or(default, |t| t.1)
        }
        let number = |v: &Value, among: &[u32], default| v.as_u64().and_then(|n| among.iter().copied().find(|a| *a as u64 == n)).unwrap_or(default);
        let d = Self::default();
        Self {
            theme: pick(&THEMES, &v["theme"], d.theme),
            material: pick(&MATERIALS, &v["material"], d.material),
            lang: pick(&LANGS, &v["language"], d.lang),
            temp_days: number(&v["temp_days"], &AGES, d.temp_days),
            flags: FLAGS.map(|(name, on)| v[name].as_bool().unwrap_or(on)),
            links: v["links"].as_array().into_iter().flatten().filter_map(|l| Some((l["name"].as_str()?.into(), l["url"].as_str()?.into()))).collect(),
            checked: v["last_check"].as_u64().unwrap_or(0),
        }
    }

    pub fn load(dir: &Path) -> Self {
        read(&path(dir)).map(|v| Self::from_json(&v)).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let path = path(dir);
        let mut v = match read(&path) {
            Ok(v) if v.is_object() => v,
            Err(e) if !matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData) => return Err(e),
            Err(e) if e.kind() == io::ErrorKind::NotFound => json!({}),
            _ => {
                fs::rename(&path, path.with_extension("json.bad"))?;
                json!({})
            }
        };
        v["theme"] = json!(word(&THEMES, self.theme));
        v["material"] = json!(word(&MATERIALS, self.material));
        v["language"] = json!(word(&LANGS, self.lang));
        v["temp_days"] = json!(self.temp_days);
        for ((name, _), on) in FLAGS.iter().zip(self.flags) {
            v[name] = json!(on);
        }
        v["links"] = self.links.iter().map(|(name, url)| json!({"name": name, "url": url})).collect();
        v["last_check"] = json!(self.checked);
        // Written apart and then renamed, so a crash never leaves half a file.
        fs::create_dir_all(dir)?;
        let new = path.with_extension("json.new");
        fs::write(&new, format!("{v:#}"))?;
        fs::rename(&new, &path)
    }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

fn read(path: &Path) -> io::Result<Value> {
    let text = String::from_utf8(fs::read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_and_the_rest_is_kept() {
        let dir = crate::sys::test_dir("settings");
        assert_eq!(Settings::load(&dir), Settings::default(), "no file yet");
        fs::write(path(&dir), r#"{"future": 1, "theme": "purple", "temp_days": 900}"#).unwrap();
        assert_eq!(Settings::load(&dir), Settings::default(), "nonsense is ignored");
        let mut new = Settings { theme: Mode::Dark, material: Material::Acrylic, lang: Lang::Spanish, temp_days: 30, links: vec![("A".into(), "https://example.com".into())], ..Default::default() };
        new.turn(Flag::Toolbar, true);
        new.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), new);
        assert_eq!(read(&path(&dir)).unwrap()["future"], 1);
        for (file, told) in [(r#"{"check_updates": false}"#, true), (r#"{"tell_updates": false}"#, false)] {
            fs::write(path(&dir), file).unwrap();
            assert_eq!(Settings::load(&dir).on(Flag::CheckUpdates), told, "{file}");
        }
        fs::write(path(&dir), "{\"half").unwrap();
        new.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), new);
        assert_eq!(fs::read_to_string(path(&dir).with_extension("json.bad")).unwrap(), "{\"half");
        fs::remove_dir_all(dir).unwrap();
    }
}
