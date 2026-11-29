//! Text segmentation with `icu_segmenter`.

use icu_segmenter::GraphemeClusterSegmenter;

/// Extended grapheme cluster boundaries as byte offsets, including 0 and
/// `text.len()`. An empty string gives `[0]`.
pub(crate) fn grapheme_boundaries(text: &str) -> Vec<usize> {
    GraphemeClusterSegmenter::new().segment_str(text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapheme_boundaries_include_both_ends() {
        assert_eq!(grapheme_boundaries(""), [0]);
        assert_eq!(grapheme_boundaries("ab"), [0, 1, 2]);
        // e + combining acute is one cluster; the emoji with its skin tone
        // modifier is another.
        assert_eq!(grapheme_boundaries("e\u{301}👍🏽"), [0, 3, 11]);
        // Khmer: ក + ា is one cluster.
        assert_eq!(grapheme_boundaries("កា"), [0, 6]);
    }
}
