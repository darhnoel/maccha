//! The per-thread font scope: which [`FontSet`] layout measures with, and
//! where the warnings of the current render go.
//!
//! Layout code is deep and does not take a font parameter, so each public
//! render entry point opens a scope with [`with_font_set`] and the text code
//! reads it back with [`current_font_set`]. Scopes nest and are per thread.

use std::cell::RefCell;
use std::sync::Arc;

use crate::text::fonts::FontSet;
use crate::warnings::RenderWarning;

struct Scope {
    fonts: Arc<FontSet>,
    warnings: Vec<RenderWarning>,
}

thread_local! {
    static SCOPES: RefCell<Vec<Scope>> = const { RefCell::new(Vec::new()) };
}

/// Pops the scope it pushed, also when `f` unwinds.
struct PopOnDrop;

impl Drop for PopOnDrop {
    fn drop(&mut self) {
        SCOPES.with(|scopes| scopes.borrow_mut().pop());
    }
}

/// Run `f` with `fonts` as the font set for all text measurement on this
/// thread, and return its result with the warnings recorded inside.
///
/// Scopes nest. When an inner scope ends, its warnings are returned by the
/// inner call and also recorded in the enclosing scope (deduplicated), so
/// `with_font_set(set, || render_with_options(..))` returns the render's
/// warnings. Other threads are not affected.
pub fn with_font_set<R>(fonts: Arc<FontSet>, f: impl FnOnce() -> R) -> (R, Vec<RenderWarning>) {
    SCOPES.with(|scopes| {
        scopes.borrow_mut().push(Scope {
            fonts,
            warnings: Vec::new(),
        })
    });
    let guard = PopOnDrop;
    let result = f();
    let warnings = SCOPES.with(|scopes| {
        scopes
            .borrow_mut()
            .last_mut()
            .map(|scope| std::mem::take(&mut scope.warnings))
            .unwrap_or_default()
    });
    drop(guard);
    for warning in &warnings {
        record_warning(warning.clone());
    }
    (result, warnings)
}

/// The innermost scope's font set, else [`FontSet::default_set`].
pub(crate) fn current_font_set() -> Arc<FontSet> {
    SCOPES
        .with(|scopes| scopes.borrow().last().map(|scope| Arc::clone(&scope.fonts)))
        .unwrap_or_else(FontSet::default_set)
}

/// Record a warning in the innermost scope, once per `(text, script)`.
/// Without a scope this does nothing.
pub(crate) fn record_warning(warning: RenderWarning) {
    SCOPES.with(|scopes| {
        let mut scopes = scopes.borrow_mut();
        let Some(scope) = scopes.last_mut() else {
            return;
        };
        if !scope.warnings.iter().any(|seen| same_key(seen, &warning)) {
            scope.warnings.push(warning);
        }
    });
}

fn same_key(a: &RenderWarning, b: &RenderWarning) -> bool {
    match (a, b) {
        (
            RenderWarning::MissingGlyphs { text, script, .. },
            RenderWarning::MissingGlyphs {
                text: other_text,
                script: other_script,
                ..
            },
        ) => text == other_text && script == other_script,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::fonts::FontSet;
    use crate::warnings::RenderWarning;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn set_from(dir: &str) -> Arc<FontSet> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir);
        Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(dir)
                .build(),
        )
    }

    fn missing(text: &str, script: &str) -> RenderWarning {
        RenderWarning::MissingGlyphs {
            text: text.to_string(),
            script: script.to_string(),
            element_id: None,
        }
    }

    #[test]
    fn nested_scopes_restore_outer_set() {
        let outer = set_from("tests/fonts/NotoSans");
        let inner = set_from("tests/fonts/NotoSansThai");
        assert!(Arc::ptr_eq(&current_font_set(), &FontSet::default_set()));
        let ((), _) = with_font_set(Arc::clone(&outer), || {
            assert!(Arc::ptr_eq(&current_font_set(), &outer));
            let ((), _) = with_font_set(Arc::clone(&inner), || {
                assert!(Arc::ptr_eq(&current_font_set(), &inner));
            });
            assert!(Arc::ptr_eq(&current_font_set(), &outer));
        });
        assert!(Arc::ptr_eq(&current_font_set(), &FontSet::default_set()));
    }

    #[test]
    fn scope_is_restored_after_a_panic() {
        let set = set_from("tests/fonts/NotoSans");
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_font_set(set, || panic!("boom"))
        }));
        assert!(caught.is_err());
        assert!(Arc::ptr_eq(&current_font_set(), &FontSet::default_set()));
    }

    #[test]
    fn warnings_are_collected_per_scope_and_deduplicated() {
        // Without a scope, recording is a silent no-op.
        record_warning(missing("ignored", "Khmer"));
        let set = set_from("tests/fonts/NotoSans");
        let (inner_warnings, outer_warnings) = with_font_set(Arc::clone(&set), || {
            record_warning(missing("សួស្តី", "Khmer"));
            record_warning(missing("សួស្តី", "Khmer"));
            record_warning(missing("សួស្តី", "Thai"));
            let ((), inner) = with_font_set(Arc::clone(&set), || {
                record_warning(missing("ไทย", "Thai"));
                record_warning(missing("ไทย", "Thai"));
                record_warning(missing("សួស្តី", "Khmer"));
            });
            inner
        });
        assert_eq!(
            inner_warnings,
            [missing("ไทย", "Thai"), missing("សួស្តី", "Khmer")]
        );
        assert_eq!(
            outer_warnings,
            [
                missing("សួស្តី", "Khmer"),
                missing("សួស្តី", "Thai"),
                missing("ไทย", "Thai"),
            ],
            "the inner scope's warnings reach the outer scope too"
        );
        let ((), fresh) = with_font_set(set, || {});
        assert!(fresh.is_empty(), "a new scope starts with no warnings");
    }

    #[test]
    fn scopes_on_different_threads_do_not_mix() {
        let a = set_from("tests/fonts/NotoSans");
        let b = set_from("tests/fonts/NotoSansThai");
        let spawn = |set: Arc<FontSet>, expected: &'static str| {
            std::thread::spawn(move || {
                for _ in 0..200 {
                    let (families, _) =
                        with_font_set(Arc::clone(&set), || current_font_set().families());
                    assert_eq!(families, [expected]);
                    std::thread::yield_now();
                }
            })
        };
        let ta = spawn(a, "Noto Sans");
        let tb = spawn(b, "Noto Sans Thai");
        ta.join().unwrap();
        tb.join().unwrap();
    }
}
