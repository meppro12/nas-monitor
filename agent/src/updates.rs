//! Which updates exist: TrueNAS, its apps, and the image of every container (the digest in the registry against the one here).
use crate::util::*;
use crate::{cache, re, server};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const ACCEPT: &str = "Accept: application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json, application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json";

#[derive(Debug, PartialEq)]
pub struct Image { pub host: String, pub repo: String, pub tag: String }
/// "lscr.io/linuxserver/bazarr:latest" -> its registry, repository and tag. None: pinned to a digest, or an image id.
pub fn parse_image(s: &str) -> Option<Image> {
    if s.contains('@') || s.starts_with("sha256:") || s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/:".contains(&b)) { return None; }
    let (first, rest) = s.split_once('/').unwrap_or(("", s));
    let (host, path) = if first.contains('.') || first.contains(':') || first == "localhost" { (first, rest) } else { ("docker.io", s) };
    let (repo, tag) = path.rsplit_once(':').unwrap_or((path, "latest"));
    if repo.is_empty() || tag.is_empty() || tag.contains('/') { return None; }
    let hub = host == "docker.io" || host == "index.docker.io";
    Some(Image { host: if hub { "registry-1.docker.io".into() } else { host.into() }, repo: if hub && !repo.contains('/') { format!("library/{repo}") } else { repo.into() }, tag: tag.into() })
}
/// No answer, no name, no connection: once more after a pause, 3 times in all.
fn net(c: &[&str]) -> Out {
    let mut r = run(c, 25);
    for _ in 0..2 {
        if ![6, 7, 28, 35].contains(&r.code) { break; }
        std::thread::sleep(std::time::Duration::from_secs(5));
        r = run(c, 25);
    }
    r
}
fn head(url: &str, auth: Option<&str>) -> Result<String, String> {
    let mut c = vec!["curl", "-sSI", "-m", "20", "--proto", "=https", "-H", ACCEPT];
    if let Some(a) = auth { c.extend(["-H", a]); }
    c.push(url);
    let r = net(&c);
    if r.ok() { Ok(r.out) } else { Err(r.said(160)) }
}
fn header(t: &str, name: &str) -> Option<String> {
    t.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string())
}
/// The address of the free token of a public registry, from its answer.
pub fn token_url(www: &str) -> Option<String> {
    let g = |k: &str| cap(match k { "realm" => re!(r#"realm="(https://[^"\s]+)""#), "service" => re!(r#"service="([^"]*)""#), _ => re!(r#"scope="([^"]*)""#) }, www, 1);
    let enc = |s: String| s.replace(' ', "%20").replace('&', "%26");
    Some(format!("{}?service={}&scope={}", g("realm")?, enc(g("service").unwrap_or_default()), enc(g("scope").unwrap_or_default())))
}
fn remote_digest(i: &Image) -> Result<String, String> {
    let url = format!("https://{}/v2/{}/manifests/{}", i.host, i.repo, i.tag);
    let mut a = head(&url, None)?;
    if a.lines().next().unwrap_or("").contains(" 401") {
        let t = header(&a, "www-authenticate").and_then(|w| token_url(&w)).ok_or("the registry wants a sign in")?;
        let r = net(&["curl", "-sS", "-m", "20", "--proto", "=https", &t]);
        let j: Value = serde_json::from_str(&r.out).map_err(|_| "the registry gave no token")?;
        let tok = [st(&j, "token"), st(&j, "access_token")].into_iter().find(|x| !x.is_empty()).ok_or("the registry gave no token")?.to_string();
        a = head(&url, Some(&format!("Authorization: Bearer {tok}")))?;
    }
    header(&a, "docker-content-digest").ok_or_else(|| format!("no answer for this image ({})", cut(a.lines().next().unwrap_or("").trim(), 40)))
}

/// Read again: about one minute for 70 containers. Kept for 6 hours.
pub fn check() -> Result<Value, String> {
    let sys = if !truenas() { json!({ "none": true }) } else { match midclt("update.check_available", &[], 60) {
        Ok(v) => json!({ "status": v["status"], "new": v["version"], "available": st(&v, "status") == "AVAILABLE", "notes": v["release_notes_url"] }),
        Err(e) => { log(&format!("TrueNAS update check: {}", cut(&e, 200))); json!({ "error": "TrueNAS could not ask its update server" }) }
    } };
    // one question per image, not per container
    let rows = server::containers()?;
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in rows.as_array().into_iter().flatten() { by.entry(st(c, "image").into()).or_default().push(st(c, "name").into()); }
    let mut ids: Map<String, Value> = Map::new();
    let all: Vec<String> = rows.as_array().into_iter().flatten().map(|c| st(c, "id").to_string()).collect();
    for c in server::inspect(&all) { ids.insert(st(&c, "Name").trim_start_matches('/').to_string(), c["Image"].clone()); }
    let mut cmd = vec!["docker".to_string(), "image".into(), "inspect".into()];
    let mut want: Vec<String> = ids.values().filter_map(|v| v.as_str().map(str::to_string)).collect();
    want.sort();
    want.dedup();
    cmd.extend(want);
    let known: BTreeMap<String, Value> = serde_json::from_str::<Vec<Value>>(&run(&cmd, 60).out).unwrap_or_default().into_iter().map(|x| (st(&x, "Id").to_string(), x)).collect();
    let mut out = Vec::new();
    for (img, names) in by {
        let id = names.first().and_then(|n| ids.get(n)).and_then(Value::as_str).unwrap_or("").to_string();
        let local: Vec<&Value> = known.get(&id).into_iter().collect();
        let digests: Vec<String> = local.first().map(|x| arr(x, "RepoDigests").iter().filter_map(|d| d.as_str()?.split_once('@').map(|y| y.1.to_string())).collect()).unwrap_or_default();
        let made = local.first().map(|x| st(x, "Created").to_string()).unwrap_or_default();
        let (status, why) = match parse_image(&img) {
            None => ("pinned", String::new()),
            Some(_) if digests.is_empty() => ("local", String::new()),
            Some(i) => match remote_digest(&i) {
                Ok(d) if digests.contains(&d) => ("current", d),
                Ok(d) => ("update", d),
                Err(e) => ("unknown", e),
            },
        };
        for n in names { out.push(json!({ "name": n, "image": img, "status": status, "digest": if status == "unknown" { "" } else { why.as_str() }, "why": if status == "unknown" { why.as_str() } else { "" }, "created": made })); }
    }
    let v = json!({ "system": sys, "containers": out, "checked": now() as i64 });
    write_json(&here("updates.json"), &v);
    Ok(v)
}
pub fn ignored() -> Map<String, Value> {
    read_json(&here("ignored_updates.json")).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
pub fn ignore(target: &str) -> (bool, String) {
    // kind:name:version. A newer version is shown again.
    let f: Vec<&str> = target.splitn(3, ':').collect();
    if f.len() != 3 || !["app", "container"].contains(&f[0]) || !valid_name(f[1]) { return (false, "this update is not known".into()); }
    let mut m = ignored();
    let k = format!("{}:{}", f[0], f[1]);
    let on = m.get(&k).and_then(Value::as_str) != Some(f[2]);
    if on { m.insert(k, json!(f[2])); } else { m.remove(&k); }
    write_json(&here("ignored_updates.json"), &Value::Object(m));
    (true, if on { "this version is ignored" } else { "this version is shown again" }.into())
}
pub fn view() -> Value {
    let ig = ignored();
    let u = cache::peek("updates").map(|v| (*v).clone()).filter(|v| v.get("error").is_none()).or_else(|| read_json(&here("updates.json")));
    let skip = |k: &str, n: &str, v: &str| ig.get(&format!("{k}:{n}")).and_then(Value::as_str) == Some(v) && !v.is_empty();
    let apps: Vec<Value> = arr(&cache::good("apps"), "truenas").iter().map(|a| { let mut a = a.clone(); a["ignored"] = json!(skip("app", st(&a, "name"), st(&a, "latest"))); a }).collect();
    let sys = cache::good("system");
    let mut o = json!({ "apps": apps, "containers": [], "checked": null, "system": { "current": sys["version"], "none": !truenas() } });
    match u {
        None => o["note"] = json!("The first check of the images is running."),
        Some(u) => {
            o["containers"] = json!(arr(&u, "containers").iter().map(|c| { let mut c = c.clone(); c["ignored"] = json!(skip("container", st(&c, "name"), st(&c, "digest"))); c }).collect::<Vec<_>>());
            o["checked"] = u["checked"].clone();
            for (k, v) in u["system"].as_object().into_iter().flatten() { o["system"][k] = v.clone(); }
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn images_are_split() {
        let i = |s: &str| parse_image(s).map(|x| (x.host, x.repo, x.tag));
        let t = |a: &str, b: &str, c: &str| Some((a.to_string(), b.to_string(), c.to_string()));
        assert_eq!(i("mariadb:10.6"), t("registry-1.docker.io", "library/mariadb", "10.6"));
        assert_eq!(i("unclecode/crawl4ai"), t("registry-1.docker.io", "unclecode/crawl4ai", "latest"));
        assert_eq!(i("ghcr.io/a/b/c:v1"), t("ghcr.io", "a/b/c", "v1"));
        assert_eq!(i("localhost:5000/x"), t("localhost:5000", "x", "latest"));
        assert_eq!(i("lscr.io/linuxserver/bazarr@sha256:abc"), None);
        assert_eq!(i("a b"), None);
    }
    #[test]
    fn token_address() {
        assert_eq!(token_url(r#"Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:library/x:pull""#).as_deref(),
            Some("https://auth.docker.io/token?service=registry.docker.io&scope=repository:library/x:pull"));
        assert_eq!(token_url(r#"Bearer realm="http://evil/x""#), None, "only https");
        assert_eq!(header("HTTP/2 200\r\nDocker-Content-Digest: sha256:1\r\n", "docker-content-digest").as_deref(), Some("sha256:1"));
    }
}
