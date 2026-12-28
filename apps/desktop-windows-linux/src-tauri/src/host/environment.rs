use std::ffi::{OsStr, OsString};

use kaeso_instances::paths::CONFIG_DIR_VAR;

use crate::text::Locale;

const LANGUAGE_VAR: &str = "KAESO_LANG";
const APPDIR: &str = "APPDIR";

// What an AppImage's launcher sets for the libraries it carries, whatever the value: kaeso and docker are programs of the
// system and must load and find the system's.
const OF_THE_APPIMAGE: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "APPIMAGE_EXTRACT_AND_RUN",
    "ARGV0",
    "OWD",
    "GSETTINGS_SCHEMA_DIR",
];
const OF_ITS_LIBRARIES: [&str; 5] = ["GTK_", "GDK_", "GIO_", "GST_", "WEBKIT_"];

// The variables kaeso and everything it starts get: the person's own, without what this app or its AppImage added.
pub fn clean(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    locale: Locale,
) -> Vec<(OsString, OsString)> {
    let vars: Vec<(OsString, OsString)> = vars.into_iter().collect();
    let appdir = vars
        .iter()
        .find(|(name, value)| name == APPDIR && !value.is_empty())
        .map(|(_, value)| value.clone());
    let mut kept: Vec<(OsString, OsString)> = vars
        .into_iter()
        .filter(|(name, _)| !steers_kaeso(name))
        .filter_map(|(name, value)| match &appdir {
            Some(appdir) => outside(&name, value, appdir).map(|value| (name, value)),
            None => Some((name, value)),
        })
        .collect();
    kept.push((LANGUAGE_VAR.into(), locale.tag().into()));
    kept
}

// The app names the instance, the language and everything else itself; only the folder both keep the list in stays the
// person's choice.
fn steers_kaeso(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    name.starts_with("KAESO_") && name != CONFIG_DIR_VAR
}

fn outside(name: &OsStr, value: OsString, appdir: &OsStr) -> Option<OsString> {
    let known = name.to_string_lossy();
    if OF_THE_APPIMAGE.contains(&known.as_ref())
        || OF_ITS_LIBRARIES
            .iter()
            .any(|prefix| known.starts_with(prefix))
    {
        return None;
    }
    let text = value.to_string_lossy();
    let appdir = appdir.to_string_lossy();
    let root = appdir.trim_end_matches('/');
    let inside =
        |entry: &str| entry == root || entry.strip_prefix(root).is_some_and(|r| r.starts_with('/'));
    if !text.split(':').any(inside) {
        return Some(value);
    }
    // An empty entry would mean the current folder, and the launcher leaves one behind when the variable was unset.
    let own: Vec<&str> = text
        .split(':')
        .filter(|entry| !entry.is_empty() && !inside(entry))
        .collect();
    (!own.is_empty()).then(|| own.join(":").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(vars: &[(&str, &str)]) -> Vec<(String, String)> {
        clean(
            vars.iter().map(|(name, value)| (name.into(), value.into())),
            Locale::De,
        )
        .into_iter()
        .map(|(name, value)| (name.into_string().unwrap(), value.into_string().unwrap()))
        .collect()
    }

    fn pairs(vars: &[(&str, &str)]) -> Vec<(String, String)> {
        vars.iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn nothing_of_an_appimage_reaches_the_command() {
        let mount = "/tmp/.mount_KaesoAbC123";
        let under = |rest: &str| format!("{mount}{rest}");
        let kept = cleaned(&[
            ("APPDIR", mount),
            ("APPIMAGE", "/home/ada/Kaeso.AppImage"),
            ("ARGV0", "./Kaeso.AppImage"),
            ("OWD", "/home/ada"),
            (
                "LD_LIBRARY_PATH",
                &format!("{0}/usr/lib/:{0}/usr/lib/x86_64-linux-gnu/:", mount),
            ),
            (
                "PATH",
                &format!("{}:/usr/local/bin:/usr/bin", under("/usr/bin/")),
            ),
            (
                "XDG_DATA_DIRS",
                &format!("{}:/usr/share:{}", under("/usr/share"), under("")),
            ),
            ("PYTHONHOME", &under("/usr")),
            ("GTK_THEME", "Adwaita:dark"),
            ("GTK_PATH", &under("/usr/lib/gtk-3.0")),
            ("GDK_BACKEND", "x11"),
            (
                "GDK_PIXBUF_MODULE_FILE",
                &under("/usr/lib/gdk-pixbuf/loaders.cache"),
            ),
            ("GIO_EXTRA_MODULES", &under("/usr/lib/gio/modules")),
            ("GST_PLUGIN_PATH", "/opt/gst"),
            (
                "GSETTINGS_SCHEMA_DIR",
                &under("/usr/share/glib-2.0/schemas"),
            ),
            ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
            ("HOME", "/home/ada"),
            ("NEIGHBOUR", "/tmp/.mount_KaesoAbC1234/usr"),
        ]);
        assert_eq!(
            kept,
            pairs(&[
                ("PATH", "/usr/local/bin:/usr/bin"),
                ("XDG_DATA_DIRS", "/usr/share"),
                ("HOME", "/home/ada"),
                ("NEIGHBOUR", "/tmp/.mount_KaesoAbC1234/usr"),
                ("KAESO_LANG", "de"),
            ])
        );
        assert!(
            kept.iter().all(|(_, value)| !value.contains(&under("/"))),
            "{kept:?}"
        );
    }

    #[test]
    fn a_library_path_the_person_set_stays() {
        assert_eq!(
            cleaned(&[
                ("APPDIR", "/tmp/.mount_K/"),
                ("LD_LIBRARY_PATH", "/tmp/.mount_K/usr/lib:/opt/cuda/lib"),
            ]),
            pairs(&[("LD_LIBRARY_PATH", "/opt/cuda/lib"), ("KAESO_LANG", "de")])
        );
    }

    #[test]
    fn without_an_appimage_the_persons_own_variables_stay_as_they_are() {
        let own = [
            ("PATH", "/usr/bin::/bin"),
            ("GTK_THEME", "Adwaita"),
            ("DOCKER_HOST", "unix:///run/user/1000/docker.sock"),
            ("DOCKER_CONTEXT", "rootless"),
            ("KAESO_CONFIG_DIR", "/home/ada/kaeso"),
        ];
        let mut expected = pairs(&own);
        expected.push(("KAESO_LANG".to_owned(), "de".to_owned()));
        assert_eq!(cleaned(&own), expected);
    }

    #[test]
    fn a_variable_that_steers_the_command_never_wins_over_what_the_app_asked_for() {
        assert_eq!(
            cleaned(&[
                ("KAESO_INSTANCE", "work"),
                ("KAESO_LANG", "zh"),
                ("Kaeso_Api_Key", "sk-kso-1"),
            ]),
            pairs(&[("KAESO_LANG", "de")])
        );
    }
}
