use super::{ParseOutput, preprocess_input, split_args, strip_quotes};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;

pub(super) fn parse_c4_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::C4;
    graph.direction = Direction::LeftRight;
    graph.c4 = crate::ir::C4Data::default();
    graph.c4.boundaries.push(crate::ir::C4Boundary {
        id: "global".to_string(),
        label: "global".to_string(),
        boundary_type: "global".to_string(),
        descr: None,
        sprite: None,
        tags: None,
        link: None,
        parent_boundary: String::new(),
        bg_color: None,
        border_color: None,
        font_color: None,
    });
    let (lines, init_config) = preprocess_input(input)?;
    let mut boundary_stack: Vec<String> = vec!["global".to_string()];

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("c4") {
            graph.c4.c4_type = Some(line.trim().to_string());
            continue;
        }
        if line == "}" || lower == "end" {
            if boundary_stack.len() > 1 {
                boundary_stack.pop();
            }
            continue;
        }

        if let Some(brace_idx) = line.find('{') {
            let before = line[..brace_idx].trim();
            let after = line[brace_idx + 1..].trim();
            if !before.is_empty() {
                process_c4_line(before, &mut graph.c4, &mut boundary_stack);
            }
            if !after.is_empty() {
                let closes = after.ends_with('}');
                let after_trimmed = after.trim_end_matches('}').trim();
                if !after_trimmed.is_empty() {
                    process_c4_line(after_trimmed, &mut graph.c4, &mut boundary_stack);
                }
                if closes && boundary_stack.len() > 1 {
                    boundary_stack.pop();
                }
            }
            continue;
        }

        process_c4_line(line, &mut graph.c4, &mut boundary_stack);
    }

    Ok(ParseOutput { graph, init_config })
}

fn process_c4_line(line: &str, c4: &mut crate::ir::C4Data, boundary_stack: &mut Vec<String>) {
    if let Some((func, args)) = parse_function_call(line) {
        let func_lower = func.to_ascii_lowercase();
        let (positional, kv) = parse_c4_args(&args);
        if is_c4_boundary(&func_lower) {
            push_c4_boundary(&func_lower, &positional, &kv, c4, boundary_stack);
            return;
        }
        if let Some(rel_kind) = c4_rel_kind_for(&func_lower) {
            push_c4_rel(rel_kind, &func_lower, positional, &kv, c4);
            return;
        }

        if func_lower == "updateelementstyle"
            || func_lower == "update_el_style"
            || func_lower == "updateelstyle"
        {
            apply_c4_element_style(&positional, &kv, c4);
            return;
        }

        if func_lower == "updaterelstyle" || func_lower == "update_rel_style" {
            apply_c4_rel_style(&positional, &kv, c4);
            return;
        }

        if func_lower == "updatelayoutconfig" || func_lower == "update_layout_config" {
            apply_c4_layout_config(&positional, &kv, c4);
            return;
        }

        if let Some(kind) = c4_shape_kind_for(&func_lower)
            && let Some(id) = positional.first().cloned()
        {
            push_c4_shape(kind, id, &positional, &kv, c4, boundary_stack);
        }
    }
}

/// `Boundary(...)` and friends: pushes the boundary and enters it.
fn push_c4_boundary(
    func_lower: &str,
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
    boundary_stack: &mut Vec<String>,
) {
    let id = positional
        .first()
        .cloned()
        .unwrap_or_else(|| format!("boundary_{}", c4.boundaries.len()));
    let label = positional.get(1).cloned().unwrap_or_else(|| id.clone());
    let mut boundary_type = positional.get(2).cloned();
    if let Some(value) = kv.get("type") {
        boundary_type = Some(value.clone());
    }
    let boundary_type = boundary_type.unwrap_or_else(|| c4_boundary_default_type(func_lower));
    let descr = kv.get("descr").or_else(|| kv.get("description")).cloned();
    let sprite = kv.get("sprite").cloned();
    let tags = kv.get("tags").cloned();
    let link = kv.get("link").cloned();
    let parent_boundary = boundary_stack.last().cloned().unwrap_or_default();
    c4.boundaries.push(crate::ir::C4Boundary {
        id: id.clone(),
        label,
        boundary_type,
        descr,
        sprite,
        tags,
        link,
        parent_boundary,
        bg_color: None,
        border_color: None,
        font_color: None,
    });
    boundary_stack.push(id);
}

/// `Rel(...)` and friends: pushes the relation when it has from, to and label.
fn push_c4_rel(
    rel_kind: crate::ir::C4RelKind,
    func_lower: &str,
    positional: Vec<String>,
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
) {
    let mut rel_args = positional;
    if func_lower.starts_with("relindex") && rel_args.len() > 1 {
        rel_args.remove(0);
    }
    if rel_args.len() >= 3 {
        let from = rel_args[0].clone();
        let to = rel_args[1].clone();
        let label = rel_args[2].clone();
        let techn = rel_args
            .get(3)
            .cloned()
            .or_else(|| kv.get("techn").cloned());
        let descr = rel_args
            .get(4)
            .cloned()
            .or_else(|| kv.get("descr").cloned());
        let sprite = rel_args
            .get(5)
            .cloned()
            .or_else(|| kv.get("sprite").cloned());
        let tags = rel_args.get(6).cloned().or_else(|| kv.get("tags").cloned());
        let link = rel_args.get(7).cloned().or_else(|| kv.get("link").cloned());
        c4.rels.push(crate::ir::C4Rel {
            kind: rel_kind,
            from,
            to,
            label,
            techn,
            descr,
            sprite,
            tags,
            link,
            offset_x: 0.0,
            offset_y: 0.0,
            line_color: None,
            text_color: None,
        });
    }
}

/// Replaces `dst` with `src` when `src` is set.
fn set_if_some<T>(dst: &mut Option<T>, src: Option<T>) {
    if src.is_some() {
        *dst = src;
    }
}

/// The argument named `key`, or else the positional one at `index`.
fn c4_arg(
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    key: &str,
    index: usize,
) -> Option<String> {
    get_c4_kv(kv, key).or_else(|| positional.get(index).cloned())
}

/// `UpdateElementStyle(...)`: restyles the named shape, else the named boundary.
fn apply_c4_element_style(
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
) {
    let Some(element) = positional
        .first()
        .cloned()
        .or_else(|| get_c4_kv(kv, "element"))
    else {
        return;
    };
    let arg = |key, index| c4_arg(positional, kv, key, index);
    let (bg_color, font_color, border_color) = (
        arg("bgColor", 1),
        arg("fontColor", 2),
        arg("borderColor", 3),
    );
    let sprite = arg("sprite", 6);
    if let Some(shape) = c4.shapes.iter_mut().find(|s| s.id == element) {
        set_if_some(&mut shape.bg_color, bg_color);
        set_if_some(&mut shape.font_color, font_color);
        set_if_some(&mut shape.border_color, border_color);
        set_if_some(&mut shape.sprite, sprite);
        set_if_some(&mut shape.techn, arg("techn", 7));
    } else if let Some(boundary) = c4.boundaries.iter_mut().find(|b| b.id == element) {
        set_if_some(&mut boundary.bg_color, bg_color);
        set_if_some(&mut boundary.font_color, font_color);
        set_if_some(&mut boundary.border_color, border_color);
        set_if_some(&mut boundary.sprite, sprite);
    }
}

/// `UpdateRelStyle(...)`: restyles the first relation with the given from and to.
fn apply_c4_rel_style(
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
) {
    let arg = |key, index| c4_arg(positional, kv, key, index);
    let name = |index: usize, key| {
        positional
            .get(index)
            .cloned()
            .or_else(|| get_c4_kv(kv, key))
    };
    let (Some(from), Some(to)) = (name(0, "from"), name(1, "to")) else {
        return;
    };
    let Some(rel) = c4.rels.iter_mut().find(|r| r.from == from && r.to == to) else {
        return;
    };
    let number = |key, index| arg(key, index).and_then(|v| v.trim().parse::<f32>().ok());
    set_if_some(&mut rel.text_color, arg("textColor", 2));
    set_if_some(&mut rel.line_color, arg("lineColor", 3));
    if let Some(x) = number("offsetX", 4) {
        rel.offset_x = x;
    }
    if let Some(y) = number("offsetY", 5) {
        rel.offset_y = y;
    }
}

/// `UpdateLayoutConfig(...)`: sets the shape and boundary per-row overrides.
fn apply_c4_layout_config(
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
) {
    let count = |key, index| {
        c4_arg(positional, kv, key, index)
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n >= 1)
    };
    set_if_some(&mut c4.c4_shape_in_row_override, count("c4ShapeInRow", 0));
    set_if_some(
        &mut c4.c4_boundary_in_row_override,
        count("c4BoundaryInRow", 1),
    );
}

/// `Person(...)`, `System(...)`, `Container(...)` and friends: pushes the shape.
fn push_c4_shape(
    kind: crate::ir::C4ShapeKind,
    id: String,
    positional: &[String],
    kv: &std::collections::HashMap<String, String>,
    c4: &mut crate::ir::C4Data,
    boundary_stack: &[String],
) {
    let label = positional.get(1).cloned().unwrap_or_else(|| id.clone());
    let mut type_label: Option<String> = None;
    let mut techn: Option<String> = None;
    let mut descr: Option<String> = None;
    let mut sprite: Option<String> = None;
    let mut tags: Option<String> = None;
    let mut link: Option<String> = None;
    if let Some(value) = kv.get("type") {
        type_label = Some(value.clone());
    }
    if let Some(value) = kv.get("techn").or_else(|| kv.get("technology")) {
        techn = Some(value.clone());
    }
    if let Some(value) = kv.get("descr").or_else(|| kv.get("description")) {
        descr = Some(value.clone());
    }
    if let Some(value) = kv.get("sprite") {
        sprite = Some(value.clone());
    }
    if let Some(value) = kv.get("tags") {
        tags = Some(value.clone());
    }
    if let Some(value) = kv.get("link") {
        link = Some(value.clone());
    }
    if kind_uses_techn(kind) {
        if techn.is_none() {
            techn = positional.get(2).cloned();
        }
        if descr.is_none() {
            descr = positional.get(3).cloned();
        }
        if sprite.is_none() {
            sprite = positional.get(4).cloned();
        }
        if tags.is_none() {
            tags = positional.get(5).cloned();
        }
        if link.is_none() {
            link = positional.get(6).cloned();
        }
    } else {
        // mermaid.js: Person(alias, label, descr, sprite, tags, link). A
        // type comes only from `$type=`.
        if descr.is_none() {
            descr = positional.get(2).cloned();
        }
        if sprite.is_none() {
            sprite = positional.get(3).cloned();
        }
        if tags.is_none() {
            tags = positional.get(4).cloned();
        }
        if link.is_none() {
            link = positional.get(5).cloned();
        }
    }
    let parent_boundary = boundary_stack.last().cloned().unwrap_or_default();
    c4.shapes.push(crate::ir::C4Shape {
        id,
        label,
        type_label,
        techn,
        descr,
        sprite,
        tags,
        link,
        parent_boundary,
        kind,
        bg_color: None,
        border_color: None,
        font_color: None,
    });
}

fn parse_function_call(line: &str) -> Option<(String, Vec<String>)> {
    let trimmed = line.trim();
    let open = trimmed.find('(')?;
    let close = trimmed.rfind(')')?;
    if close <= open {
        return None;
    }
    let func = trimmed[..open].trim();
    let args_str = &trimmed[open + 1..close];
    let args = split_args(args_str)
        .into_iter()
        .map(|arg| strip_quotes(arg.trim()))
        .collect();
    if func.is_empty() {
        None
    } else {
        Some((func.to_string(), args))
    }
}

fn parse_c4_args(args: &[String]) -> (Vec<String>, std::collections::HashMap<String, String>) {
    let mut positional = Vec::new();
    let mut kv = std::collections::HashMap::new();
    for arg in args {
        let trimmed = arg.trim();
        if let Some((key, value)) = trimmed.split_once('=') {
            let key = key.trim().trim_start_matches('$');
            if !key.is_empty() {
                kv.insert(key.to_string(), strip_quotes(value.trim()));
                continue;
            }
        }
        if !trimmed.is_empty() {
            positional.push(trimmed.to_string());
        }
    }
    (positional, kv)
}

fn normalize_c4_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.chars() {
        if ch == '_' || ch == '-' {
            continue;
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn get_c4_kv(kv: &std::collections::HashMap<String, String>, key: &str) -> Option<String> {
    let target = normalize_c4_key(key);
    kv.iter()
        .find(|(k, _)| normalize_c4_key(k) == target)
        .map(|(_, v)| v.clone())
}

fn is_c4_boundary(func_lower: &str) -> bool {
    func_lower.contains("boundary")
        || func_lower.starts_with("deployment_node")
        || func_lower == "node"
        || func_lower == "node_l"
        || func_lower == "node_r"
}

fn c4_boundary_default_type(func_lower: &str) -> String {
    if func_lower.contains("enterprise") {
        "enterprise".to_string()
    } else if func_lower.contains("container") {
        "container".to_string()
    } else if func_lower.contains("system") {
        "system".to_string()
    } else if func_lower.contains("node") {
        "node".to_string()
    } else {
        "system".to_string()
    }
}

fn c4_shape_kind_for(func_lower: &str) -> Option<crate::ir::C4ShapeKind> {
    let f = func_lower.replace('-', "_");
    let is_ext = f.contains("ext");
    if f.contains("person") {
        return Some(if is_ext {
            crate::ir::C4ShapeKind::ExternalPerson
        } else {
            crate::ir::C4ShapeKind::Person
        });
    }
    if f.contains("system") {
        let is_db = f.contains("db");
        let is_queue = f.contains("queue");
        return Some(match (is_ext, is_db, is_queue) {
            (true, true, _) => crate::ir::C4ShapeKind::ExternalSystemDb,
            (true, _, true) => crate::ir::C4ShapeKind::ExternalSystemQueue,
            (true, _, _) => crate::ir::C4ShapeKind::ExternalSystem,
            (false, true, _) => crate::ir::C4ShapeKind::SystemDb,
            (false, _, true) => crate::ir::C4ShapeKind::SystemQueue,
            (false, _, _) => crate::ir::C4ShapeKind::System,
        });
    }
    if f.contains("container") {
        let is_db = f.contains("db");
        let is_queue = f.contains("queue");
        return Some(match (is_ext, is_db, is_queue) {
            (true, true, _) => crate::ir::C4ShapeKind::ExternalContainerDb,
            (true, _, true) => crate::ir::C4ShapeKind::ExternalContainerQueue,
            (true, _, _) => crate::ir::C4ShapeKind::ExternalContainer,
            (false, true, _) => crate::ir::C4ShapeKind::ContainerDb,
            (false, _, true) => crate::ir::C4ShapeKind::ContainerQueue,
            (false, _, _) => crate::ir::C4ShapeKind::Container,
        });
    }
    if f.contains("component") {
        let is_db = f.contains("db");
        let is_queue = f.contains("queue");
        return Some(match (is_ext, is_db, is_queue) {
            (true, true, _) => crate::ir::C4ShapeKind::ExternalComponentDb,
            (true, _, true) => crate::ir::C4ShapeKind::ExternalComponentQueue,
            (true, _, _) => crate::ir::C4ShapeKind::ExternalComponent,
            (false, true, _) => crate::ir::C4ShapeKind::ComponentDb,
            (false, _, true) => crate::ir::C4ShapeKind::ComponentQueue,
            (false, _, _) => crate::ir::C4ShapeKind::Component,
        });
    }
    None
}

fn kind_uses_techn(kind: crate::ir::C4ShapeKind) -> bool {
    matches!(
        kind,
        crate::ir::C4ShapeKind::Container
            | crate::ir::C4ShapeKind::ContainerDb
            | crate::ir::C4ShapeKind::ContainerQueue
            | crate::ir::C4ShapeKind::ExternalContainer
            | crate::ir::C4ShapeKind::ExternalContainerDb
            | crate::ir::C4ShapeKind::ExternalContainerQueue
            | crate::ir::C4ShapeKind::Component
            | crate::ir::C4ShapeKind::ComponentDb
            | crate::ir::C4ShapeKind::ComponentQueue
            | crate::ir::C4ShapeKind::ExternalComponent
            | crate::ir::C4ShapeKind::ExternalComponentDb
            | crate::ir::C4ShapeKind::ExternalComponentQueue
    )
}

fn c4_rel_kind_for(func_lower: &str) -> Option<crate::ir::C4RelKind> {
    use crate::ir::C4RelKind::*;
    // Longest prefixes first: every keyword that starts with "rel_u" also
    // starts with "rel".
    const PREFIXES: [(&str, crate::ir::C4RelKind); 7] = [
        ("birel", BiRel),
        ("rel_u", RelUp),
        ("rel_d", RelDown),
        ("rel_l", RelLeft),
        ("rel_r", RelRight),
        ("rel_b", RelBack),
        ("rel", Rel),
    ];
    let keyword = func_lower.replace('-', "_");
    PREFIXES
        .iter()
        .find(|(prefix, _)| keyword.starts_with(prefix))
        .map(|&(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_c4_basic() {
        let input = "C4Context\n  Person(admin, \"Admin\")\n  System(sys, \"System\")\n  Rel(admin, sys, \"Uses\")\n  Boundary(b0, \"Boundary\") { SystemDb(db, \"DB\") }";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::C4);
        assert!(parsed.graph.c4.shapes.len() >= 3);
        assert_eq!(parsed.graph.c4.rels.len(), 1);
        assert!(parsed.graph.c4.boundaries.len() >= 2);
    }

    #[test]
    fn update_element_style_sets_only_the_given_fields_of_a_shape() {
        let input = "C4Container\n  Container(api, \"API\", \"Rust\")\n  UpdateElementStyle(api, $bgColor=\"red\", $borderColor=\"blue\")";
        let shape = &parse_mermaid(input).unwrap().graph.c4.shapes[0];
        assert_eq!(shape.bg_color.as_deref(), Some("red"));
        assert_eq!(shape.border_color.as_deref(), Some("blue"));
        assert_eq!(shape.font_color, None);
        assert_eq!(shape.techn.as_deref(), Some("Rust"));
    }

    #[test]
    fn update_element_style_reads_positional_arguments() {
        let input = "C4Container\n  Container(api, \"API\", \"Rust\")\n  UpdateElementStyle(api, \"red\", \"white\", \"blue\", \"a\", \"b\", \"sp\", \"Go\")";
        let shape = &parse_mermaid(input).unwrap().graph.c4.shapes[0];
        assert_eq!(shape.bg_color.as_deref(), Some("red"));
        assert_eq!(shape.font_color.as_deref(), Some("white"));
        assert_eq!(shape.border_color.as_deref(), Some("blue"));
        assert_eq!(shape.sprite.as_deref(), Some("sp"));
        assert_eq!(shape.techn.as_deref(), Some("Go"));
    }

    #[test]
    fn update_element_style_restyles_a_boundary_when_no_shape_has_the_id() {
        let input = "C4Context\n  Boundary(b0, \"B\") { Person(p, \"P\") }\n  UpdateElementStyle(b0, $fontColor=\"green\", $sprite=\"s\", $techn=\"x\")";
        let c4 = parse_mermaid(input).unwrap().graph.c4;
        let boundary = c4.boundaries.iter().find(|b| b.id == "b0").unwrap();
        assert_eq!(boundary.font_color.as_deref(), Some("green"));
        assert_eq!(boundary.sprite.as_deref(), Some("s"));
        assert_eq!(boundary.bg_color, None);
        assert_eq!(c4.shapes[0].font_color, None);
    }

    #[test]
    fn update_rel_style_sets_colours_and_offsets_that_are_numbers() {
        let input = "C4Context\n  Person(a, \"A\")\n  Person(b, \"B\")\n  Rel(a, b, \"x\")\n  Rel(b, a, \"y\")\n  UpdateRelStyle(b, a, $textColor=\"red\", $offsetX=\"12\", $offsetY=\"oops\")";
        let rels = parse_mermaid(input).unwrap().graph.c4.rels;
        assert_eq!(rels[1].text_color.as_deref(), Some("red"));
        assert_eq!(rels[1].line_color, None);
        assert_eq!(rels[1].offset_x, 12.0);
        assert_eq!(rels[1].offset_y, 0.0);
        assert_eq!(rels[0].text_color, None);
        assert_eq!(rels[0].offset_x, 0.0);
    }

    #[test]
    fn update_layout_config_keeps_only_counts_of_one_or_more() {
        let named = "C4Context\n  UpdateLayoutConfig($c4ShapeInRow=\"2\", $c4BoundaryInRow=\"0\")";
        let c4 = parse_mermaid(named).unwrap().graph.c4;
        assert_eq!(c4.c4_shape_in_row_override, Some(2));
        assert_eq!(c4.c4_boundary_in_row_override, None);
        let positional = "C4Context\n  UpdateLayoutConfig(\"x\", \"3\")";
        let c4 = parse_mermaid(positional).unwrap().graph.c4;
        assert_eq!(c4.c4_shape_in_row_override, None);
        assert_eq!(c4.c4_boundary_in_row_override, Some(3));
    }

    #[test]
    fn the_third_argument_of_a_person_or_system_is_its_description() {
        // mermaid.js: Person(alias, label, descr, sprite, tags, link). It
        // was read as a type and drawn as an italic "[text]".
        let input = "C4Context\n  Person(user, \"User\", \"Buys things\", \"icon\", \"t1\")\n  System(shop, \"Shop\", \"Sells things\")";
        let shapes = parse_mermaid(input).unwrap().graph.c4.shapes;
        assert_eq!(shapes[0].descr.as_deref(), Some("Buys things"));
        assert_eq!(shapes[0].type_label, None);
        assert_eq!(shapes[0].sprite.as_deref(), Some("icon"));
        assert_eq!(shapes[0].tags.as_deref(), Some("t1"));
        assert_eq!(shapes[1].descr.as_deref(), Some("Sells things"));
        assert_eq!(shapes[1].type_label, None);
    }

    #[test]
    fn relation_keywords_map_to_their_kinds() {
        use crate::ir::C4RelKind::*;
        let cases = [
            ("rel", Some(Rel)),
            ("relindex", Some(Rel)),
            ("birel", Some(BiRel)),
            ("birel_r", Some(BiRel)),
            ("rel_u", Some(RelUp)),
            ("rel_up", Some(RelUp)),
            ("rel_d", Some(RelDown)),
            ("rel_down", Some(RelDown)),
            ("rel_l", Some(RelLeft)),
            ("rel_left", Some(RelLeft)),
            ("rel_r", Some(RelRight)),
            ("rel-right", Some(RelRight)),
            ("rel_b", Some(RelBack)),
            ("rel_back", Some(RelBack)),
            ("person", None),
            ("", None),
        ];
        for (keyword, kind) in cases {
            assert_eq!(c4_rel_kind_for(keyword), kind, "{keyword}");
        }
    }

    #[test]
    fn a_container_keeps_technology_before_description() {
        let input = "C4Container\n  Container(api, \"API\", \"Rust\", \"Serves data\")";
        let shapes = parse_mermaid(input).unwrap().graph.c4.shapes;
        assert_eq!(shapes[0].techn.as_deref(), Some("Rust"));
        assert_eq!(shapes[0].descr.as_deref(), Some("Serves data"));
    }
}
