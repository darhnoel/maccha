//! Helpers shared by the corpus-wide integration suites.

#[allow(dead_code)] // used by the golden harness and the strip suite only
pub mod element_groups;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Apply `f` to every item on all available cores and return the results in
/// input order. Workers pull the next index from a shared counter, so a few
/// slow fixtures do not leave the other threads idle.
pub fn par_map<T, R, F>(items: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(items.len());
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { break };
                    let value = f(item);
                    results.lock().unwrap()[index] = Some(value);
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|r| r.expect("every index is visited once"))
        .collect()
}

#[cfg(test)]
mod par_map_tests {
    use super::par_map;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn par_map_preserves_input_order_and_visits_every_item_once() {
        let items: Vec<usize> = (0..257).collect();
        let calls = AtomicUsize::new(0);
        let out = par_map(&items, |n| {
            calls.fetch_add(1, Ordering::Relaxed);
            n * 2
        });
        assert_eq!(out, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!(calls.load(Ordering::Relaxed), items.len());
    }

    #[test]
    fn par_map_handles_empty_input() {
        let out: Vec<u8> = par_map(&[] as &[u8], |b| *b);
        assert!(out.is_empty());
    }
}
