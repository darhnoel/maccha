//! Build the `FontSet` a `Fonts(...)` argument describes, and reuse it.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mermaidrs::text::FontSet;

/// The most font sets kept; the oldest-used is dropped to make room.
const CACHE_CAPACITY: usize = 8;

/// Font sets built so far (cache misses), for the `test-hooks` counter.
static BUILDS: AtomicUsize = AtomicUsize::new(0);

/// Most recently used last. Building a set scans the system fonts (about
/// 80 ms), so a `Fonts` value reused across calls must not pay that each time.
static CACHE: Mutex<Vec<(Key, Arc<FontSet>)>> = Mutex::new(Vec::new());

#[cfg(feature = "test-hooks")]
pub(crate) fn builds() -> usize {
    BUILDS.load(Ordering::SeqCst)
}

/// What decides the built set: the system flag, the paths, and each data blob
/// by length and hash. The files and directories are read when the set is
/// built, so a font changed on disk afterwards is not seen until the entry is
/// evicted.
#[derive(Clone, PartialEq, Eq)]
struct Key {
    system: bool,
    files: Vec<String>,
    dirs: Vec<String>,
    data: Vec<(usize, u64)>,
}

/// A font spec that owns its bytes, so it can move into the GIL-released section.
pub(crate) struct OwnedFonts {
    pub(crate) system: bool,
    pub(crate) files: Vec<String>,
    pub(crate) dirs: Vec<String>,
    pub(crate) data: Vec<Vec<u8>>,
}

impl OwnedFonts {
    fn key(&self) -> Key {
        Key {
            system: self.system,
            files: self.files.clone(),
            dirs: self.dirs.clone(),
            data: self
                .data
                .iter()
                .map(|blob| {
                    let mut hasher = DefaultHasher::new();
                    blob.hash(&mut hasher);
                    (blob.len(), hasher.finish())
                })
                .collect(),
        }
    }

    fn build(self) -> Arc<FontSet> {
        BUILDS.fetch_add(1, Ordering::SeqCst);
        let mut builder = FontSet::builder().system_fonts(self.system);
        for dir in &self.dirs {
            builder = builder.add_font_dir(dir);
        }
        for file in &self.files {
            builder = builder.add_font_file(file);
        }
        for data in self.data {
            builder = builder.add_font_data(data);
        }
        Arc::new(builder.build())
    }

    /// The set to render with. `None`, and a spec that asks for nothing beyond
    /// the defaults, share the process-wide default set (and its on-disk face
    /// cache); anything else is built once and cached by spec. The bundled
    /// font stays on.
    pub(crate) fn into_set(fonts: Option<Self>) -> Arc<FontSet> {
        let Some(spec) = fonts else {
            return FontSet::default_set();
        };
        if spec.system && spec.files.is_empty() && spec.dirs.is_empty() && spec.data.is_empty() {
            return FontSet::default_set();
        }
        let key = spec.key();
        // The lock is held while building, so two threads asking for the same
        // new spec build it once. A poisoned lock only means a panic elsewhere
        // while it was held; the list is still consistent.
        let mut cache = CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(at) = cache.iter().position(|(cached, _)| *cached == key) {
            let entry = cache.remove(at);
            let set = entry.1.clone();
            cache.push(entry);
            return set;
        }
        let set = spec.build();
        if cache.len() >= CACHE_CAPACITY {
            cache.remove(0);
        }
        cache.push((key, set.clone()));
        set
    }
}
