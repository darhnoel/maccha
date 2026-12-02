use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn mmdr() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mmdr"))
}

fn temp_case_dir(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after UNIX_EPOCH")
        .as_nanos();
    std::env::temp_dir().join(format!("maccha-{name}-{}-{nonce}", std::process::id()))
}

fn assert_svg_size(svg: &str, width: &str, height: &str) {
    let root = svg
        .split('>')
        .next()
        .expect("SVG output should include a root element");
    assert!(
        root.contains(&format!("width=\"{width}\"")),
        "expected width={width:?} in root element: {root}"
    );
    assert!(
        root.contains(&format!("height=\"{height}\"")),
        "expected height={height:?} in root element: {root}"
    );
}

#[test]
fn cli_width_height_affect_stdout_svg() {
    let mut child = mmdr()
        .args(["--width", "321", "--height", "123", "--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart TD\n  A-->B\n")
        .expect("failed to write stdin");
    let output = child.wait_with_output().expect("failed to wait for mmdr");

    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = String::from_utf8(output.stdout).expect("SVG stdout should be UTF-8");
    assert_svg_size(&svg, "321", "123");
}

/// Issue #83: without explicit --width/--height the root svg width/height must
/// equal the natural viewBox dimensions (no letterboxing).
#[test]
fn cli_default_svg_uses_natural_dimensions() {
    let mut child = mmdr()
        .args(["--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart TD\n  A-->B\n")
        .expect("failed to write stdin");
    let output = child.wait_with_output().expect("failed to wait for mmdr");

    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = String::from_utf8(output.stdout).expect("SVG stdout should be UTF-8");
    let root = svg
        .split('>')
        .next()
        .expect("SVG output should include a root element");
    let attr = |name: &str| -> String {
        let start = root
            .find(&format!("{name}=\""))
            .unwrap_or_else(|| panic!("missing {name} in root element: {root}"))
            + name.len()
            + 2;
        root[start..]
            .split('"')
            .next()
            .expect("attribute should be terminated")
            .to_string()
    };
    let width: f32 = attr("width").parse().expect("width should be numeric");
    let height: f32 = attr("height").parse().expect("height should be numeric");
    let viewbox = attr("viewBox");
    let parts: Vec<f32> = viewbox
        .split_whitespace()
        .map(|v| v.parse().expect("viewBox values should be numeric"))
        .collect();
    assert_eq!(parts.len(), 4, "viewBox should have 4 values: {viewbox}");
    assert!(
        (width - parts[2]).abs() < 0.01,
        "default width {width} should match viewBox width {}",
        parts[2]
    );
    assert!(
        (height - parts[3]).abs() < 0.01,
        "default height {height} should match viewBox height {}",
        parts[3]
    );
    // Guard against reverting to the fixed 1200x800 letterbox default.
    assert!(
        width != 1200.0 || height != 800.0,
        "default dims should be natural, not the 1200x800 fallback"
    );
}

/// Issue #83: default PNG output should rasterize at the natural aspect ratio,
/// not letterboxed into 1200x800.
#[cfg(feature = "png")]
#[test]
fn cli_default_png_has_no_letterbox() {
    let dir = std::env::temp_dir().join(format!("maccha-cli-png-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("failed to create temp dir");
    let input = dir.join("input.mmd");
    let svg_path = dir.join("output.svg");
    let png_path = dir.join("output.png");
    std::fs::write(&input, "flowchart TD\n  A-->B\n").expect("failed to write input");

    let svg_out = mmdr()
        .args([
            "--input",
            input.to_str().unwrap(),
            "--output",
            svg_path.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run mmdr (svg)");
    assert!(
        svg_out.status.success(),
        "mmdr svg failed: {}",
        String::from_utf8_lossy(&svg_out.stderr)
    );
    let png_out = mmdr()
        .args([
            "--input",
            input.to_str().unwrap(),
            "--output",
            png_path.to_str().unwrap(),
            "-e",
            "png",
        ])
        .output()
        .expect("failed to run mmdr (png)");
    assert!(
        png_out.status.success(),
        "mmdr png failed: {}",
        String::from_utf8_lossy(&png_out.stderr)
    );

    // Natural SVG dimensions.
    let svg = std::fs::read_to_string(&svg_path).expect("failed to read SVG output");
    let root = svg.split('>').next().expect("missing root element");
    let attr = |name: &str| -> f32 {
        let start = root
            .find(&format!("{name}=\""))
            .unwrap_or_else(|| panic!("missing {name} in root element: {root}"))
            + name.len()
            + 2;
        root[start..]
            .split('"')
            .next()
            .expect("attribute should be terminated")
            .parse()
            .expect("attribute should be numeric")
    };
    let svg_aspect = attr("width") / attr("height");

    // PNG dimensions from the IHDR chunk.
    let png = std::fs::read(&png_path).expect("failed to read PNG output");
    let png_w = u32::from_be_bytes(png[16..20].try_into().unwrap()) as f32;
    let png_h = u32::from_be_bytes(png[20..24].try_into().unwrap()) as f32;
    let png_aspect = png_w / png_h;

    assert!(
        (svg_aspect - png_aspect).abs() < 0.05,
        "PNG aspect {png_aspect} should match natural SVG aspect {svg_aspect} (no letterbox), png {png_w}x{png_h}"
    );
    let letterbox_aspect = 1200.0 / 800.0;
    assert!(
        (png_aspect - letterbox_aspect).abs() > 0.05,
        "PNG should not be letterboxed to 1200x800 ({png_w}x{png_h})"
    );

    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(svg_path);
    let _ = std::fs::remove_file(png_path);
    let _ = std::fs::remove_dir(dir);
}

/// Issue #101: `-i -` reads a diagram from stdin and writes to a file.
#[test]
fn cli_stdin_input_renders_to_file() {
    let dir = std::env::temp_dir().join(format!("maccha-cli-stdin-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("failed to create temp dir");
    let output_path = dir.join("stdin-output.svg");

    let mut child = mmdr()
        .args(["-i", "-", "-o", output_path.to_str().unwrap(), "-e", "svg"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart LR\n  Start --> End\n")
        .expect("failed to write stdin");
    let output = child.wait_with_output().expect("failed to wait for mmdr");

    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = std::fs::read_to_string(&output_path).expect("failed to read SVG output");
    assert!(svg.starts_with("<svg"), "output should be an SVG document");
    assert!(svg.contains("Start"), "SVG should contain node label");
    assert!(svg.contains("End"), "SVG should contain node label");

    let _ = std::fs::remove_file(output_path);
    let _ = std::fs::remove_dir(dir);
}

#[test]
fn cli_width_height_affect_file_svg() {
    let dir = std::env::temp_dir().join(format!("maccha-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("failed to create temp dir");
    let input = dir.join("input.mmd");
    let output_path = dir.join("output.svg");
    std::fs::write(&input, "flowchart TD\n  A-->B\n").expect("failed to write input");

    let output = mmdr()
        .args([
            "--width",
            "654",
            "--height",
            "456",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output_path.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run mmdr");

    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = std::fs::read_to_string(&output_path).expect("failed to read SVG output");
    assert_svg_size(&svg, "654", "456");

    let _ = std::fs::remove_file(input);
    let _ = std::fs::remove_file(output_path);
    let _ = std::fs::remove_dir(dir);
}

/// Issue #73: named theme presets selectable via --theme.
#[test]
fn cli_theme_flag_selects_builtin_presets() {
    for (name, expected_bg) in [
        ("dark", "#333333"),
        ("forest", "#ffffff"),
        ("neutral", "#ffffff"),
        ("default", "#FFFFFF"),
    ] {
        let mut child = mmdr()
            .args(["--theme", name, "--input", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("failed to run mmdr");
        child
            .stdin
            .as_mut()
            .expect("failed to open stdin")
            .write_all(b"flowchart TD\n  A-->B\n")
            .expect("failed to write stdin");
        let output = child.wait_with_output().expect("failed to wait for mmdr");
        assert!(
            output.status.success(),
            "mmdr --theme {name} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let svg = String::from_utf8(output.stdout).expect("SVG stdout should be UTF-8");
        assert!(
            svg.contains(&format!("fill=\"{expected_bg}\"")),
            "--theme {name} should set background {expected_bg}"
        );
    }

    // Dark preset should color nodes with its primary color.
    let mut child = mmdr()
        .args(["--theme", "dark", "--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart TD\n  A-->B\n")
        .expect("failed to write stdin");
    let output = child.wait_with_output().expect("failed to wait for mmdr");
    let svg = String::from_utf8(output.stdout).expect("SVG stdout should be UTF-8");
    assert!(
        svg.contains("#1f2020"),
        "dark theme should use #1f2020 node fills"
    );
}

/// Issue #73: unknown preset names should fail with a helpful error.
#[test]
fn cli_theme_flag_rejects_unknown_names() {
    let mut child = mmdr()
        .args(["--theme", "does-not-exist", "--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    // mmdr may reject the theme and exit before it reads its input, so the
    // write can meet a closed pipe; that is not a failure of this test.
    let written = child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart TD\n  A-->B\n");
    if let Err(err) = written {
        assert_eq!(
            err.kind(),
            std::io::ErrorKind::BrokenPipe,
            "failed to write stdin: {err}"
        );
    }
    let output = child.wait_with_output().expect("failed to wait for mmdr");
    assert!(
        !output.status.success(),
        "unknown theme names should be rejected"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown theme preset"),
        "error should mention the unknown preset: {stderr}"
    );
}

/// Issue #73: themeVariables from the config file must still override the
/// preset selected via --theme.
#[test]
fn cli_theme_flag_composes_with_theme_variables() {
    let dir = std::env::temp_dir().join("mmdr-theme-flag-test");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let config_path = dir.join("config.json");
    std::fs::write(
        &config_path,
        r##"{"themeVariables": {"primaryColor": "#123456"}}"##,
    )
    .expect("write config");

    let mut child = mmdr()
        .args([
            "--theme",
            "dark",
            "--configFile",
            config_path.to_str().expect("utf-8 path"),
            "--input",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run mmdr");
    child
        .stdin
        .as_mut()
        .expect("failed to open stdin")
        .write_all(b"flowchart TD\n  A-->B\n")
        .expect("failed to write stdin");
    let output = child.wait_with_output().expect("failed to wait for mmdr");
    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = String::from_utf8(output.stdout).expect("SVG stdout should be UTF-8");
    assert!(
        svg.contains("#123456"),
        "themeVariables.primaryColor should override the preset"
    );
    assert!(
        svg.contains("fill=\"#333333\""),
        "non-overridden dark preset values (background) should remain"
    );
}

#[test]
fn cli_markdown_trailing_output_dirs_are_created() {
    let dir = temp_case_dir("markdown-output-dir");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let input = dir.join("input.md");
    let out_dir = dir.join("diagrams");
    let dump_dir = dir.join("layouts");
    std::fs::write(
        &input,
        r#"
# Diagrams

```mermaid
flowchart LR
  A --> B
```

```mermaid
sequenceDiagram
  Alice->>Bob: hi
```
"#,
    )
    .expect("write markdown input");

    let out_arg = format!("{}{}", out_dir.display(), std::path::MAIN_SEPARATOR);
    let dump_arg = format!("{}{}", dump_dir.display(), std::path::MAIN_SEPARATOR);
    let output = mmdr()
        .args([
            "--input",
            input.to_str().expect("utf-8 input path"),
            "--output",
            &out_arg,
            "--dumpLayout",
            &dump_arg,
            "-e",
            "svg",
        ])
        .output()
        .expect("failed to run mmdr");

    assert!(
        output.status.success(),
        "mmdr failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    for idx in 1..=2 {
        let svg = out_dir.join(format!("diagram-{idx}.svg"));
        let layout = dump_dir.join(format!("diagram-{idx}.layout.json"));
        assert!(svg.exists(), "expected SVG output at {}", svg.display());
        assert!(
            layout.exists(),
            "expected layout dump at {}",
            layout.display()
        );
    }
    assert!(
        !dir.join("diagrams-1.svg").exists(),
        "trailing directory output must not be treated as a filename prefix"
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cli_markdown_with_one_diagram_writes_into_an_existing_folder() {
    let dir = temp_case_dir("markdown-one-diagram");
    let out_dir = dir.join("out");
    std::fs::create_dir_all(&out_dir).expect("create output dir");
    let input = dir.join("notes.md");
    std::fs::write(
        &input,
        "# Notes\n\n```mermaid\nflowchart LR\n  A --> B\n```\n",
    )
    .expect("write markdown input");
    for (format, ext) in [("svg", "svg"), ("png", "png")] {
        let output = mmdr()
            .args([
                "--input",
                input.to_str().expect("utf-8 input path"),
                "--output",
                out_dir.to_str().expect("utf-8 output path"),
                "-e",
                format,
            ])
            .output()
            .expect("failed to run mmdr");
        assert!(
            output.status.success(),
            "mmdr -e {format} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let file = out_dir.join(format!("diagram-1.{ext}"));
        assert!(file.exists(), "expected output at {}", file.display());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn version_flag_reports_package_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mmdr"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("mmdr {}", env!("CARGO_PKG_VERSION"))
    );
}

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn stderr_text(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// `mmdr` on the Japanese flowchart with only Noto Sans available, so its
/// labels have no glyphs (the bundled faces are Khmer only).
fn mmdr_without_cjk_fonts() -> Command {
    let mut cmd = mmdr();
    cmd.arg("--noSystemFonts")
        .arg("--fontDir")
        .arg(repo_path("tests/fonts/NotoSans"))
        .arg("--input")
        .arg(repo_path("tests/i18n/fixtures/ja/flowchart.mmd"));
    cmd
}

#[test]
fn no_system_fonts_and_font_dir_render_khmer_without_warnings() {
    let dir = temp_case_dir("font-dir");
    std::fs::create_dir_all(&dir).unwrap();
    let svg_path = dir.join("km.svg");
    let output = mmdr()
        .arg("--noSystemFonts")
        .arg("--fontDir")
        .arg(repo_path("tests/fonts/NotoSans"))
        .arg("--fontDir")
        .arg(repo_path("assets/fonts/NotoSansKhmer"))
        .arg("--strictFonts")
        .arg("--input")
        .arg(repo_path("tests/i18n/fixtures/km/flowchart.mmd"))
        .arg("--output")
        .arg(&svg_path)
        .output()
        .expect("failed to run mmdr");
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert_eq!(stderr_text(&output), "");
    let svg = std::fs::read_to_string(&svg_path).unwrap();
    assert!(svg.contains("font-family=\"Noto Sans Khmer,"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn strict_fonts_exits_1_and_writes_nothing_when_glyphs_missing() {
    let dir = temp_case_dir("strict-fonts");
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["svg", "png"] {
        let path = dir.join(format!("ja.{ext}"));
        let output = mmdr_without_cjk_fonts()
            .args(["--strictFonts", "--outputFormat", ext, "--output"])
            .arg(&path)
            .output()
            .expect("failed to run mmdr");
        let stderr = stderr_text(&output);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(!path.exists(), "{ext}: no output file is written");
        assert!(stderr.contains("warning: missing glyphs for "), "{stderr}");
        assert!(output.stdout.is_empty());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn warnings_go_to_stderr() {
    let output = mmdr_without_cjk_fonts()
        .output()
        .expect("failed to run mmdr");
    let stderr = stderr_text(&output);
    assert!(output.status.success(), "{stderr}");
    let svg = String::from_utf8(output.stdout).unwrap();
    assert!(svg.starts_with("<svg") && !svg.contains("warning:"));
    let lines: Vec<&str> = stderr.lines().collect();
    assert!(!lines.is_empty());
    for line in lines {
        assert!(line.starts_with("warning: missing glyphs for "), "{line}");
    }
}
