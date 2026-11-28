# Test font sources

All fonts are Noto (SIL Open Font License 1.1, no Reserved Font Name). Downloaded 2026-11-28.

| File in tests/fonts | Source URL | sha256 of downloaded original |
|---|---|---|
| `NotoSans/NotoSans-Regular.ttf` | https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSans/unhinted/ttf/NotoSans-Regular.ttf | `f3961a9cde016d41a4879aecda1474d3a36d6bf54fa0e4643de029cc2248b0e8` |
| `NotoSans/NotoSans-Bold.ttf` | https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSans/unhinted/ttf/NotoSans-Bold.ttf | `87cb2d84472a7d66da659ee47b6cdb9552326e8c128245231f191b6ac72529d9` |
| `NotoSansKhmer/NotoSansKhmer-Regular.ttf` | https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSansKhmer/unhinted/ttf/NotoSansKhmer-Regular.ttf | `60c10dbfae33a44f1897cd939789bd173aedb7c7dc0a9af389a737e33cb7e548` |
| `NotoSansKhmer/NotoSansKhmer-Bold.ttf` | https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSansKhmer/unhinted/ttf/NotoSansKhmer-Bold.ttf | `817382a538f299eb809ee9313ef5c52e0049e3487eb4d02678349755ed607ddf` |
| `NotoSansThai/NotoSansThai-Regular.ttf` | https://raw.githubusercontent.com/notofonts/notofonts.github.io/main/fonts/NotoSansThai/unhinted/ttf/NotoSansThai-Regular.ttf | `d4303fe9c63ebb72759ca8b6d2040c8ae81689f7d08d7b91c656154382b49313` |
| `NotoSansCJK/NotoSansJP-Subset.otf` | https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans/SubsetOTF/JP/NotoSansJP-Regular.otf | `dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073` |
| `NotoSansCJK/NotoSansSC-Subset.otf` | https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf | `faa6c9df652116dde789d351359f3d7e5d2285a2b2a1f04a2d7244df706d5ea9` |
| `NotoSansCJK/NotoSansKR-Subset.otf` | https://raw.githubusercontent.com/notofonts/noto-cjk/main/Sans/SubsetOTF/KR/NotoSansKR-Regular.otf | `69975a0ac8472717870aefeab0a4d52739308d90856b9955313b2ad5e0148d68` |

Licenses: `NotoSans/OFL.txt` from notofonts/latin-greek-cyrillic, `NotoSansKhmer/OFL.txt` from notofonts/khmer, `NotoSansThai/OFL.txt` from notofonts/thai, `NotoSansCJK/LICENSE` from notofonts/noto-cjk `Sans/LICENSE`.

## CJK subsets

The three `*-Subset.otf` files keep only the characters used in `tests/i18n/fixtures`, plus printable ASCII, U+3000–U+303F and U+FF01–U+FF60, with all OpenType layout features. Made with fontTools 4.69.1:

```bash
python3 scripts/subset_test_fonts.py --fixtures tests/i18n/fixtures --source <dir with the three originals> --out tests/fonts/NotoSansCJK
```

Re-run it whenever a CJK fixture gains new characters; `tests/i18n_fonts_suite.rs` fails until you do.
