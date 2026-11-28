use super::{ParseOutput, preprocess_input};
use crate::ir::{DiagramKind, Direction, Graph};
use anyhow::Result;
use std::collections::HashMap;

pub(super) fn parse_gitgraph_diagram(input: &str) -> Result<ParseOutput> {
    let mut graph = Graph::new();
    graph.kind = DiagramKind::GitGraph;
    graph.direction = Direction::LeftRight;
    let (lines, init_config) = preprocess_input(input)?;

    let mut branch_heads: HashMap<String, Option<String>> = HashMap::new();
    let mut branch_insertion: HashMap<String, usize> = HashMap::new();

    let main_branch = "main".to_string();
    graph.gitgraph.main_branch = main_branch.clone();
    branch_heads.insert(main_branch.clone(), None);
    branch_insertion.insert(main_branch.clone(), 0);
    graph.gitgraph.branches.push(crate::ir::GitGraphBranch {
        name: main_branch.clone(),
        order: Some(0.0),
        insertion_index: 0,
    });

    let mut current_branch = main_branch;
    let mut commit_seq: usize = 0;
    let mut rng = GitGraphIdRng::new(hash_seed(input));

    for raw_line in lines {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("gitgraph") {
            continue;
        }
        if let Some(direction) = parse_gitgraph_direction(line) {
            graph.direction = direction;
            continue;
        }
        if lower.starts_with("branch ") {
            let name = line.get(7..).unwrap_or("").trim();
            if !name.is_empty() {
                let order = extract_gitgraph_order(line);
                let head = branch_heads.get(&current_branch).cloned().unwrap_or(None);
                branch_heads.insert(name.to_string(), head);
                if !branch_insertion.contains_key(name) {
                    let idx = graph.gitgraph.branches.len();
                    branch_insertion.insert(name.to_string(), idx);
                    graph.gitgraph.branches.push(crate::ir::GitGraphBranch {
                        name: name.to_string(),
                        order,
                        insertion_index: idx,
                    });
                }
                current_branch = name.to_string();
            }
            continue;
        }
        if lower.starts_with("checkout ") || lower.starts_with("switch ") {
            let name = if lower.starts_with("checkout ") {
                line.get(9..).unwrap_or("").trim()
            } else {
                line.get(7..).unwrap_or("").trim()
            };
            if !name.is_empty() {
                current_branch = name.to_string();
                branch_heads.entry(current_branch.clone()).or_insert(None);
                if !branch_insertion.contains_key(name) {
                    let idx = graph.gitgraph.branches.len();
                    branch_insertion.insert(name.to_string(), idx);
                    graph.gitgraph.branches.push(crate::ir::GitGraphBranch {
                        name: name.to_string(),
                        order: None,
                        insertion_index: idx,
                    });
                }
            }
            continue;
        }
        if lower.starts_with("merge ") {
            let from_branch = line.get(6..).unwrap_or("").trim();
            if from_branch.is_empty() {
                continue;
            }
            let from_head = branch_heads.get(from_branch).cloned().unwrap_or(None);
            let current_head = branch_heads.get(&current_branch).cloned().unwrap_or(None);
            if from_head.is_none() && current_head.is_none() {
                continue;
            }
            let mut parents = Vec::new();
            if let Some(parent) = current_head.clone() {
                parents.push(parent);
            }
            if let Some(parent) = from_head.clone() {
                parents.push(parent);
            }

            let (id, custom_id) = extract_gitgraph_id(line)
                .map(|value| (value, true))
                .unwrap_or_else(|| {
                    let hex = rng.next_hex(7);
                    (format!("{commit_seq}-{hex}"), false)
                });
            let tags = extract_gitgraph_tags(line);
            let custom_type = extract_gitgraph_commit_type(line);
            let commit = crate::ir::GitGraphCommit {
                id: id.clone(),
                message: Some(format!(
                    "merged branch {} into {}",
                    from_branch, current_branch
                )),
                seq: commit_seq,
                commit_type: crate::ir::GitGraphCommitType::Merge,
                custom_type,
                tags,
                parents,
                branch: current_branch.clone(),
                custom_id,
            };
            commit_seq += 1;
            graph.gitgraph.commits.push(commit);
            branch_heads.insert(current_branch.clone(), Some(id));
            continue;
        }
        if lower.starts_with("commit") {
            let (id, custom_id) = extract_gitgraph_id(line)
                .map(|value| (value, true))
                .unwrap_or_else(|| {
                    let hex = rng.next_hex(7);
                    (format!("{commit_seq}-{hex}"), false)
                });
            let tags = extract_gitgraph_tags(line);
            let commit_type =
                extract_gitgraph_commit_type(line).unwrap_or(crate::ir::GitGraphCommitType::Normal);
            let parents = branch_heads
                .get(&current_branch)
                .cloned()
                .unwrap_or(None)
                .map(|parent| vec![parent])
                .unwrap_or_default();
            let message = extract_gitgraph_message(line);
            let commit = crate::ir::GitGraphCommit {
                id: id.clone(),
                message,
                seq: commit_seq,
                commit_type,
                custom_type: None,
                tags,
                parents,
                branch: current_branch.clone(),
                custom_id,
            };
            commit_seq += 1;
            graph.gitgraph.commits.push(commit);
            branch_heads.insert(current_branch.clone(), Some(id));
            continue;
        }
    }

    Ok(ParseOutput { graph, init_config })
}

fn parse_gitgraph_direction(line: &str) -> Option<Direction> {
    let trimmed = line.trim();
    if trimmed.eq_ignore_ascii_case("LR") {
        return Some(Direction::LeftRight);
    }
    if trimmed.eq_ignore_ascii_case("TB") {
        return Some(Direction::TopDown);
    }
    if trimmed.eq_ignore_ascii_case("BT") {
        return Some(Direction::BottomTop);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("direction") {
        let token = rest.trim();
        if token.eq_ignore_ascii_case("lr") {
            return Some(Direction::LeftRight);
        }
        if token.eq_ignore_ascii_case("tb") {
            return Some(Direction::TopDown);
        }
        if token.eq_ignore_ascii_case("bt") {
            return Some(Direction::BottomTop);
        }
    }
    None
}

fn extract_gitgraph_id(line: &str) -> Option<String> {
    extract_gitgraph_attr(line, "id")
}

fn extract_gitgraph_message(line: &str) -> Option<String> {
    extract_gitgraph_attr(line, "msg")
}

fn extract_gitgraph_commit_type(line: &str) -> Option<crate::ir::GitGraphCommitType> {
    let raw = extract_gitgraph_attr(line, "type")?;
    match raw.to_ascii_uppercase().as_str() {
        "NORMAL" => Some(crate::ir::GitGraphCommitType::Normal),
        "REVERSE" => Some(crate::ir::GitGraphCommitType::Reverse),
        "HIGHLIGHT" => Some(crate::ir::GitGraphCommitType::Highlight),
        _ => None,
    }
}

fn extract_gitgraph_order(line: &str) -> Option<f32> {
    let raw = extract_gitgraph_attr(line, "order")?;
    raw.parse::<f32>().ok()
}

fn extract_gitgraph_tags(line: &str) -> Vec<String> {
    extract_gitgraph_attrs(line, "tag")
}

fn extract_gitgraph_attrs(line: &str, key: &str) -> Vec<String> {
    let mut values = Vec::new();
    let lower = line.to_ascii_lowercase();
    let needle = format!("{}:", key);
    let mut start = 0;
    while let Some(idx) = lower[start..].find(&needle) {
        let offset = start + idx;
        if let Some((value, next)) = extract_gitgraph_attr_at(line, offset + needle.len()) {
            values.push(value);
            start = next;
        } else {
            break;
        }
    }
    values
}

fn extract_gitgraph_attr_at(line: &str, start: usize) -> Option<(String, usize)> {
    let bytes = line.as_bytes();
    let mut idx = start;
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    if idx >= bytes.len() {
        return None;
    }
    let first = bytes[idx] as char;
    if first == '"' || first == '\'' {
        idx += 1;
        let begin = idx;
        while idx < bytes.len() && bytes[idx] as char != first {
            idx += 1;
        }
        let value = String::from_utf8_lossy(&bytes[begin..idx]).to_string();
        let next = (idx + 1).min(bytes.len());
        return Some((value, next));
    }
    let begin = idx;
    while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() && bytes[idx] != b',' {
        idx += 1;
    }
    let value = String::from_utf8_lossy(&bytes[begin..idx]).to_string();
    Some((value, idx))
}

fn hash_seed(input: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    input.hash(&mut hasher);
    hasher.finish()
}

struct GitGraphIdRng {
    state: u64,
}

impl GitGraphIdRng {
    fn new(seed: u64) -> Self {
        let seed = if seed == 0 {
            0xA5A5_A5A5_5A5A_5A5A
        } else {
            seed
        };
        Self { state: seed }
    }

    fn next_u32(&mut self) -> u32 {
        // xorshift64*
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        (x >> 32) as u32
    }

    fn next_hex(&mut self, len: usize) -> String {
        let mut out = String::with_capacity(len);
        for _ in 0..len {
            let val = (self.next_u32() & 0xF) as u8;
            out.push(std::char::from_digit(val as u32, 16).unwrap_or('0'));
        }
        out
    }
}

fn extract_gitgraph_attr(line: &str, key: &str) -> Option<String> {
    let needle = format!("{}:", key);
    let idx = line.find(&needle)?;
    let mut rest = line[idx + needle.len()..].trim_start();
    if rest.is_empty() {
        return None;
    }
    let first = rest.chars().next()?;
    if first == '"' || first == '\'' {
        rest = &rest[1..];
        if let Some(end) = rest.find(first) {
            return Some(rest[..end].to_string());
        }
        return Some(rest.to_string());
    }
    let end = rest
        .find(|ch: char| ch.is_whitespace() || ch == ',')
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_mermaid;

    #[test]
    fn parse_gitgraph_basic() {
        let input = "gitGraph\n  commit\n  branch feature\n  checkout feature\n  commit id:\"F1\"\n  checkout main\n  merge feature";
        let parsed = parse_mermaid(input).unwrap();
        assert_eq!(parsed.graph.kind, DiagramKind::GitGraph);
        assert!(parsed.graph.gitgraph.commits.len() >= 3);
        assert!(parsed.graph.gitgraph.branches.len() >= 2);
    }
}
