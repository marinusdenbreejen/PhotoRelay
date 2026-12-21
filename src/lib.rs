use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer},
    RootCertStore,
};
use std::{
    fs,
    io::{self, Read, Write},
};
pub const MAX: usize = 24 * 1024 * 1024;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub fn cert(name: &str) -> Result<CertificateDer<'static>> {
    Ok(fs::read(name)?.into())
}
pub fn key() -> Result<PrivateKeyDer<'static>> {
    Ok(PrivateKeyDer::try_from(fs::read("device.key")?)?)
}
pub fn roots() -> Result<RootCertStore> {
    let mut store = RootCertStore::empty();
    store.add(cert("ca.der")?)?;
    Ok(store)
}
pub fn send(w: &mut impl Write, data: &[u8]) -> io::Result<()> {
    if data.len() > MAX {
        return Err(io::Error::other("te groot"));
    }
    w.write_all(&(data.len() as u32).to_be_bytes())?;
    w.write_all(data)?;
    w.flush()
}
pub fn receive(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let len = u32::from_be_bytes(n) as usize;
    if len > MAX {
        return Err(io::Error::other("te groot"));
    }
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    Ok(data)
}
pub fn extension(data: &[u8]) -> Result<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if data.starts_with(&[255, 216, 255]) {
        Ok("jpg")
    } else {
        Err("Alleen JPEG of PNG".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames() {
        let mut v = vec![];
        send(&mut v, b"abc").unwrap();
        assert_eq!(receive(&mut &v[..]).unwrap(), b"abc");
        assert!(receive(&mut &v[..6]).is_err());
        assert!(receive(&mut &[255u8; 4][..]).is_err());
        assert!(extension(b"not a photo").is_err());
        assert_eq!(extension(b"\x89PNG\r\n\x1a\n").unwrap(), "png");
    }
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.trim_start_matches('v').split('.');
    let result = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    if parts.next().is_some() {
        None
    } else {
        Some(result)
    }
}
fn download(url: &str, max: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    ureq::get(url)
        .timeout(std::time::Duration::from_secs(90))
        .set("User-Agent", "PhotoRelay")
        .call()?
        .into_reader()
        .take(max + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err("size".into());
    }
    Ok(data)
}
pub fn update() -> Result<bool> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ed25519_dalek::{Signature, VerifyingKey};
    let project = "marinusdenbreejen/PhotoRelay";
    let latest = match download(
        &format!("https://api.github.com/repos/{project}/releases/latest"),
        512000,
    ) {
        Ok(bytes) => bytes,
        Err(e)
            if matches!(
                e.downcast_ref::<ureq::Error>(),
                Some(ureq::Error::Status(404, _))
            ) =>
        {
            return Ok(false)
        }
        Err(e) => return Err(e),
    };
    let json: serde_json::Value = serde_json::from_slice(&latest)?;
    let tag = json["tag_name"].as_str().ok_or("tag")?;
    let v = version(tag).ok_or("version")?;
    if v <= version(env!("CARGO_PKG_VERSION")).unwrap() {
        return Ok(false);
    }
    let tag = format!("v{}.{}.{}", v[0], v[1], v[2]);
    let file = if cfg!(target_os = "macos") { "PhotoRelay.dmg" } else if cfg!(windows) {
        "PhotoRelay.exe"
    } else {
        "relay"
    };
    let url = format!("https://github.com/{project}/releases/download/{tag}/{file}");
    let sig = Signature::from_slice(&download(&format!("{url}.sig"), 64)?)?;
    let data = download(&url, 64000000)?;
    let key = STANDARD.decode(
        include_str!("../release.pem.txt")
            .lines()
            .nth(1)
            .ok_or("key")?,
    )?;
    let public = VerifyingKey::from_bytes(key[12..].try_into()?)?;
    let mut message = format!("{tag}/{file}\n").into_bytes();
    message.extend_from_slice(&data);
    public.verify_strict(&message, &sig)?;
    #[cfg(target_os="macos")]
    let path = std::env::current_dir()?.join("PhotoRelay.dmg");
    #[cfg(not(target_os="macos"))]
    let path = std::env::current_exe()?;
    let tmp = path.with_extension("new");
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    out.write_all(&data)?;
    out.sync_all()?;
    drop(out);
    #[cfg(target_os="macos")]
    fs::rename(tmp,path)?;
    #[cfg(target_os="linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
        fs::rename(tmp, path)?;
    }
    #[cfg(windows)]
    {
        let old = path.with_extension("old");
        fs::rename(&path, &old)?;
        if let Err(e) = fs::rename(tmp, &path) {
            fs::rename(old, path)?;
            return Err(e.into());
        }
    }
    Ok(true)
}
