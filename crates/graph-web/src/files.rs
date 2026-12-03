//! The notebooks folder: where the REPL reads and writes `.notebook` files (the format of
//! `graph_syntax::notebook`, as the examples are stored).
//!
//! The folder is `--notebooks DIR`, else `GRAPH_NOTEBOOKS`, else `~/notebooks`; it is made
//! when it is missing. The server listens on every address, so what a request may name is
//! narrow:
//!
//! - a plain file name ending in `.notebook`, in the folder itself: no separators, no `..`,
//!   not hidden (no leading `.`), letters, digits, spaces and `_ - . ( ) + ,` only, at most
//!   `MAX_NAME` bytes;
//! - a regular file: a symbolic link is neither read nor written, nor followed (opened with
//!   `O_NOFOLLOW`);
//! - at most `MAX_NOTEBOOK` bytes, read or written;
//! - written whole or not at all: to a hidden temporary file in the folder, flushed, then
//!   renamed over the name, so a crash never leaves half a file.
//!
//! A file's version is its modified time and size (`modified`, an opaque token): a save that
//! names the version it opened is refused with "changed on disk" when the file is another
//! now, and a save of a new name is refused when the name is taken, unless `overwrite` is
//! given (the page asks first).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

/// The largest notebook read or written, in bytes.
pub const MAX_NOTEBOOK: usize = 512 * 1024;
/// The longest file name, in bytes.
pub const MAX_NAME: usize = 120;
/// The most files a listing gives.
pub const MAX_LISTED: usize = 2000;

/// The notebooks folder.
pub struct Notebooks {
    dir: PathBuf,
    /// One save at a time: the check of the version and the rename are one step.
    writing: Mutex<()>,
}

/// A notebook of the folder, as the Open list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// Milliseconds since 1970.
    pub modified_ms: u64,
    /// The version token a save names (`Notebooks::write`).
    pub modified: String,
    pub size: u64,
}

/// Why a file was not read or written.
#[derive(Debug, PartialEq, Eq)]
pub enum FileError {
    /// The name or the file is not one the folder gives (a message saying why).
    Refused(String),
    NotFound(String),
    TooLarge(String),
    /// The file changed on disk since the version given was opened (its version now).
    Changed(String),
    /// The name is taken and no version was given (its version now).
    Exists(String),
    Io(String),
}

impl FileError {
    /// The HTTP status of the answer.
    pub fn status(&self) -> u16 {
        match self {
            FileError::Refused(_) => 400,
            FileError::NotFound(_) => 404,
            FileError::TooLarge(_) => 413,
            FileError::Changed(_) | FileError::Exists(_) => 409,
            FileError::Io(_) => 500,
        }
    }

    pub fn message(&self) -> String {
        match self {
            FileError::Refused(m) | FileError::NotFound(m) | FileError::TooLarge(m) | FileError::Io(m) => m.clone(),
            FileError::Changed(_) => "changed on disk since it was opened".into(),
            FileError::Exists(_) => "a notebook of that name is already in the folder".into(),
        }
    }
}

/// Whether `name` is a name the folder gives: `Err` says why not.
pub fn check_name(name: &str) -> Result<(), FileError> {
    let refuse = |why: &str| {
        Err(FileError::Refused(format!(
            "{why}: a notebook is named as a plain file in the notebooks folder, such as trip.notebook (not {name:?})"
        )))
    };
    if name.contains(['/', '\\', '\0']) {
        return refuse("no folders");
    }
    if name.starts_with('.') {
        return refuse("no hidden files");
    }
    let Some(stem) = name.strip_suffix(".notebook") else {
        return refuse("the name ends with .notebook");
    };
    if stem.trim().is_empty() {
        return refuse("the name has something before .notebook");
    }
    if name.len() > MAX_NAME {
        return refuse(&format!("at most {MAX_NAME} bytes"));
    }
    if name.contains("..") {
        return refuse("no `..`");
    }
    if name != name.trim() {
        return refuse("no spaces at the ends");
    }
    if !name.chars().all(|c| c.is_alphanumeric() || " _-.()+,".contains(c)) {
        return refuse("letters, digits, spaces and _ - . ( ) + , only");
    }
    Ok(())
}

/// A file's version token and its time in milliseconds.
fn version(m: &fs::Metadata) -> (String, u64) {
    let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
    (format!("{}-{}", t.as_nanos(), m.len()), t.as_millis() as u64)
}

/// The temporary files' numbers.
static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

impl Notebooks {
    /// The folder at `dir`, made when it is missing.
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Notebooks> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        let dir = dir.canonicalize()?;
        if !dir.is_dir() {
            return Err(io::Error::other(format!("{} is not a folder", dir.display())));
        }
        Ok(Notebooks { dir, writing: Mutex::new(()) })
    }

    /// The folder `graph-web`'s command line or environment names: `--notebooks DIR` (or
    /// `--notebooks=DIR`, taken out of `args`), else `GRAPH_NOTEBOOKS`, else `~/notebooks`.
    pub fn dir_from(args: &mut Vec<String>, env: Option<String>, home: Option<PathBuf>) -> Option<PathBuf> {
        let mut flag = None;
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--notebooks" && i + 1 < args.len() {
                flag = Some(args.remove(i + 1));
                args.remove(i);
            } else if let Some(v) = args[i].strip_prefix("--notebooks=") {
                flag = Some(v.to_string());
                args.remove(i);
            } else {
                i += 1;
            }
        }
        flag.or(env.filter(|e| !e.is_empty()))
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join("notebooks")))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The notebooks in the folder, the newest first: regular files whose names the folder
    /// gives (no links, no hidden files, no folders).
    pub fn list(&self) -> Result<Vec<Entry>, FileError> {
        let rd = fs::read_dir(&self.dir).map_err(|e| FileError::Io(format!("the folder cannot be read: {e}")))?;
        let mut out = Vec::new();
        for e in rd.flatten() {
            let Ok(name) = e.file_name().into_string() else { continue };
            if check_name(&name).is_err() {
                continue;
            }
            // (`DirEntry::metadata` does not follow a link)
            let Ok(m) = e.metadata() else { continue };
            if !m.file_type().is_file() {
                continue;
            }
            let (modified, modified_ms) = version(&m);
            out.push(Entry { name, modified_ms, modified, size: m.len() });
            if out.len() >= MAX_LISTED {
                break;
            }
        }
        out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.name.cmp(&b.name)));
        Ok(out)
    }

    /// The file's metadata, when it is there: `Refused` when it is no regular file.
    fn existing(&self, name: &str) -> Result<Option<fs::Metadata>, FileError> {
        match fs::symlink_metadata(self.dir.join(name)) {
            Ok(m) if m.file_type().is_symlink() => Err(FileError::Refused(format!("{name} is a link: links are not followed"))),
            Ok(m) if !m.file_type().is_file() => Err(FileError::Refused(format!("{name} is not a file"))),
            Ok(m) => Ok(Some(m)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(FileError::Io(format!("{name}: {e}"))),
        }
    }

    /// A notebook's text and its version.
    pub fn read(&self, name: &str) -> Result<(String, String), FileError> {
        check_name(name)?;
        let too_large = || FileError::TooLarge(format!("{name} is over {} KiB", MAX_NOTEBOOK / 1024));
        match self.existing(name)? {
            None => return Err(FileError::NotFound(format!("no notebook {name} in the folder"))),
            Some(m) if m.len() as usize > MAX_NOTEBOOK => return Err(too_large()),
            Some(_) => {}
        }
        let mut f = open_nofollow(&self.dir.join(name)).map_err(|e| FileError::Io(format!("{name}: {e}")))?;
        let m = f.metadata().map_err(|e| FileError::Io(format!("{name}: {e}")))?;
        if !m.file_type().is_file() {
            return Err(FileError::Refused(format!("{name} is not a file")));
        }
        let mut bytes = Vec::new();
        (&mut f).take(MAX_NOTEBOOK as u64 + 1).read_to_end(&mut bytes).map_err(|e| FileError::Io(format!("{name}: {e}")))?;
        if bytes.len() > MAX_NOTEBOOK {
            return Err(too_large());
        }
        let text = String::from_utf8(bytes).map_err(|_| FileError::Refused(format!("{name} is not UTF-8 text")))?;
        Ok((text, version(&m).0))
    }

    /// Writes a notebook's text whole (a temporary file renamed over the name) and gives its
    /// new version. `opened`: the version the page opened (`None` for a name it has not
    /// opened); `overwrite`: write whatever is there.
    pub fn write(&self, name: &str, text: &str, opened: Option<&str>, overwrite: bool) -> Result<String, FileError> {
        check_name(name)?;
        if text.len() > MAX_NOTEBOOK {
            return Err(FileError::TooLarge(format!("the notebook is over {} KiB", MAX_NOTEBOOK / 1024)));
        }
        let _one = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = self.existing(name)? {
            let now = version(&m).0;
            match opened {
                _ if overwrite => {}
                None => return Err(FileError::Exists(now)),
                Some(v) if v != now => return Err(FileError::Changed(now)),
                Some(_) => {}
            }
        }
        let tmp = self.dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), NEXT_TMP.fetch_add(1, Ordering::SeqCst)));
        let written = (|| -> io::Result<()> {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            fs::rename(&tmp, self.dir.join(name))?;
            // (the rename itself kept: the folder flushed)
            if let Ok(d) = File::open(&self.dir) {
                let _ = d.sync_all();
            }
            Ok(())
        })();
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(FileError::Io(format!("{name} could not be written: {e}")));
        }
        match self.existing(name)? {
            Some(m) => Ok(version(&m).0),
            None => Err(FileError::Io(format!("{name} is gone after writing it"))),
        }
    }
}

/// Opens a file for reading, refusing a link at the last step of its path.
fn open_nofollow(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW);
    }
    o.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for ok in ["trip.notebook", "My trip (2).notebook", "a.b.notebook", "été.notebook"] {
            assert!(check_name(ok).is_ok(), "{ok}");
        }
        for bad in [
            "../x.notebook", "a/b.notebook", "a\\b.notebook", "x.txt", ".x.notebook", ".notebook", " .notebook",
            "..notebook", "a..b.notebook", "x.notebook ", "x\n.notebook", "x:y.notebook", "", "x.notebook/",
        ] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        assert!(check_name(&format!("{}.notebook", "a".repeat(MAX_NAME))).is_err());
    }

    #[test]
    fn the_folder_is_the_flag_else_the_environment_else_home() {
        let home = Some(PathBuf::from("/home/u"));
        let mut args = vec!["0.0.0.0:1".to_string(), "--notebooks".into(), "/n".into()];
        assert_eq!(Notebooks::dir_from(&mut args, Some("/e".into()), home.clone()), Some(PathBuf::from("/n")));
        assert_eq!(args, ["0.0.0.0:1"]);
        let mut args = vec!["--notebooks=/m".to_string()];
        assert_eq!(Notebooks::dir_from(&mut args, None, home.clone()), Some(PathBuf::from("/m")));
        assert!(args.is_empty());
        assert_eq!(Notebooks::dir_from(&mut vec![], Some("/e".into()), home.clone()), Some(PathBuf::from("/e")));
        assert_eq!(Notebooks::dir_from(&mut vec![], None, home), Some(PathBuf::from("/home/u/notebooks")));
        assert_eq!(Notebooks::dir_from(&mut vec![], None, None), None);
    }
}
