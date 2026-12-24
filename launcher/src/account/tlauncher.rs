//! TLauncher accounts (tlauncher.org, docs/tlauncher-accounts.md). Its API is undocumented:
//! Yggdrasil-shaped requests, whose refusals come with HTTP 200 and an `error` field. TLauncher
//! has no session service, so its token joins no server and is never handed to the game: it only
//! renews the sign-in here. The password is sent in one request and kept nowhere.
//!
//! A TLauncher sign-in stands in for Microsoft's ownership check: while it holds, the account
//! plays and downloads the game's files ([`check`] answers [`Check::Owns`]) without asking
//! Microsoft anything.
use super::*;

/// The live authentication base (`…/authenticate`, `…/refresh`).
pub(super) const AUTH: &str = "https://auth.tlauncher.org/skin/authentication";
/// The live skins by name (`…/<name>`).
pub(super) const TEXTURES: &str = "https://auth.tlauncher.org/skin/profile/texture/login";
/// Skins are taken from TLauncher's own host only.
const SKIN_HOST: &str = "auth.tlauncher.org/";
/// A sign-in is renewed once a day.
const RENEW_AFTER: u64 = 24 * 3600;
const SERVICE: &str = "TLauncher";

pub const REFUSED: &str = "TLauncher refused the sign-in.";
pub const CHANGED: &str = "The TLauncher account now has another profile. Sign in again.";
pub const UNAVAILABLE: &str = "TLauncher is not answering. Check your internet connection.";
pub const LIMIT: &str = "Too many TLauncher sign-ins in a short time. Wait a minute and try again.";
pub const NO_PROFILE: &str = "TLauncher's answer has no usable Minecraft profile.";
pub const NO_SESSION: &str = "TLauncher's answer has no session token.";
pub const CREDENTIALS: &str = "Enter your TLauncher username and password.";
/// What a TLauncher account says when the online-mode check of a service needs a session.
pub const NO_ONLINE_MODE: &str = "TLauncher accounts cannot join online-mode servers.";

/// A request to TLauncher: the launcher's user agent and the player's proxy, as every sign-in
/// request has, a 15 s timeout, and no redirects: one would replay the password to another host.
fn request(method: &str, url: &str) -> Request {
    let resolved = Resolved::default();
    let proxy = crate::proxy::for_url(url);
    let proxied = proxy.is_some();
    let mut agent = builder()
        .timeout(Duration::from_secs(15))
        .redirects(0)
        .resolver(Recording(Interleaved(System), resolved.clone()));
    if let Some(proxy) = proxy {
        agent = agent.proxy(proxy);
    }
    agent = crate::proxy::tls_config(agent);
    Request {
        inner: agent.build().request(method, url),
        proxied,
        resolved,
    }
}

/// A name the game can play offline with, as Minecraft allows them.
fn valid_offline_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn exchange(endpoint: &str, body: Value) -> Result<Value, String> {
    // Whatever fails on the way (no answer, no JSON) reads the same to the player.
    let (status, value) = send(request("POST", endpoint), Some(Body::Json(body)), SERVICE)
        .map_err(|_| UNAVAILABLE)?;
    if value["error"] == "ForbiddenOperationException" {
        return Err(REFUSED.into());
    }
    match status {
        200 if value.get("error").is_none_or(Value::is_null) => Ok(value),
        400 | 401 | 403 => Err(REFUSED.into()),
        429 => Err(LIMIT.into()),
        _ => Err(UNAVAILABLE.into()),
    }
}

fn decode(value: &Value, client: &str) -> Result<(Account, Secrets), String> {
    let profile = &value["selectedProfile"];
    let uuid = str_field(profile, "id")
        .unwrap_or_default()
        .replace('-', "")
        .to_lowercase();
    let name = str_field(profile, "name").unwrap_or_default();
    if uuid.len() != 32
        || !uuid.bytes().all(|b| b.is_ascii_hexdigit())
        || !valid_offline_name(&name)
    {
        return Err(NO_PROFILE.into());
    }
    let token = str_field(value, "accessToken")
        .filter(|t| !t.is_empty())
        .ok_or(NO_SESSION)?;
    Ok((
        Account {
            provider: Provider::Tlauncher,
            uuid,
            name,
            skin: None,
            cape: None,
        },
        Secrets {
            provider: Provider::Tlauncher,
            // The client token a refresh has to repeat: TLauncher's, when it names its own.
            refresh_token: str_field(value, "clientToken")
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| client.into()),
            sign_in_required: false,
            minecraft_token: token,
            minecraft_expires_at: now() + RENEW_AFTER,
            xuid: None,
            // A TLauncher sign-in is the account's licence to play here.
            owns: true,
            owns_checked_at: now(),
        },
    ))
}

/// Signs in with TLauncher's username (or email) and password, then reads the account's skin.
pub fn authenticate(
    ep: &Endpoints,
    username: &str,
    password: &str,
) -> Result<(Account, Secrets), String> {
    if username.trim().is_empty() || password.is_empty() {
        return Err(CREDENTIALS.into());
    }
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let client: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let value = exchange(
        &format!("{}/authenticate", ep.tlauncher),
        json!({
            "agent": {"name": "Minecraft", "version": 1},
            "username": username.trim(), "password": password, "clientToken": client,
            "requestUser": true,
        }),
    )?;
    let (mut account, secrets) = decode(&value, &client)?;
    update_skin(&ep.tlauncher_textures, &mut account);
    Ok((account, secrets))
}

fn refresh(base: &str, account: &Account, secrets: &Secrets) -> Result<(Account, Secrets), String> {
    let value = exchange(
        &format!("{base}/refresh"),
        json!({
            "accessToken": secrets.minecraft_token, "clientToken": secrets.refresh_token,
            "requestUser": true,
        }),
    )?;
    let (renewed, secrets) = decode(&value, &secrets.refresh_token)?;
    if renewed.uuid != account.uuid {
        return Err(CHANGED.into());
    }
    Ok((renewed, secrets))
}

/// The owner gate's check of a TLauncher account (`check_with`), with no Microsoft request: a
/// sign-in that holds owns the game; an expired one (or any, when `force`) is renewed. Nothing the
/// game plays needs the token, so a TLauncher that doesn't answer leaves the account playing on
/// what it kept ([`Check::Trusted`]: not a download owner); only a refusal, or a token now for
/// another profile, ends the sign-in.
pub(super) fn check(
    ep: &Endpoints,
    account: &Account,
    secrets: Secrets,
    force: bool,
    progress: &dyn Fn(session::Phase),
) -> Check {
    if secrets.sign_in_required {
        return Check::NoAnswer(REFUSED.into(), secrets);
    }
    if !force && secrets.minecraft_expires_at > now() {
        return Check::Owns(account.clone(), secrets);
    }
    progress(session::Phase::Tlauncher);
    match refresh(&ep.tlauncher, account, &secrets) {
        Ok((mut renewed, secrets)) => {
            renewed.skin = account.skin.clone();
            update_skin(&ep.tlauncher_textures, &mut renewed);
            Check::Owns(renewed, secrets)
        }
        Err(e) if e == REFUSED || e == CHANGED => Check::NoAnswer(
            e,
            Secrets {
                sign_in_required: true,
                ..secrets
            },
        ),
        Err(_) => Check::Trusted(account.clone(), secrets),
    }
}

/// The skin TLauncher shows for the account's name; what was known stays when it doesn't answer.
fn update_skin(textures: &str, account: &mut Account) {
    let url = format!("{textures}/{}", account.name);
    let Ok((200, value)) = send(request("GET", &url), None, "TLauncher skins") else {
        return;
    };
    let Some(url) = str_field(&value["SKIN"], "url").and_then(|url| skin_url(&url)) else {
        return;
    };
    let model = if value["SKIN"]["metadata"]["model"] == "slim" {
        "slim"
    } else {
        "classic"
    };
    account.skin = Some((versioned(url), model.into()));
}

/// A skin's URL on https, from TLauncher's own host only.
fn skin_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    rest.starts_with(SKIN_HOST)
        .then(|| format!("https://{rest}"))
}

/// A skin's file keeps its name when the player changes it, and downloads are kept by URL: the
/// file's ETag goes in the URL, so a new skin is a new one.
fn versioned(url: String) -> String {
    // A query no cache on the way has seen: the file as it is now.
    let etag = request("HEAD", &format!("{url}?v={}", now()))
        .inner
        .call()
        .ok()
        .and_then(|r| r.header("etag").map(str::to_owned))
        .map(|tag| etag_part(&tag))
        .filter(|tag| !tag.is_empty());
    match etag {
        Some(tag) => format!("{url}?v={tag}"),
        None => url,
    }
}

/// An ETag as a URL's query value: no weak mark, letters and digits only, at most 64.
fn etag_part(tag: &str) -> String {
    tag.trim_start_matches("W/")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skins_come_on_https_from_tlauncher_only() {
        assert_eq!(
            skin_url("http://auth.tlauncher.org/skin/fileservice/skins/skin_a.png").as_deref(),
            Some("https://auth.tlauncher.org/skin/fileservice/skins/skin_a.png")
        );
        for other in [
            "https://example.com/auth.tlauncher.org/a.png",
            "https://auth.tlauncher.org.example.com/a.png",
            "https://user@auth.tlauncher.org/a.png",
            "file://auth.tlauncher.org/a.png",
        ] {
            assert_eq!(skin_url(other), None, "{other}");
        }
    }

    #[test]
    fn an_etag_becomes_a_plain_query_value() {
        assert_eq!(etag_part("W/\"5f2a-1b/c?d&e\""), "5f2a1bcde");
        assert_eq!(etag_part(&"a".repeat(100)).len(), 64);
    }

    #[test]
    fn a_profile_needs_a_uuid_a_playable_name_and_a_token() {
        let answer = |id: &str, name: &str, token: &str| json!({"accessToken": token, "selectedProfile": {"id": id, "name": name}});
        let (account, secrets) = decode(
            &answer("01234567-89AB-cdef-0123-456789abcdef", "Player_1", "t"),
            "generated",
        )
        .unwrap();
        assert_eq!(account.uuid, "0123456789abcdef0123456789abcdef");
        assert_eq!(account.key(), "tl0123456789abcdef0123456789abcdef");
        // No client token in the answer: the one the launcher sent is repeated.
        assert_eq!(secrets.refresh_token, "generated");
        let uuid = "0123456789abcdef0123456789abcdef";
        for (bad, why) in [
            (answer("0123", "Player", "t"), NO_PROFILE),
            (answer(uuid, "Two words", "t"), NO_PROFILE),
            (answer(uuid, "SeventeenLetters1", "t"), NO_PROFILE),
            (answer(uuid, "Player", ""), NO_SESSION),
        ] {
            assert_eq!(decode(&bad, "c").unwrap_err(), why);
        }
    }
}
