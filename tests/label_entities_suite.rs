//! Escape codes in diagram text, as Mermaid draws them.
//!
//! Mermaid writes a character it would otherwise read as syntax as a code:
//! `#quot;` for `"`, `#35;` for `#`, `#9829;` for ♥. HTML escapes such as
//! `&quot;` and `&#x2665;` are drawn as their character too. Each probe
//! renders a diagram whose text uses these codes and checks the text the
//! reader sees.

/// Characters the parser stands in for escaped text while it reads a line.
/// None may reach the picture.
const PLACEHOLDERS: std::ops::RangeInclusive<char> = '\u{100000}'..='\u{10FFFF}';

/// The text a reader sees: the SVG with its tags dropped and its XML escapes
/// undone. A line split into runs of different fonts reads as one string,
/// and the lines of a wrapped label read as words with a space between them,
/// wherever the platform's fonts made the label wrap.
fn visible_text(svg: &str) -> String {
    let mut text = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let close = open + rest[open..].find('>').expect("every tag closes");
        if starts_a_line(&rest[open + 1..close]) {
            text.push(' ');
        }
        rest = &rest[close + 1..];
    }
    text.push_str(rest);
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Whether `tag` opens a line of a label: each line is a `<tspan>` moved
/// down by `dy`, while a run of another font on the same line has none.
fn starts_a_line(tag: &str) -> bool {
    tag.starts_with("tspan ") && tag.contains(" dy=")
}

fn assert_draws(source: &str, expected: &[&str]) {
    let svg = maccha::render(source).expect("probe renders");
    assert!(
        !svg.chars().any(|ch| PLACEHOLDERS.contains(&ch)),
        "a placeholder reached the SVG for:\n{source}"
    );
    let text = visible_text(&svg);
    for want in expected {
        assert!(
            text.contains(want),
            "expected {want:?} in the drawn text of:\n{source}\ndrawn text: {text:?}"
        );
    }
}

#[test]
fn flowchart_text_shows_escaped_characters() {
    assert_draws(
        "flowchart LR\n\
         A[\"say #quot;hi#quot;\"] -->|\"edge #quot;x#quot;\"| B[&quot;amp &amp; lt &lt;&quot;]\n\
         B -- text #9829; --> C[brackets #91;x#93; pipe #124; semi #59; end]\n\
         subgraph S [Sub &#x2665; &#9829;]\n\
         C\n\
         end\n",
        &[
            "say \"hi\"",
            "edge \"x\"",
            "\"amp & lt <\"",
            "text ♥",
            "brackets [x] pipe | semi ; end",
            "Sub ♥ ♥",
        ],
    );
}

#[test]
fn a_double_quoted_pipe_edge_label_is_drawn_without_its_quotes() {
    assert_draws(
        "flowchart LR\n  A -->|\"q1\"| B\n  B -.->|\"q2\"| C\n  C -->|'q3'| D\n",
        &["q1", "q2", "'q3'"],
    );
    let svg = maccha::render("flowchart LR\n  A -->|\"q1\"| B\n").expect("renders");
    assert!(!visible_text(&svg).contains("\"q1\""));
}

#[test]
fn sequence_text_shows_escaped_characters() {
    assert_draws(
        "sequenceDiagram\n\
         participant A as Al #quot;1#quot;\n\
         participant B\n\
         A->>B: msg #quot;x#quot; #59; more &amp;\n\
         Note over A: note #35;1\n",
        &["Al \"1\"", "msg \"x\" ; more &", "note #1"],
    );
}

#[test]
fn class_text_shows_escaped_characters() {
    assert_draws(
        "classDiagram\n\
         A : +field #quot;x#quot;\n\
         A --> B : rel #9829;\n",
        &["+field \"x\"", "rel ♥"],
    );
}

#[test]
fn state_text_shows_escaped_characters() {
    assert_draws(
        "stateDiagram-v2\n  S1 : desc #quot;q#quot;\n  S1 --> S2 : go #9829;\n",
        &["desc \"q\"", "go ♥"],
    );
}

#[test]
fn er_text_shows_escaped_characters() {
    assert_draws(
        "erDiagram\n  CUSTOMER ||--o{ ORDER : \"places #quot;x#quot;\"\n",
        &["places \"x\""],
    );
}

#[test]
fn pie_text_shows_escaped_characters() {
    assert_draws(
        "pie title Pie #quot;t#quot;\n  \"a #quot;q#quot;\" : 1\n  \"b #9829;\" : 2\n",
        &["Pie \"t\"", "a \"q\"", "b ♥"],
    );
}

#[test]
fn gantt_text_shows_escaped_characters() {
    assert_draws(
        "gantt\n\
         title G #quot;t#quot;\n\
         dateFormat YYYY-MM-DD\n\
         section S #quot;s#quot;\n\
         Task #quot;q#quot; :a1, 2024-01-01, 3d\n\
         Next #9829; :after a1, 2d\n",
        &["G \"t\"", "S \"s\"", "Task \"q\"", "Next ♥"],
    );
}

#[test]
fn journey_text_shows_escaped_characters() {
    assert_draws(
        "journey\n  title J #quot;t#quot;\n  section S #9829;\n    Task #quot;q#quot;: 5: Me\n",
        &["J \"t\"", "S ♥", "Task \"q\""],
    );
}

#[test]
fn mindmap_text_shows_escaped_characters() {
    assert_draws(
        "mindmap\n  root((R #quot;q#quot;))\n    child #9829; &amp;\n",
        &["R \"q\"", "child ♥ &"],
    );
}

#[test]
fn timeline_text_shows_escaped_characters() {
    assert_draws(
        "timeline\n  title T #quot;t#quot;\n  2024 : Ev #9829;\n",
        &["T \"t\"", "Ev ♥"],
    );
}

#[test]
fn quadrant_text_shows_escaped_characters() {
    assert_draws(
        "quadrantChart\n\
         title Q #quot;t#quot;\n\
         x-axis Low #9829; --> High\n\
         y-axis Down --> Up\n\
         quadrant-1 One #quot;1#quot;\n\
         Point #35;p: [0.3, 0.6]\n",
        &["Q \"t\"", "Low ♥", "One \"1\"", "Point #p"],
    );
}

#[test]
fn gitgraph_text_shows_escaped_characters() {
    assert_draws(
        "gitGraph\n  commit id: \"c #35;1\" tag: \"v #9829;\"\n",
        &["c #1", "v ♥"],
    );
}

#[test]
fn c4_text_shows_escaped_characters() {
    assert_draws(
        "C4Context\n  Person(p, \"Pe #quot;q#quot;\", \"Desc #9829;\")\n",
        &["Pe \"q\"", "Desc ♥"],
    );
}

#[test]
fn xychart_text_shows_escaped_characters() {
    assert_draws(
        "xychart-beta\n  title \"X #35;t\"\n  x-axis [a, \"b #9829;\"]\n  bar [1, 2]\n",
        &["X #t", "b ♥"],
    );
}

#[test]
fn a_colour_on_a_style_line_is_not_read_as_an_escape() {
    // `#fff;` would otherwise be the code of an unknown name, and `#123;`
    // the code of `{`.
    let source = "flowchart LR\n\
                  A[x]:::warm --> B[y]\n\
                  classDef warm fill:#123;\n\
                  style B fill:#fff;\n";
    let svg = maccha::render(source).expect("renders");
    assert!(svg.contains("#123"), "{svg}");
    assert!(svg.contains("#fff"), "{svg}");
}

#[test]
fn a_style_statement_after_a_semicolon_keeps_its_colours() {
    let source = "flowchart LR\n\
                  A-->B; style A fill:#333,stroke:#000;\n\
                  B-->C; classDef x fill:#999;\n\
                  class C x\n";
    let svg = maccha::render(source).expect("renders");
    for colour in ["#333", "#000", "#999"] {
        assert!(svg.contains(colour), "{colour} missing from {svg}");
    }
}

#[test]
fn a_parse_error_quotes_no_placeholder() {
    let error = maccha::render("flowchart LR\nA[x #quot; #35;] -->\n")
        .expect_err("an edge with no target is an error")
        .to_string();
    assert!(
        !error.chars().any(|ch| PLACEHOLDERS.contains(&ch)),
        "{error}"
    );
}

#[test]
fn an_unknown_code_is_drawn_as_written() {
    assert_draws(
        "flowchart LR\n  A[\"#nosuch; &nosuch; #x41;\"]\n",
        &["#nosuch; &nosuch; #x41;"],
    );
}

#[test]
fn escaped_text_is_measured_as_the_characters_it_shows() {
    let viewbox = |source: &str| {
        let svg = maccha::render(source).expect("renders");
        let start = svg.find("viewBox=\"").expect("viewBox") + "viewBox=\"".len();
        let end = start + svg[start..].find('"').expect("closing quote");
        svg[start..end].to_string()
    };
    assert_eq!(
        viewbox("flowchart LR\n  A[\"say #quot;hi#quot; #lt;b#gt;\"]\n"),
        viewbox("flowchart LR\n  A[\"say \"hi\" <b>\"]\n"),
    );
}

#[test]
fn a_wrapped_label_reads_as_its_words() {
    // Long enough to wrap whatever font the platform measures with.
    assert_draws(
        "flowchart LR\n  A[one two three four five six seven eight nine ten #35;eleven]\n",
        &["one two three four five six seven eight nine ten #eleven"],
    );
}
