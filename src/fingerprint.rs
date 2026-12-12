use sha2::{Digest, Sha256};

use crate::expand::ExpandedSteps;

pub fn of_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    sha256_hex(normalized.as_bytes())
}

/// `git add` が格納する形のバイト列から取る。正規化しない。
pub fn of_stored(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn case_revision(steps: &ExpandedSteps, results: &[String]) -> String {
    sha256_hex(case_json(steps.as_slice(), results).as_bytes())
}

fn case_json(steps: &[String], results: &[String]) -> String {
    let mut out = String::from("{\"steps\":");
    push_string_array(&mut out, steps);
    out.push_str(",\"results\":");
    push_string_array(&mut out, results);
    out.push('}');
    out
}

fn push_string_array(out: &mut String, items: &[String]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_string(out, item);
    }
    out.push(']');
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn expanded(items: &[&str]) -> ExpandedSteps {
        ExpandedSteps::from_texts(items)
    }

    #[test]
    fn case_revision_hashes_the_fixed_json_form() {
        let (steps, results) = (expanded(&["a"]), strings(&["b"]));
        assert_eq!(
            case_json(steps.as_slice(), &results),
            r#"{"steps":["a"],"results":["b"]}"#
        );
        assert_eq!(
            case_revision(&steps, &results),
            "754834c5ff6eef46ecee859e252d1613502e7fa3006af1fa8c28d18c3f24853a"
        );
    }

    #[test]
    fn case_revision_escapes_only_quotes_backslashes_and_control_characters() {
        let steps = expanded(&["a\"\\\n\r\t\u{8}\u{c}\u{1}\u{1f} é 日本"]);
        let results = strings(&["x"]);
        assert_eq!(
            case_json(steps.as_slice(), &results),
            "{\"steps\":[\"a\\\"\\\\\\n\\r\\t\\b\\f\\u0001\\u001f é 日本\"],\"results\":[\"x\"]}"
        );
        assert_eq!(
            case_revision(&steps, &results),
            "d69782b4735578f251e731ea57954336b25981ee1f5f4e245b08940c0440c28d"
        );
    }

    #[test]
    fn case_revision_does_not_normalize_line_breaks() {
        let results = strings(&["y"]);
        assert_eq!(
            case_revision(&expanded(&["a\r\nb"]), &results),
            "bb7a54d4f2fc04abb783419c67df07fb0208b630e10578a5d96c5a230395bb4b"
        );
        assert_ne!(
            case_revision(&expanded(&["a\r\nb"]), &results),
            case_revision(&expanded(&["a\nb"]), &results)
        );
    }

    #[test]
    fn case_revision_tells_steps_from_results() {
        let a = case_revision(&expanded(&["a", "b"]), &[]);
        let b = case_revision(&expanded(&["a"]), &strings(&["b"]));
        let c = case_revision(&expanded(&[]), &strings(&["a", "b"]));
        assert_eq!(
            a,
            "5114af390b9bfba9d3a949c435c6a44484e8862c58a7d7c6b2c3744853ef4632"
        );
        assert!(a != b && b != c && a != c);
    }

    #[test]
    fn is_the_lowercase_hex_sha256() {
        assert_eq!(
            of_text("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn of_stored_is_the_lowercase_hex_sha256_without_normalization() {
        assert_eq!(
            of_stored(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_ne!(of_stored(b"a\r\nb"), of_stored(b"a\nb"));
    }

    #[test]
    fn crlf_and_lf_give_the_same_value() {
        assert_eq!(of_text("a\r\nb\r\n"), of_text("a\nb\n"));
    }

    #[test]
    fn a_lone_cr_is_kept() {
        assert_ne!(of_text("a\rb"), of_text("a\nb"));
    }

    #[test]
    fn everything_else_changes_the_value() {
        let base = of_text("A B\n");
        for changed in ["A  B\n", "A\tB\n", " A B\n", "A B", "A B\n\n"] {
            assert_ne!(of_text(changed), base, "{changed:?}");
        }
    }
}
