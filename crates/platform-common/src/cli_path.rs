//! The user's `Path` value on Windows (`HKCU\Environment`) as text: `;`-separated folders, compared
//! without case and without a trailing backslash. Portable so it is tested everywhere; the registry
//! and the broadcast are in `platform-windows`.

fn same(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches('\\').eq_ignore_ascii_case(b.trim().trim_end_matches('\\'))
}

pub fn has_entry(path: &str, folder: &str) -> bool {
    path.split(';').any(|e| !e.trim().is_empty() && same(e, folder))
}

/// `path` with `folder` at the end, unless it is there already.
pub fn add_entry(path: &str, folder: &str) -> String {
    if has_entry(path, folder) {
        return path.to_string();
    }
    let path = path.trim_end_matches(';');
    if path.is_empty() {
        folder.to_string()
    } else {
        format!("{path};{folder}")
    }
}

/// `path` without `folder`; every other entry stays as it was.
pub fn remove_entry(path: &str, folder: &str) -> String {
    path.split(';').filter(|e| !same(e, folder)).collect::<Vec<_>>().join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_once_and_removes_only_its_own_entry() {
        let folder = r"C:\Program Files\Muesli";
        let path = r"C:\Windows;C:\Tools\";
        let added = add_entry(path, folder);
        assert_eq!(added, r"C:\Windows;C:\Tools\;C:\Program Files\Muesli");
        assert_eq!(add_entry(&added, r"c:\program files\muesli\"), added);
        assert!(has_entry(&added, folder));
        assert_eq!(remove_entry(&added, folder), path);
        assert_eq!(remove_entry(path, folder), path);
        assert_eq!(add_entry("", folder), folder);
    }
}
