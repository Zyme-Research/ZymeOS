//! `file://` URIs and `text/uri-list` (RFC 2483), the one way Zyme reads
//! and writes them: what a drag between programs carries, what the desktop
//! offers and takes, and what the thumbnail cache is named by.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A local path as a `file://` URI: every byte but unreserved ones and `/`
/// is `%XX`-escaped, so spaces, `%`, `#` and non-UTF-8 names survive the
/// trip back through [`local_path`]. That's also the freedesktop thumbnail
/// spec's form, whose MD5 names the cached file. On Windows `C:\a` becomes
/// `file:///C:/a`.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    #[cfg(unix)]
    let bytes = std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).to_vec();
    #[cfg(not(unix))]
    let bytes = format!("/{}", path.to_string_lossy().replace('\\', "/")).into_bytes();
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// `text/uri-list` to local paths: `#` lines are comments, and only `file:`
/// URIs on this machine count ([`local_path`]). A browser's `https://`
/// links are left out.
pub fn uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(local_path)
        .collect()
}

/// A `file:` URI on this machine (no host, or `localhost`) as its path, with
/// `%XX` unescaped ([`unescape`]); nothing for any other URI, or one whose
/// path isn't absolute.
pub fn local_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file:")?;
    let path = match rest.strip_prefix("//") {
        Some(after) => {
            let at = after.find('/')?;
            let (host, path) = after.split_at(at);
            if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
                return None;
            }
            path
        }
        None => rest,
    };
    path.starts_with('/').then(|| PathBuf::from(unescape(path)))
}

/// A URI's `%XX` escapes undone, an invalid one left as it is. The bytes are
/// the name as it is on Unix, even when they aren't UTF-8; elsewhere,
/// where names are Unicode, invalid UTF-8 is replaced.
pub fn unescape(text: &str) -> OsString {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        let hex = |at: usize| bytes.get(at).and_then(|b| char::from(*b).to_digit(16));
        match (byte, hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            _ => {
                out.push(byte);
                i += 1;
            }
        }
    }
    #[cfg(unix)]
    {
        std::os::unix::ffi::OsStringExt::from_vec(out)
    }
    #[cfg(not(unix))]
    {
        OsString::from(String::from_utf8_lossy(&out).into_owned())
    }
}
