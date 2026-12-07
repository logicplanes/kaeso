use std::path::{Path, PathBuf};

const FALLBACK: &str = "download";

// A name from a page is never a path: only its last part counts, and one that would hide the file or climb a folder is replaced.
pub fn file_name(suggested: &str) -> String {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let clean = clean.trim().trim_matches('.').trim();
    if clean.is_empty() {
        FALLBACK.to_owned()
    } else {
        clean.to_owned()
    }
}

pub fn destination(folder: &Path, suggested: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let name = file_name(suggested);
    let first = folder.join(&name);
    if !taken(&first) {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem.to_owned(), format!(".{extension}")),
        _ => (name.clone(), String::new()),
    };
    (1u32..)
        .map(|n| folder.join(format!("{stem} ({n}){extension}")))
        .find(|path| !taken(path))
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_keeps_its_name_in_the_downloads_folder() {
        assert_eq!(
            destination(Path::new("/home/owner/Downloads"), "usage.csv", |_| false),
            Path::new("/home/owner/Downloads/usage.csv")
        );
    }

    #[test]
    fn a_second_download_of_the_same_name_is_numbered_not_overwritten() {
        let folder = Path::new("/home/owner/Downloads");
        let taken = |path: &Path| path.ends_with("usage.csv") || path.ends_with("usage (1).csv");
        assert_eq!(
            destination(folder, "usage.csv", taken),
            folder.join("usage (2).csv")
        );
        assert_eq!(
            destination(folder, "LICENSE", |path: &Path| path.ends_with("LICENSE")),
            folder.join("LICENSE (1)")
        );
    }

    #[test]
    fn a_name_from_a_page_never_leaves_the_folder() {
        assert_eq!(file_name("../../.ssh/authorized_keys"), "authorized_keys");
        assert_eq!(file_name("C:\\Windows\\system.ini"), "system.ini");
        assert_eq!(file_name(".."), "download");
        assert_eq!(file_name(""), "download");
        assert_eq!(file_name(".profile"), "profile");
        assert_eq!(file_name("a<b>:c\n.txt"), "abc.txt");
    }
}
