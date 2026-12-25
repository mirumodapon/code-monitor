use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use ignore::WalkBuilder;

use crate::counter::{self, LineCounts};
use crate::language::{self, Language};

const BINARY_SNIFF_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStat {
    pub path: PathBuf,
    pub language: &'static Language,
    pub counts: LineCounts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageStat {
    pub language: &'static Language,
    pub files: u64,
    pub counts: LineCounts,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub files: Vec<FileStat>,
    pub languages: Vec<LanguageStat>,
    pub total: LineCounts,
    pub recounted: usize,
    pub duration: Duration,
}

impl Snapshot {
    pub fn from_files(files: Vec<FileStat>, recounted: usize, duration: Duration) -> Self {
        let mut by_name: HashMap<&'static str, LanguageStat> = HashMap::new();
        for file in &files {
            let entry = by_name.entry(file.language.name).or_insert(LanguageStat {
                language: file.language,
                files: 0,
                counts: LineCounts::default(),
            });
            entry.files += 1;
            entry.counts += file.counts;
        }
        let mut languages: Vec<LanguageStat> = by_name.into_values().collect();
        languages.sort_by(|a, b| {
            b.counts
                .code
                .cmp(&a.counts.code)
                .then(a.language.name.cmp(b.language.name))
        });
        let total = languages
            .iter()
            .fold(LineCounts::default(), |sum, stat| sum + stat.counts);
        Self {
            files,
            languages,
            total,
            recounted,
            duration,
        }
    }

    pub fn file_count(&self) -> u64 {
        self.files.len() as u64
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Fingerprint {
    modified: Option<SystemTime>,
    len: u64,
}

struct CachedFile {
    fingerprint: Fingerprint,
    stat: Option<FileStat>,
}

pub struct Scanner {
    root: PathBuf,
    cache: HashMap<PathBuf, CachedFile>,
}

impl Scanner {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            cache: HashMap::new(),
        }
    }

    pub fn scan(&mut self) -> Snapshot {
        let started = Instant::now();
        let mut stale = Vec::new();
        let mut next_cache = HashMap::with_capacity(self.cache.len());

        for (path, language, fingerprint) in self.walk() {
            match self.cache.remove(&path) {
                Some(cached) if cached.fingerprint == fingerprint => {
                    next_cache.insert(path, cached);
                }
                _ => stale.push((path, language, fingerprint)),
            }
        }

        let recounted = stale.len();
        for (path, cached) in count_in_parallel(stale) {
            next_cache.insert(path, cached);
        }
        self.cache = next_cache;

        let mut files: Vec<FileStat> = self.cache.values().filter_map(|cached| cached.stat.clone()).collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Snapshot::from_files(files, recounted, started.elapsed())
    }

    fn walk(&self) -> Vec<(PathBuf, &'static Language, Fingerprint)> {
        WalkBuilder::new(&self.root)
            .build()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
            .filter_map(|entry| {
                let language = language::detect(entry.path())?;
                let metadata = entry.metadata().ok()?;
                let fingerprint = Fingerprint {
                    modified: metadata.modified().ok(),
                    len: metadata.len(),
                };
                Some((entry.into_path(), language, fingerprint))
            })
            .collect()
    }
}

fn count_in_parallel(stale: Vec<(PathBuf, &'static Language, Fingerprint)>) -> Vec<(PathBuf, CachedFile)> {
    if stale.is_empty() {
        return Vec::new();
    }
    let workers = thread::available_parallelism().map_or(4, |n| n.get());
    let chunk_size = stale.len().div_ceil(workers);
    thread::scope(|scope| {
        let handles: Vec<_> = stale
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|(path, language, fingerprint)| {
                            let stat = count_file(path, language);
                            let cached = CachedFile {
                                fingerprint: *fingerprint,
                                stat,
                            };
                            (path.clone(), cached)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect()
    })
}

fn count_file(path: &Path, language: &'static Language) -> Option<FileStat> {
    let bytes = fs::read(path).ok()?;
    if bytes[..bytes.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
        return None;
    }
    let source = String::from_utf8_lossy(&bytes);
    Some(FileStat {
        path: path.to_path_buf(),
        language,
        counts: counter::count(&source, language),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{PYTHON, RUST};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("code-monitor-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, relative: &str, contents: &str) {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn aggregates_files_per_language_sorted_by_code() {
        let dir = TempDir::new("aggregate");
        dir.write("a.rs", "fn a() {}\n");
        dir.write("src/b.rs", "// b\nfn b() {}\n");
        dir.write("tool.py", "x = 1\ny = 2\nz = 3\n");
        dir.write("README.txt", "ignored\n");

        let snapshot = Scanner::new(dir.0.clone()).scan();

        assert_eq!(snapshot.file_count(), 3);
        assert_eq!(snapshot.languages[0].language, &PYTHON);
        assert_eq!(snapshot.languages[1].language, &RUST);
        assert_eq!(snapshot.languages[1].files, 2);
        assert_eq!(snapshot.languages[1].counts.comment, 1);
        assert_eq!(snapshot.total.code, 5);
    }

    #[test]
    fn rescan_only_recounts_changed_files_and_drops_deleted_ones() {
        let dir = TempDir::new("rescan");
        dir.write("a.rs", "fn a() {}\n");
        dir.write("b.rs", "fn b() {}\n");
        let mut scanner = Scanner::new(dir.0.clone());
        assert_eq!(scanner.scan().recounted, 2);

        dir.write("a.rs", "fn a() {}\nfn c() {}\n");
        fs::remove_file(dir.0.join("b.rs")).unwrap();
        let snapshot = scanner.scan();

        assert_eq!(snapshot.recounted, 1);
        assert_eq!(snapshot.file_count(), 1);
        assert_eq!(snapshot.total.code, 2);
    }

    #[test]
    fn respects_gitignore() {
        let dir = TempDir::new("gitignore");
        fs::create_dir_all(dir.0.join(".git")).unwrap();
        dir.write(".gitignore", "target/\n");
        dir.write("target/gen.rs", "fn generated() {}\n");
        dir.write("main.rs", "fn main() {}\n");

        let snapshot = Scanner::new(dir.0.clone()).scan();

        assert_eq!(snapshot.file_count(), 1);
    }

    #[test]
    fn skips_binary_files() {
        let dir = TempDir::new("binary");
        dir.write("blob.rs", "fn a() {}\0\0");

        assert_eq!(Scanner::new(dir.0.clone()).scan().file_count(), 0);
    }
}
