# Text pipeline

## Segmentation

Non-ASCII labels wrap at UAX #14 line break opportunities
(`src/text/segment.rs`, `src/text/wrap.rs`). ASCII lines keep the original
word-then-character wrapper.

- **Opportunities**: `icu_segmenter`'s `LineSegmenter::new_dictionary` with
  the default (strict) options. Japanese keeps its kinsoku rules: no line
  starts with `？`, `。`, `」` or a small kana, and none ends with `「`. Khmer,
  Lao, Thai and Burmese break between dictionary words. Every U+200B is also
  an opportunity, and it is removed from every drawn and measured line.
- **Clusters**: an overlong segment is split between extended grapheme
  clusters. A Khmer coeng (U+17D2) always stays with the consonant after it.
  The split never puts a line break where UAX #14 keeps punctuation with
  its neighbour, so `か？` overflows rather than splitting.

### Dictionary or LSTM

`icu_segmenter` can segment Khmer with its dictionary or with an LSTM
model. The sizes below are for `mmdr`, built with
`cargo build --profile release-fast -p mmdr` (rustc 1.96.0, macOS arm64):

| Build | `mmdr` size (bytes) | vs `m1` |
| --- | ---: | ---: |
| `m1` | 9,417,856 | |
| M2 before line breaking (grapheme segmentation only) | 9,696,000 | +278,144 |
| M2 with `new_dictionary` (shipped) | 10,824,800 | +1,406,944 |
| M2 with `new_lstm` (`lstm` feature, not shipped) | 10,104,144 | +686,288 |

The two modes were compared on 161 labels from `tests/i18n/fixtures/km/*.mmd`
and `km-en/*.mmd`. They were wrapped at the default maximum width (22
average characters, 191.4px at 16px in the default theme font). The two
modes give different opportunity lists for 89 labels. The wrapped lines
differ for these 10:

| Fixture | Dictionary | LSTM |
| --- | --- | --- |
| `km/block.mmd` | ទទួលការបញ្ជាទិញពីអតិថិជនតា \| មទូរស័ព្ទ | ទទួលការបញ្ជាទិញពីអតិថិជន \| តាមទូរស័ព្ទ |
| `km/c4.mmd` | title ប្រព័ន្ធធនាគារតាម \| អ៊ីនធឺណិត | title ប្រព័ន្ធធនាគារតាមអ៊ីន \| ធឺណិត |
| `km/gitgraph.mmd` | បន្ថែមទំព័រចូលប្រព័ន្ធសម្រាប់ \| អ្នកប្រើប្រាស់ | បន្ថែមទំព័រចូលប្រព័ន្ធសម្រាប់អ្នក \| ប្រើប្រាស់ |
| `km/gitgraph.mmd` | កែកំហុសពេលបញ្ចូល \| ពាក្យសម្ងាត់ | កែកំហុសពេលបញ្ចូលពាក្យ \| សម្ងាត់ |
| `km/sankey.mmd` | ប្រាក់ចំណូលប្រចាំខែ, ការ \| ធ្វើដំណើរទៅកន្លែងធ្វើការ \| រៀងរាល់ថ្ងៃ, 10 | ប្រាក់ចំណូលប្រចាំខែ, ការ \| ធ្វើដំណើរទៅកន្លែងធ្វើការរៀងរាល់ \| ថ្ងៃ, 10 |
| `km/sankey.mmd` | ការសន្សំ, គណនីសន្សំនៅ \| ធនាគារ, 15 | ការសន្សំ, គណនីសន្សំនៅធនាគា \| រ, 15 |
| `km/sequence.mmd` | ការទូទាត់ត្រូវធ្វើឡើងក្នុងរយៈពេល \| ២៤ ម៉ោងបើមិនដូច្នោះទេការ \| បញ្ជាទិញនឹងត្រូវលុបចោល | ការទូទាត់ត្រូវធ្វើឡើងក្នុងរយៈពេល \| ២៤ ម៉ោងបើមិនដូច្នោះទេការបញ្ជា \| ទិញនឹងត្រូវលុបចោល |
| `km/xychart.mmd` | ត្រីមាសទី១, ត្រីមាសទី២, \| ត្រីមាសទី៣, ត្រីមាសទី៤ | ត្រីមាសទី១, ត្រីមាសទី២, ត្រី \| មាសទី៣, ត្រីមាសទី៤ |
| `km-en/flowchart.mmd` | បង្ហាញ error message ហើយ \| ស្នើឱ្យបញ្ចូល password ម្តង \| ទៀត | បង្ហាញ error message ហើយ \| ស្នើឱ្យបញ្ចូល password \| ម្តងទៀត |
| `km-en/sequence.mmd` | token នឹងផុតកំណត់ \| ក្នុងរយៈពេល ២៤ ម៉ោង | token នឹងផុតកំណត់ក្នុង \| រយៈពេល ២៤ ម៉ោង |

Neither mode is always right. The dictionary splits `តាម` ("by") as `តា|ម`.
LSTM splits `ធនាគារ` ("bank"), `អ៊ីនធឺណិត` ("internet") and `ត្រីមាស`
("quarter") inside the word, and leaves a lone `រ` on a line.

**Decision: dictionary.** LSTM inference is floating-point arithmetic, so its
breaks can differ between CPUs and platforms, and that threatens identical
output for the same input everywhere. Dictionary segmentation is exact
table lookup. LSTM would not improve quality either: on these fixtures it
makes more mid-word breaks than the dictionary does. The dictionary costs
about 720 KB more than LSTM in the binary, which is acceptable.
