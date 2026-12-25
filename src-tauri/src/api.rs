use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value as V};
pub type Res<T> = Result<T, String>;
pub(crate) fn origin(host: &str) -> Res<String> {
    let u = url::Url::parse(host).map_err(|_| "Geçersiz sunucu")?;
    if u.scheme() != "https"
        || u.path() != "/"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("Yalnızca HTTPS sunucu kökü kullanın".into());
    }
    Ok(u.origin().ascii_serialization())
}
async fn read(r: RequestBuilder) -> Res<V> {
    let r = r
        .send()
        .await
        .map_err(|_| "Sunucuya bağlanılamadı. Ağı ve sertifikayı kontrol edin.")?;
    if !r.status().is_success() {
        return Err(format!(
            "HTTP {} · Hesap ve erişim izinlerini kontrol edin.",
            r.status()
        ));
    }
    let data = r.bytes().await.map_err(|_| INCOMPLETE)?;
    serde_json::from_slice(&data).map_err(|e| {
        if e.is_eof() {
            INCOMPLETE.into()
        } else {
            "Sunucu JSON yerine beklenmeyen bir içerik döndürdü.".into()
        }
    })
}
const INCOMPLETE: &str = "Yanıt tamamlanmadan bağlantı kesildi. Yeniden deneyin.";

fn discussion_page(offset: usize, size: usize) -> String {
    format!("per_page={size}&page={}", offset / size + 1)
}
fn entry(host: &str, user: &str) -> Res<keyring::Entry> {
    keyring::Entry::new("dev.agentmr.desktop", &format!("{host}|{user}")).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn forget(host: String, user: String) -> Res<()> {
    entry(&origin(&host)?, &user)?
        .delete_credential()
        .map_err(|e| e.to_string())
}
fn field(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn adf(v: &V) -> String {
    if let Some(t) = v.as_str() {
        return t.to_string();
    }
    if let Some(t) = v["text"].as_str() {
        return t.to_string();
    }
    v["content"]
        .as_array()
        .into_iter()
        .flatten()
        .map(adf)
        .collect::<Vec<_>>()
        .join(" ")
}
fn segment(v: &str) -> Res<&str> {
    if v.is_empty()
        || v == "."
        || v == ".."
        || !v
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
    {
        return Err("Geçersiz kimlik".into());
    }
    Ok(v)
}
fn array(v: &V) -> Res<&Vec<V>> {
    v.as_array().ok_or("Beklenmeyen yanıt".into())
}
const REVIEWS: &str = r#"query($owner:String!,$repo:String!,$id:Int!,$after:String){repository(owner:$owner,name:$repo){pullRequest(number:$id){headRefOid headRefName reviewThreads(first:50,after:$after){pageInfo{hasNextPage endCursor} nodes{id isResolved isOutdated path line comments(first:100){nodes{author{login} body}}}}}}}"#;
#[tauri::command]
pub async fn request(
    host: String,
    user: String,
    token: String,
    op: String,
    repo: String,
    id: u64,
    key: String,
    mesai: Option<bool>,
) -> Res<V> {
    let base = origin(&host)?;
    let vault = entry(&base, &user)?;
    let linked = mesai.unwrap_or(false);
    let secret = if linked {
        crate::desktop::linked_secret(&base, &user, &op)?
    } else if token.is_empty() {
        vault.get_password().map_err(|_| "Kayıtlı token yok")?
    } else {
        token.clone()
    };
    let c = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(25))
        .user_agent("AgentMR")
        .build()
        .map_err(|e| e.to_string())?;
    let gh = base == "https://github.com";
    let mut out = vec![];
    if op == "jira" {
        if !base.ends_with(".atlassian.net") {
            return Err("Jira Cloud adresi gerekli".into());
        }
        let card = read(
            c.get(format!(
                "{base}/rest/api/3/issue/{}?fields=summary,description",
                segment(&key)?
            ))
            .basic_auth(user, Some(secret)),
        )
        .await?;
        return Ok(json!(format!(
            "{}\n{}",
            field(&card["fields"]["summary"]),
            adf(&card["fields"]["description"])
        )));
    }
    if gh {
        let get = |p: &str| {
            c.get(format!("https://api.github.com/{p}"))
                .bearer_auth(&secret)
        };
        if op == "list" {
            let me = read(get("user")).await?;
            for page in 1..=10 {
                let r = read(
                    get(&format!("search/issues?per_page=100&page={page}"))
                        .query(&[("q", format!("is:pr is:open author:{}", field(&me["login"])))]),
                )
                .await?;
                let items = array(&r["items"])?;
                for x in items {
                    out.push(json!({"id":x["number"],"title":x["title"],"repo":field(&x["repository_url"]).trim_start_matches("https://api.github.com/repos/"),"updated":x["updated_at"],"source":"GitHub"}))
                }
                if items.len() < 100 {
                    break;
                }
            }
        } else {
            let (owner, name) = repo.split_once('/').ok_or("Depo belirtilmedi")?;
            segment(owner)?;
            segment(name)?;
            let mut after = V::Null;
            let mut sha = String::new();
            for _ in 0..20 {
                let r=read(c.post("https://api.github.com/graphql").bearer_auth(&secret).json(&json!({"query":REVIEWS,"variables":{"owner":owner,"repo":name,"id":id,"after":after}}))).await?;
                let pr = &r["data"]["repository"]["pullRequest"];
                if !r["errors"].is_null() || pr.is_null() {
                    return Err("GitHub inceleme yetkisini kontrol edin".into());
                }
                sha = field(&pr["headRefOid"]).into();
                let t = &pr["reviewThreads"];
                for x in array(&t["nodes"])? {
                    let msgs = array(&x["comments"]["nodes"])?;
                    let text = msgs
                        .iter()
                        .map(|v| {
                            format!("{} · {}", field(&v["author"]["login"]), field(&v["body"]))
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    out.push(json!({"author":msgs.first().map(|m|&m["author"]["login"]),"body":text,"path":x["path"],"line":x["line"],"resolved":x["isResolved"],"outdated":x["isOutdated"],"sha":sha,"branch":pr["headRefName"]}))
                }
                if t["pageInfo"]["hasNextPage"] != true {
                    break;
                }
                after = t["pageInfo"]["endCursor"].clone();
            }
            for page in 1..=20 {
                let r = read(get(&format!(
                    "repos/{repo}/issues/{id}/comments?per_page=100&page={page}"
                )))
                .await?;
                for m in array(&r)? {
                    out.push(json!({"author":m["user"]["login"],"body":m["body"],"sha":sha}))
                }
                if array(&r)?.len() < 100 {
                    break;
                }
            }
        }
    } else {
        let get = |p: &str| {
            c.get(format!("{base}/api/v4/{p}"))
                .header("PRIVATE-TOKEN", &secret)
        };
        if op == "list" {
            for page in 1..=50 {
                let r = read(get(&format!(
                    "merge_requests?scope=created_by_me&state=opened&per_page=100&page={page}"
                )))
                .await?;
                for x in array(&r)? {
                    let path = field(&x["web_url"])
                        .split("/-/merge_requests/")
                        .next()
                        .unwrap_or("")
                        .trim_start_matches(base.as_str())
                        .trim_start_matches('/');
                    out.push(json!({"id":x["iid"],"title":x["title"],"repo":path,"branch":x["source_branch"],"updated":x["updated_at"],"source":"GitLab"}))
                }
                if array(&r)?.len() < 100 {
                    break;
                }
            }
        } else {
            for part in repo.split('/') {
                segment(part)?;
            }
            let path = format!("projects/{}/merge_requests/{id}", repo.replace('/', "%2F"));
            let mr = read(get(&path)).await?;
            let mut offset = 0;
            let mut size = 20;
            loop {
                let query = discussion_page(offset, size);
                let r = match read(get(&format!("{path}/discussions?{query}"))).await {
                    Err(e) if e == INCOMPLETE && size > 1 => {
                        // Keep the same absolute offset even after a partially received page.
                        size = if size == 20 { 5 } else { 1 };
                        continue;
                    }
                    result => result?,
                };
                for t in array(&r)? {
                    let notes = array(&t["notes"])?
                        .iter()
                        .filter(|n| n["system"] != true)
                        .collect::<Vec<_>>();
                    if let Some(n) = notes.first() {
                        let text = notes
                            .iter()
                            .map(|v| {
                                format!(
                                    "{} · {}",
                                    field(&v["author"]["username"]),
                                    field(&v["body"])
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        let pos = &n["position"];
                        out.push(json!({"author":n["author"]["username"],"body":text,"path":pos["new_path"],"line":pos["new_line"],"resolved":n["resolved"],"branch":mr["source_branch"],"sha":mr["sha"],"outdated":!pos["head_sha"].is_null()&&pos["head_sha"]!=mr["sha"]}))
                    }
                }
                let count = array(&r)?.len();
                if count < size {
                    break;
                }
                offset += count;
                if offset > 2000 {
                    return Err("MR 2000 tartışma sınırını aşıyor.".into());
                }
            }
        }
    }
    if !linked && !token.is_empty() && op == "list" {
        vault.set_password(&secret).map_err(|e| e.to_string())?
    }
    Ok(V::Array(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smaller_pages_resume_after_all_discussions_including_system_notes() {
        assert_eq!(discussion_page(20, 20), "per_page=20&page=2");
        assert_eq!(discussion_page(20, 5), "per_page=5&page=5");
        assert_eq!(discussion_page(25, 1), "per_page=1&page=26");
    }
    #[test]
    fn confines_secrets() {
        assert!(origin("http://example.com").is_err());
        assert!(origin("https://x@github.com").is_err());
        assert!(segment("../").is_err());
        assert_eq!(origin("https://github.com/").unwrap(), "https://github.com")
    }
    #[test]
    fn jira_text() {
        assert_eq!(
            adf(&json!({"content":[{"content":[{"text":"ödeme"}]}]})),
            "ödeme"
        )
    }
}
