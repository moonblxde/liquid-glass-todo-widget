use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM,
};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

use crate::constants::{APP_VERSION, GITHUB_REPO, UPDATE_ASSET_NAME};

const WINHTTP_DISABLE_REDIRECTS: u32 = 0x0000_0002;
const CHUNK_SIZE: usize = 64 * 1024;
const MIN_PE_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpdateInfo {
    pub(crate) version: String,
    pub(crate) tag: String,
    pub(crate) download_url: String,
    pub(crate) asset_name: String,
    pub(crate) sha256_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading { info: UpdateInfo, percent: u8 },
    Installing,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UpdateCheckResult {
    UpToDate,
    Available(UpdateInfo),
    NotConfiguredOrEmpty,
    Failed(String),
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub(crate) fn resolve_github_repo() -> String {
    if let Ok(env_repo) = std::env::var("LIQUID_TODO_UPDATE_REPO") {
        let trimmed = env_repo.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    GITHUB_REPO.to_string()
}

pub(crate) fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim();
    let no_prefix = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = no_prefix.split('+').next().unwrap_or("");
    if no_build.is_empty() || no_build.contains('-') {
        return None;
    }
    let parts: Vec<&str> = no_build.split('.').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    let major = parts[0].parse::<u32>().ok()?;
    let minor = parts[1].parse::<u32>().ok()?;
    let patch = if parts.len() == 3 {
        parts[2].parse::<u32>().ok()?
    } else {
        0
    };
    Some((major, minor, patch))
}

pub(crate) fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_semver(current), parse_semver(candidate)) else {
        return false;
    };
    cand > cur
}

pub(crate) fn parse_github_release_json(json_str: &str, current_version: &str) -> UpdateCheckResult {
    let release: GithubRelease = match serde_json::from_str(json_str) {
        Ok(r) => r,
        Err(e) => return UpdateCheckResult::Failed(format!("Ошибка JSON: {e}")),
    };
    if release.draft || release.prerelease {
        return UpdateCheckResult::NotConfiguredOrEmpty;
    }
    let Some(cand_tuple) = parse_semver(&release.tag_name) else {
        return UpdateCheckResult::Failed(String::from("Некорректный тег версии"));
    };
    if !is_newer_version(current_version, &release.tag_name) {
        return UpdateCheckResult::UpToDate;
    }

    let exe_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(UPDATE_ASSET_NAME))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });

    let Some(exe) = exe_asset else {
        return UpdateCheckResult::Failed(String::from("В релизе нет .exe файла"));
    };

    let expected_sha_name = format!("{}.sha256", exe.name);
    let sha256_url = release
        .assets
        .iter()
        .find(|a| {
            a.name.eq_ignore_ascii_case(&expected_sha_name)
                || a.name.eq_ignore_ascii_case("SHA256SUMS.txt")
                || a.name.eq_ignore_ascii_case("checksums.txt")
        })
        .map(|a| a.browser_download_url.clone());

    let version = format!("{}.{}.{}", cand_tuple.0, cand_tuple.1, cand_tuple.2);
    UpdateCheckResult::Available(UpdateInfo {
        version,
        tag: release.tag_name,
        download_url: exe.browser_download_url.clone(),
        asset_name: exe.name.clone(),
        sha256_url,
    })
}

pub(crate) fn parse_tag_from_redirect_location(location: &str) -> Option<String> {
    let trimmed = location.trim();
    let idx = trimmed.find("/releases/tag/")?;
    let tail = &trimmed[idx + "/releases/tag/".len()..];
    let tag = tail.split(['?', '#', '/']).next()?.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

pub(crate) fn parse_sha256_file(content: &str, asset_name: &str) -> Option<String> {
    let is_hex64 = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let mut fallback: Option<String> = None;
    for raw_line in content.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let first = parts.next()?;
        if !is_hex64(first) {
            continue;
        }
        let hex_lower = first.to_ascii_lowercase();
        if let Some(name_part) = parts.next() {
            let clean_name = name_part.trim_start_matches('*');
            if clean_name.eq_ignore_ascii_case(asset_name) {
                return Some(hex_lower);
            }
            if fallback.is_none() {
                fallback = Some(hex_lower);
            }
        } else {
            return Some(hex_lower);
        }
    }
    fallback
}

#[cfg(test)]
pub(crate) fn validate_pe_header(bytes: &[u8]) -> Result<(), String> {
    validate_pe_header_with_min_size(bytes, MIN_PE_BYTES)
}

pub(crate) fn validate_pe_header_with_min_size(
    bytes: &[u8],
    min_size: usize,
) -> Result<(), String> {
    if bytes.len() < min_size {
        return Err(String::from("Файл обновления слишком мал"));
    }
    if bytes.len() < 0x40 || bytes[0] != b'M' || bytes[1] != b'Z' {
        return Err(String::from("Некорректный MZ-заголовок"));
    }
    let e_lfanew =
        u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if e_lfanew.checked_add(4).is_none_or(|end| end > bytes.len()) {
        return Err(String::from("Некорректное смещение PE-заголовка"));
    }
    if &bytes[e_lfanew..e_lfanew + 4] != b"PE\0\0" {
        return Err(String::from("Некорректная сигнатура PE"));
    }
    Ok(())
}

struct BcryptAlgGuard(BCRYPT_ALG_HANDLE);
impl Drop for BcryptAlgGuard {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = BCryptCloseAlgorithmProvider(self.0, 0);
            }
        }
    }
}

struct BcryptHashGuard(BCRYPT_HASH_HANDLE);
impl Drop for BcryptHashGuard {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = BCryptDestroyHash(self.0);
            }
        }
    }
}

fn to_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

#[cfg(test)]
pub(crate) fn compute_sha256_bytes(data: &[u8]) -> Result<String, String> {
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .ok()
        .map_err(|e| format!("BCryptOpenAlgorithmProvider: {e}"))?;
        let _alg_guard = BcryptAlgGuard(alg);

        let mut hash = BCRYPT_HASH_HANDLE::default();
        BCryptCreateHash(alg, &mut hash, None, None, 0)
            .ok()
            .map_err(|e| format!("BCryptCreateHash: {e}"))?;
        let _hash_guard = BcryptHashGuard(hash);

        if !data.is_empty() {
            BCryptHashData(hash, data, 0)
                .ok()
                .map_err(|e| format!("BCryptHashData: {e}"))?;
        }

        let mut digest = [0u8; 32];
        BCryptFinishHash(hash, &mut digest, 0)
            .ok()
            .map_err(|e| format!("BCryptFinishHash: {e}"))?;
        Ok(to_hex_lower(&digest))
    }
}

pub(crate) fn compute_sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .ok()
        .map_err(|e| format!("BCryptOpenAlgorithmProvider: {e}"))?;
        let _alg_guard = BcryptAlgGuard(alg);

        let mut hash = BCRYPT_HASH_HANDLE::default();
        BCryptCreateHash(alg, &mut hash, None, None, 0)
            .ok()
            .map_err(|e| format!("BCryptCreateHash: {e}"))?;
        let _hash_guard = BcryptHashGuard(hash);

        let mut buf = vec![0u8; CHUNK_SIZE];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("Ошибка чтения файла: {e}"))?;
            if n == 0 {
                break;
            }
            BCryptHashData(hash, &buf[..n], 0)
                .ok()
                .map_err(|e| format!("BCryptHashData: {e}"))?;
        }

        let mut digest = [0u8; 32];
        BCryptFinishHash(hash, &mut digest, 0)
            .ok()
            .map_err(|e| format!("BCryptFinishHash: {e}"))?;
        Ok(to_hex_lower(&digest))
    }
}

struct WinHttpHandle(*mut c_void);
impl WinHttpHandle {
    fn new(raw: *mut c_void) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self(raw))
        }
    }
}
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
    secure: bool,
}

fn parse_https_url(url: &str) -> Result<ParsedUrl, String> {
    let trimmed = url.trim();
    let (secure, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(String::from("Неподдерживаемая схема URL"));
    };
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, String::from("/")),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.parse::<u16>().is_ok() => {
            (h.to_string(), p.parse::<u16>().unwrap_or(443))
        }
        _ => (
            authority.to_string(),
            if secure { 443 } else { 80 },
        ),
    };
    if host.is_empty() {
        return Err(String::from("Пустой хост URL"));
    }
    Ok(ParsedUrl {
        host,
        port,
        path_and_query,
        secure,
    })
}

fn open_winhttp_session(timeouts: (i32, i32, i32, i32)) -> Result<WinHttpHandle, String> {
    let ua = HSTRING::from(format!("LiquidTodoWidget/{APP_VERSION}"));
    unsafe {
        let mut h = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        );
        if h.is_null() {
            h = WinHttpOpen(
                PCWSTR(ua.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                None,
                None,
                0,
            );
        }
        let session =
            WinHttpHandle::new(h).ok_or_else(|| String::from("WinHttpOpen не удался"))?;
        let _ = WinHttpSetTimeouts(session.0, timeouts.0, timeouts.1, timeouts.2, timeouts.3);
        Ok(session)
    }
}

fn query_status_code(request: *mut c_void) -> u32 {
    let mut status: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some(&mut status as *mut u32 as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
    };
    if ok.is_ok() {
        status
    } else {
        0
    }
}

fn query_content_length(request: *mut c_void) -> Option<u64> {
    let mut buf = [0u16; 64];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CONTENT_LENGTH,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
    };
    if ok.is_err() || size < 2 {
        return None;
    }
    let len = (size as usize) / 2;
    let s = String::from_utf16_lossy(&buf[..len]);
    s.trim_end_matches('\0').trim().parse::<u64>().ok()
}

fn query_location_header(request: *mut c_void) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_LOCATION,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
    };
    if ok.is_err() || size < 2 {
        return None;
    }
    let len = (size as usize) / 2;
    let s = String::from_utf16_lossy(&buf[..len]);
    let trimmed = s.trim_end_matches('\0').trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

struct HttpResponse {
    status: u32,
    location: Option<String>,
    body: Vec<u8>,
}

fn http_get_bytes(
    url: &str,
    accept_header: Option<&str>,
    follow_redirects: bool,
    timeouts: (i32, i32, i32, i32),
) -> Result<HttpResponse, String> {
    let parsed = parse_https_url(url)?;
    let session = open_winhttp_session(timeouts)?;
    let host_w = HSTRING::from(parsed.host.as_str());
    let path_w = HSTRING::from(parsed.path_and_query.as_str());
    let verb_w = HSTRING::from("GET");

    unsafe {
        let connect = WinHttpHandle::new(WinHttpConnect(
            session.0,
            PCWSTR(host_w.as_ptr()),
            parsed.port,
            0,
        ))
        .ok_or_else(|| String::from("WinHttpConnect не удался"))?;

        let flags = if parsed.secure {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpHandle::new(WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            None,
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))
        .ok_or_else(|| String::from("WinHttpOpenRequest не удался"))?;

        if follow_redirects {
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
            let _ = WinHttpSetOption(
                Some(request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&policy.to_ne_bytes()),
            );
        } else {
            let feat = WINHTTP_DISABLE_REDIRECTS;
            let _ = WinHttpSetOption(
                Some(request.0),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&feat.to_ne_bytes()),
            );
        }

        let headers_opt = accept_header.map(|h| HSTRING::from(format!("Accept: {h}\r\n")));
        let send_res = if let Some(ref hw) = headers_opt {
            WinHttpSendRequest(
                request.0,
                Some(hw),
                None,
                0,
                0,
                0,
            )
        } else {
            WinHttpSendRequest(
                request.0,
                None,
                None,
                0,
                0,
                0,
            )
        };
        send_res.map_err(|e| format!("Ошибка запроса: {e}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Нет ответа сервера: {e}"))?;

        let status = query_status_code(request.0);
        let location = query_location_header(request.0);
        let mut body = Vec::new();
        if follow_redirects || (200..300).contains(&status) {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(request.0, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr() as *mut c_void,
                    avail,
                    &mut read,
                )
                .is_err()
                    || read == 0
                {
                    break;
                }
                body.extend_from_slice(&chunk[..read as usize]);
                if body.len() > 4 * 1024 * 1024 {
                    break;
                }
            }
        }
        Ok(HttpResponse {
            status,
            location,
            body,
        })
    }
}

fn check_latest_via_redirect(repo: &str) -> UpdateCheckResult {
    let url = format!("https://github.com/{repo}/releases/latest");
    let resp = match http_get_bytes(&url, None, false, (5000, 5000, 10000, 10000)) {
        Ok(r) => r,
        Err(e) => return UpdateCheckResult::Failed(e),
    };
    if resp.status == 404 {
        return UpdateCheckResult::NotConfiguredOrEmpty;
    }
    let Some(loc) = resp.location else {
        return UpdateCheckResult::Failed(format!("HTTP {}", resp.status));
    };
    let Some(tag) = parse_tag_from_redirect_location(&loc) else {
        return UpdateCheckResult::UpToDate;
    };
    let Some(tuple) = parse_semver(&tag) else {
        return UpdateCheckResult::Failed(String::from("Некорректный тег версии"));
    };
    if !is_newer_version(APP_VERSION, &tag) {
        return UpdateCheckResult::UpToDate;
    }
    let version = format!("{}.{}.{}", tuple.0, tuple.1, tuple.2);
    let download_url = format!(
        "https://github.com/{repo}/releases/download/{tag}/{UPDATE_ASSET_NAME}"
    );
    UpdateCheckResult::Available(UpdateInfo {
        version,
        tag,
        download_url,
        asset_name: UPDATE_ASSET_NAME.to_string(),
        sha256_url: None,
    })
}

pub(crate) fn check_latest_release() -> UpdateCheckResult {
    let repo = resolve_github_repo();
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = match http_get_bytes(
        &api_url,
        Some("application/vnd.github+json"),
        true,
        (5000, 5000, 10000, 10000),
    ) {
        Ok(r) => r,
        Err(e) => return UpdateCheckResult::Failed(e),
    };
    match resp.status {
        200 => {
            let text = String::from_utf8_lossy(&resp.body);
            parse_github_release_json(&text, APP_VERSION)
        }
        404 => UpdateCheckResult::NotConfiguredOrEmpty,
        403 | 429 => check_latest_via_redirect(&repo),
        code => UpdateCheckResult::Failed(format!("HTTP {code}")),
    }
}

pub(crate) async fn check_latest_release_async() -> UpdateCheckResult {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check_latest_release());
    });
    rx.await
        .unwrap_or_else(|_| UpdateCheckResult::Failed(String::from("Ошибка потока")))
}

fn download_url_to_file(
    url: &str,
    dest: &Path,
    progress: &Arc<AtomicU8>,
) -> Result<(), String> {
    let parsed = parse_https_url(url)?;
    let session = open_winhttp_session((10000, 15000, 30000, 30000))?;
    let host_w = HSTRING::from(parsed.host.as_str());
    let path_w = HSTRING::from(parsed.path_and_query.as_str());
    let verb_w = HSTRING::from("GET");

    unsafe {
        let connect = WinHttpHandle::new(WinHttpConnect(
            session.0,
            PCWSTR(host_w.as_ptr()),
            parsed.port,
            0,
        ))
        .ok_or_else(|| String::from("WinHttpConnect не удался"))?;

        let flags = if parsed.secure {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = WinHttpHandle::new(WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            None,
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))
        .ok_or_else(|| String::from("WinHttpOpenRequest не удался"))?;

        let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy.to_ne_bytes()),
        );

        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|e| format!("Ошибка скачивания: {e}"))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Нет ответа при скачивании: {e}"))?;

        let status = query_status_code(request.0);
        if status != 200 {
            return Err(format!("HTTP {status} при скачивании"));
        }
        let total = query_content_length(request.0);
        let mut file = File::create(dest).map_err(|e| format!("Не удалось создать файл: {e}"))?;
        let mut downloaded: u64 = 0;
        let mut buf = vec![0u8; CHUNK_SIZE];

        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(request.0, &mut avail).is_err() || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(buf.len()) as u32;
            let mut read: u32 = 0;
            if WinHttpReadData(
                request.0,
                buf.as_mut_ptr() as *mut c_void,
                to_read,
                &mut read,
            )
            .is_err()
            {
                return Err(String::from("Ошибка чтения потока"));
            }
            if read == 0 {
                break;
            }
            file.write_all(&buf[..read as usize])
                .map_err(|e| format!("Ошибка записи файла: {e}"))?;
            downloaded += read as u64;
            if let Some(t) = total {
                if t > 0 {
                    let pct = ((downloaded.saturating_mul(99)) / t).min(99) as u8;
                    progress.store(pct, Ordering::Relaxed);
                }
            }
        }
        file.flush()
            .map_err(|e| format!("Ошибка сброса буфера: {e}"))?;
    }
    Ok(())
}

pub(crate) fn download_and_verify_update(
    info: &UpdateInfo,
    progress: Arc<AtomicU8>,
) -> Result<PathBuf, String> {
    progress.store(0, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir();
    let part_path = temp_dir.join(format!("liquid-todo-widget-update-{}.exe.part", info.version));
    let final_path = temp_dir.join(format!("liquid-todo-widget-update-{}.exe", info.version));
    let _ = fs::remove_file(&part_path);
    let _ = fs::remove_file(&final_path);

    let res = (|| -> Result<(), String> {
        download_url_to_file(&info.download_url, &part_path, &progress)?;

        let mut header = vec![0u8; 4096];
        let mut f =
            File::open(&part_path).map_err(|e| format!("Ошибка открытия .part: {e}"))?;
        let file_len = f
            .metadata()
            .map_err(|e| format!("Ошибка метаданных: {e}"))?
            .len() as usize;
        if file_len < MIN_PE_BYTES {
            return Err(String::from("Файл обновления слишком мал"));
        }
        let n = f
            .read(&mut header)
            .map_err(|e| format!("Ошибка чтения заголовка: {e}"))?;
        drop(f);
        validate_pe_header_with_min_size(&header[..n], 0x44)?;

        if let Some(ref sha_url) = info.sha256_url {
            let sha_resp =
                http_get_bytes(sha_url, None, true, (10000, 15000, 30000, 30000))?;
            if sha_resp.status != 200 {
                return Err(format!("Не удалось загрузить SHA-256 (HTTP {})", sha_resp.status));
            }
            let sha_text = String::from_utf8_lossy(&sha_resp.body);
            let expected = parse_sha256_file(&sha_text, &info.asset_name)
                .ok_or_else(|| String::from("Не найдена SHA-256 сумма в файле"))?;
            let actual = compute_sha256_file(&part_path)?;
            if !actual.eq_ignore_ascii_case(&expected) {
                return Err(String::from("Контрольная сумма SHA-256 не совпала"));
            }
        }

        fs::rename(&part_path, &final_path)
            .map_err(|e| format!("Не удалось переименовать .part: {e}"))?;
        progress.store(100, Ordering::Relaxed);
        Ok(())
    })();

    if let Err(e) = res {
        let _ = fs::remove_file(&part_path);
        return Err(e);
    }
    Ok(final_path)
}

pub(crate) fn apply_update_copy(staged: &Path, target: &Path) -> std::io::Result<u64> {
    fs::copy(staged, target)
}

pub(crate) fn spawn_apply_update_and_prepare_exit(staged_path: &Path) -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь .exe: {e}"))?;
    let pid = std::process::id();
    Command::new(staged_path)
        .arg("--apply-update")
        .arg(pid.to_string())
        .arg(current_exe)
        .spawn()
        .map_err(|e| format!("Не удалось запустить установщик: {e}"))?;
    Ok(())
}

pub(crate) fn handle_update_cli_args() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "--apply-update" {
        let pid_opt = args[2].parse::<u32>().ok();
        let target = PathBuf::from(&args[3]);
        let staged = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return true,
        };

        if let Some(pid) = pid_opt {
            unsafe {
                if let Ok(proc_handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                    if !proc_handle.0.is_null() {
                        let _ = WaitForSingleObject(proc_handle, 15_000);
                        let _ = CloseHandle(proc_handle);
                    }
                }
            }
        }

        let mut copied = false;
        for _ in 0..12 {
            if apply_update_copy(&staged, &target).is_ok() {
                copied = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }

        if copied {
            let _ = Command::new(&target)
                .arg("--cleanup-update")
                .arg(&staged)
                .spawn();
        } else {
            let _ = Command::new(&target).spawn();
        }
        return true;
    }

    if args.len() >= 3 && args[1] == "--cleanup-update" {
        let staged = PathBuf::from(&args[2]);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            for _ in 0..5 {
                if !staged.exists() || fs::remove_file(&staged).is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        });
    }
    false
}
