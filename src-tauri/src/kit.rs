use crate::api::Res;
use serde::Serialize;
use std::{fs, path::Path};

#[derive(Serialize)]
pub struct Doc {
    kind: String,
    name: String,
    text: String,
}

fn normal(p: &Path) -> bool {
    let Ok(m) = fs::symlink_metadata(p) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !m.file_type().is_symlink()
}

#[tauri::command]
pub fn scan_kit(root: String) -> Res<Vec<Doc>> {
    let dir = Path::new(&root);
    if !dir.is_absolute() || !dir.is_dir() {
        return Err("Yerel kit klasörünün tam yolunu girin.".into());
    }
    let base = if dir.ends_with(".claude") {
        dir.to_owned()
    } else {
        dir.join(".claude")
    };
    if !normal(&base) {
        return Err("Kit içinde .claude klasörü bulunamadı veya bağlantı içeriyor.".into());
    }
    let mut docs = Vec::new();
    let mut bytes = 0;
    for kind in ["rules", "skills", "workflows", "agents"] {
        let folder = base.join(kind);
        if !normal(&folder) {
            continue;
        }
        for entry in fs::read_dir(folder).map_err(|_| "Kit dizini okunamadı.")? {
            let p = entry.map_err(|_| "Kit girdisi okunamadı.")?.path();
            if !normal(&p) {
                continue;
            }
            let (file, name) = if kind == "skills" && p.is_dir() {
                (p.join("SKILL.md"), p.file_name())
            } else if p.extension().is_some_and(|e| e == "md") {
                (p.clone(), p.file_stem())
            } else {
                continue;
            };
            if !normal(&file) || !file.is_file() {
                continue;
            }
            bytes += file.metadata().map_err(|_| "Kit dosyası okunamadı.")?.len();
            if bytes > 8 * 1024 * 1024 || docs.len() >= 512 {
                return Err("Kit sınırı 512 belge ve 8 MB.".into());
            }
            let text =
                fs::read_to_string(file).map_err(|_| "Kit belgesi UTF-8 olarak okunamadı.")?;
            docs.push(Doc {
                kind: kind.into(),
                name: name.unwrap().to_string_lossy().into(),
                text,
            });
        }
    }
    if docs.is_empty() {
        return Err("Kural, skill, workflow veya ajan belgesi bulunamadı.".into());
    }
    docs.sort_by(|a, b| (&a.kind, &a.name).cmp(&(&b.kind, &b.name)));
    Ok(docs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_kit_markdown() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().join(".claude");
        for f in [
            "rules/x.md",
            "skills/y/SKILL.md",
            "workflows/z.md",
            "agents/a.md",
            "settings.json",
            "skills/y/script.js",
            "rules/.env",
            "skills/y/README.md",
        ] {
            let p = base.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, "demo").unwrap();
        }
        for path in [d.path(), base.as_path()] {
            assert_eq!(scan_kit(path.to_str().unwrap().into()).unwrap().len(), 4);
        }
    }
}
