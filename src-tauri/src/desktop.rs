use crate::api::{origin, Res};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, time::Duration};
use tauri_plugin_updater::UpdaterExt;

fn local() -> Res<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("Windows kullanıcı klasörü bulunamadı".into())
}
#[tauri::command]
pub fn open_mesai() -> Res<()> {
    let root = local()?.join("MesAI");
    std::process::Command::new(root.join("mesai.exe"))
        .current_dir(root)
        .spawn()
        .map(|_| ())
        .map_err(|_| "MesAI kurulu değil veya başlatılamadı.".into())
}

#[derive(Deserialize)]
struct Share {
    purpose: String,
    accounts: Vec<Linked>,
}
#[derive(Deserialize)]
struct Linked {
    service: String,
    host: String,
    user: String,
    token: String,
}
impl Linked {
    fn matches(&self, host: &str, user: &str, op: &str) -> bool {
        self.host == host
            && self.user == user
            && matches!(
                (self.service.as_str(), op),
                ("jira", "jira")
                    | (
                        "gitlab",
                        "list" | "threads" | "group" | "head" | "diff" | "evidence" | "post_review"
                    )
            )
    }
    fn public(&self) -> Value {
        json!({"host":self.host,"user":self.user,"service":self.service,"mesai":true})
    }
}
fn decode_share(bytes: &[u8]) -> Res<Vec<Linked>> {
    let share: Share =
        serde_json::from_slice(bytes).map_err(|_| "MesAI paylaşım kaydı geçersiz")?;
    if share.purpose != "mesai-agentmr-v1" {
        return Err("Paylaşım sürümü desteklenmiyor".into());
    }
    Ok(share
        .accounts
        .into_iter()
        .filter(|a| {
            !a.token.is_empty()
                && !a.user.is_empty()
                && origin(&a.host).as_ref() == Ok(&a.host)
                && match a.service.as_str() {
                    "jira" => a.host.ends_with(".atlassian.net"),
                    "gitlab" => a.host != "https://github.com",
                    _ => false,
                }
        })
        .collect())
}

#[cfg(windows)]
fn read_share() -> Res<Vec<Linked>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let file = local()?.join("dev.agentmr.desktop").join("mesai-v1.bin");
    let data = match std::fs::read(file) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(_) => return Err("MesAI paylaşımı okunamadı".into()),
    };
    if data.len() > 65536 {
        return Err("Geçersiz paylaşım boyutu".into());
    }
    let mut encrypted = STANDARD.decode(data).map_err(|_| "Paylaşım verisi bozuk")?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: encrypted.len() as u32,
        pbData: encrypted.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates output with LocalAlloc. Parse owned strings before releasing that buffer.
    unsafe {
        if CryptUnprotectData(
            &input,
            null_mut(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        ) == 0
            || output.pbData.is_null()
        {
            return Err("MesAI paylaşımını aynı Windows hesabından yeniden açın".into());
        }
        let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let parsed = decode_share(bytes);
        bytes.fill(0);
        LocalFree(output.pbData.cast());
        parsed
    }
}
#[cfg(not(windows))]
fn read_share() -> Res<Vec<Linked>> {
    Ok(vec![])
}
#[tauri::command]
pub fn mesai_accounts() -> Res<Vec<Value>> {
    Ok(read_share()?.iter().map(Linked::public).collect())
}
pub fn linked_secret(host: &str, user: &str, op: &str) -> Res<String> {
    read_share()?
        .into_iter()
        .find(|a| a.matches(host, user, op))
        .map(|a| a.token)
        .ok_or("MesAI bağlantısı artık geçerli değil. Ayarlardan yenileyin.".into())
}

fn winget_id(agent: &str) -> Res<&'static str> {
    match agent {
        "codex" => Ok("OpenAI.Codex"),
        "claude" => Ok("Anthropic.ClaudeCode"),
        "agy" => Ok("Google.AntigravityCLI"),
        _ => Err("Bilinmeyen CLI".into()),
    }
}
pub fn executable(agent: &str) -> PathBuf {
    if let Ok(root) = local() {
        let mut paths = vec![
            root.join("Microsoft/WinGet/Links"),
            root.join("agy/bin"),
            root.join("Programs/claude"),
        ];
        if let Some(home) = std::env::var_os("USERPROFILE") {
            paths.push(PathBuf::from(home).join(".local/bin"))
        }
        for p in paths {
            let exe = p.join(format!("{agent}.exe"));
            if exe.is_file() {
                return exe;
            }
        }
    }
    PathBuf::from(agent)
}
#[tauri::command]
pub async fn install_cli(agent: String) -> Res<()> {
    let package = winget_id(&agent)?;
    let winget = local()?.join("Microsoft/WindowsApps/winget.exe");
    let mut cmd = tokio::process::Command::new(winget);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let run = cmd
        .kill_on_drop(true)
        .args([
            "install",
            "--exact",
            "--id",
            package,
            "--source",
            "winget",
            "--disable-interactivity",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ])
        .output();
    let result = tokio::time::timeout(Duration::from_secs(600), run)
        .await
        .map_err(|_| "Kurulum zaman aşımı. Yeniden tarayın.")?
        .map_err(|_| "WinGet bulunamadı. Microsoft App Installer gerekli.")?;
    if !result.status.success() {
        return Err(format!(
            "WinGet kurulumu tamamlanamadı ({:?}). Ağ ve yönetici izinlerini kontrol edin.",
            result.status.code()
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn update(app: tauri::AppHandle, install: Option<String>) -> Res<Option<String>> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;
    let Some(new) = updater.check().await.map_err(|_| {
        "GitHub güncelleme bildirimi alınamadı. Ağı ve sürüm yayınını kontrol edin."
    })?
    else {
        return Ok(None);
    };
    if let Some(expected) = install {
        if expected != new.version {
            return Err("Sürüm değişti. Yeniden kontrol edin.".into());
        }
        if !new
            .download_url
            .as_str()
            .starts_with("https://github.com/rifkikesepara/agent-mr/releases/download/")
        {
            return Err("Yayın kaynağı reddedildi".into());
        }
        new.download_and_install(|_, _| {}, || {})
            .await
            .map_err(|_| "Güncelleme indirilemedi, imzası geçersiz veya kurulum başlatılamadı.")?;
        app.restart()
    }
    Ok(Some(new.version))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_packages() {
        assert_eq!(winget_id("agy").unwrap(), "Google.AntigravityCLI");
        assert!(winget_id("other").is_err());
    }
    #[test]
    fn scoped_share() {
        let v = json!({"purpose":"mesai-agentmr-v1","accounts":[{"service":"gitlab","host":"https://example.org","token":"secret-test","user":"work"},{"service":"jira","host":"https://org.atlassian.net","token":"jira-test","user":"j"},{"service":"openai","host":"https://example.org","token":"ignore","user":"a"}]});
        let a = decode_share(v.to_string().as_bytes()).unwrap();
        assert_eq!(a.len(), 2);
        assert!(a[0].matches("https://example.org", "work", "list"));
        assert!(!a[0].matches("https://example.org", "work", "jira"));
        assert!(!a[1].matches("https://other.atlassian.net", "j", "jira"));
        assert!(!a[0].public().to_string().contains("secret-test"));
        assert!(decode_share(br#"{"purpose":"other","accounts":[]}"#).is_err());
    }
}
