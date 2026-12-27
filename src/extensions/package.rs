use super::Product;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use prost::Message;
use ring::{
    digest::{SHA256, digest},
    signature,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Read},
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
};

#[derive(Message, Clone)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ec: Vec<Proof>,
    #[prost(bytes, tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Message, Clone)]
struct Proof {
    #[prost(bytes, tag = "1")]
    key: Vec<u8>,
    #[prost(bytes, tag = "2")]
    signature: Vec<u8>,
}
fn hash(key: &[u8]) -> String {
    digest(&SHA256, key)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Authenticate the signed extension ID and ZIP with the Web Store's P-256 proof.
// Also bind the unpacked manifest key to the same ID so it survives moves.
fn verify(bytes: &[u8], id: &str) -> Result<String> {
    ensure!(
        bytes.len() >= 12 && &bytes[..8] == b"Cr24\x03\0\0\0",
        tr("不是 CRX3 扩展")
    );
    let end = 12 + u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
    ensure!(end <= 1024 * 1024 && end < bytes.len(), tr("无效的 CRX 头"));
    let h = Header::decode(&bytes[12..end])?;
    let proof =
        h.ec.iter()
            .find(|p| {
                hash(&p.key) == "61f7f2a6bfcf74cd0bc1fe2497cc9b04254c658f79f2145392867ea8366367cf"
            })
            .context(tr("缺少商店签名"))?;
    let mut msg = b"CRX3 SignedData\0".to_vec();
    msg.extend((h.signed.len() as u32).to_le_bytes());
    msg.extend(&h.signed);
    msg.extend(&bytes[end..]);
    signature::UnparsedPublicKey::new(
        &signature::ECDSA_P256_SHA256_ASN1,
        &proof.key[proof.key.len() - 65..],
    )
    .verify(&msg, &proof.signature)
    .map_err(|_| anyhow::anyhow!(tr("商店签名验证失败")))?;
    ensure!(
        h.signed.len() == 18 && h.signed.starts_with(&[10, 16]),
        tr("无效的签名数据")
    );
    let key = h
        .rsa
        .iter()
        .find(|p| digest(&SHA256, &p.key).as_ref()[..16] == h.signed[2..])
        .context(tr("缺少扩展公钥"))?;
    let actual: String = h.signed[2..]
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|n| (b'a' + n) as char)
        .collect();
    ensure!(actual == id, tr("扩展 ID 不匹配"));
    Ok(STANDARD.encode(&key.key))
}

pub fn download(p: Product, dir: &Path) -> Result<Vec<u8>> {
    fs::create_dir_all(dir)?;
    let file = tempfile::NamedTempFile::new_in(dir)?;
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=150.0.0.0&acceptformat=crx3&x=id%3D{}%26uc",
        p.id
    );
    let curl = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").context(tr("找不到 Windows 目录"))?,
    )
    .join("System32/curl.exe");
    let result = Command::new(curl)
        .creation_flags(0x08000000)
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--max-time",
            "120",
            "--max-filesize",
            "134217728",
            "-o",
        ])
        .arg(file.path())
        .arg(url)
        .output()
        .context(tr("无法启动 Windows curl"))?;
    ensure!(
        result.status.success(),
        trf!(
            "下载失败 {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )
    );
    ensure!(
        file.as_file().metadata()?.len() <= 128 << 20,
        tr("下载文件过大")
    );
    Ok(fs::read(file.path())?)
}

fn worker(p: Product) -> String {
    format!(
        "{}\nimportScripts('{}');",
        include_str!("worker.js"),
        p.worker
    )
}

// The generated bridge can change independently of the store package. Each
// Space must reload its cached worker once, even though the files are shared.
pub(super) fn sync_worker(p: Product, dir: &Path) -> Result<Option<String>> {
    let path = dir.join("mugi-worker.js");
    if !path.try_exists()? {
        return Ok(None);
    }
    let script = worker(p);
    if fs::read(&path)? != script.as_bytes() {
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        fs::write(tmp.path(), &script)?;
        tmp.persist(path)?;
    }
    Ok(Some(hash(script.as_bytes())))
}

pub fn prepare(p: Product, dir: &Path, bytes: Vec<u8>) -> Result<(tempfile::TempDir, String)> {
    let key = verify(&bytes, p.id)?;
    let stage = tempfile::Builder::new().prefix(p.id).tempdir_in(dir)?;
    let root = stage.path();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() < 20000, tr("扩展文件过多"));
    let mut remaining = 512u64 << 20;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let path = entry.enclosed_name().context(tr("无效的扩展路径"))?;
        ensure!(
            !entry.name()?.contains([':', '\\']) && !entry.is_symlink(),
            tr("不支持的扩展路径")
        );
        if entry.is_dir() || path.starts_with("_metadata") {
            continue;
        }
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap())?;
        let mut out = fs::File::create_new(file)?;
        let size = std::io::copy(&mut entry.by_ref().take(remaining + 1), &mut out)?;
        remaining = remaining.checked_sub(size).context(tr("解压文件过大"))?;
    }
    let path = root.join("manifest.json");
    let mut m: Value = serde_json::from_slice(&fs::read(&path)?)?;
    ensure!(
        m["manifest_version"] == 3
            && m["action"]["default_popup"] == p.popup
            && m["background"]["service_worker"] == p.worker
            && m["background"]["type"] != "module",
        tr("扩展入口已变化，需要更新适配")
    );
    let version = m["version"]
        .as_str()
        .context(tr("扩展缺少版本号"))?
        .to_owned();
    ensure!(
        root.join(p.worker).is_file()
            && root.join("options.html").is_file()
            && (m["options_page"] == "options.html" || m["options_ui"]["page"] == "options.html"),
        tr("扩展管理入口已变化")
    );
    m["key"] = json!(key);
    if m.get("content_scripts").is_none() {
        m["content_scripts"] = json!([]);
    }
    m["content_scripts"].as_array_mut().context("content_scripts")?.push(json!({"matches":["http://*/*","https://*/*"],"js":["mugi-target.js"],"run_at":"document_start"}));
    m["background"]["service_worker"] = json!("mugi-worker.js");
    fs::write(root.join("mugi-worker.js"), worker(p))?;
    fs::write(root.join("mugi-target.js"), include_str!("target.js"))?;
    fs::write(
        root.join("mugi-action.html"),
        r#"<!doctype html><meta charset="utf-8"><script defer src="mugi-action.js"></script>"#,
    )?;
    fs::write(root.join("mugi-action.js"), include_str!("action.js"))?;
    fs::write(root.join("mugi-popup.js"), include_str!("popup.js"))?;
    fs::write(
        root.join("mugi-sync.html"),
        r#"<!doctype html><meta charset="utf-8"><script src="mugi-sync.js"></script>"#,
    )?;
    fs::write(root.join("mugi-sync.js"), include_str!("sync.js"))?;
    let html = fs::read_to_string(root.join(p.popup))?;
    let offset = html.find("<script").context(tr("无法定位弹窗脚本"))?;
    fs::write(
        root.join(p.popup),
        format!(
            "{}<script src=\"/mugi-popup.js\"></script>{}",
            &html[..offset],
            &html[offset..]
        ),
    )?;
    fs::write(path, serde_json::to_vec(&m)?)?;
    Ok((stage, version))
}
