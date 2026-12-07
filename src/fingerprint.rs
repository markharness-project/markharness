use sha2::{Digest, Sha256};

/// 要求の `statement` と機能の `description` の fingerprint(TKT-DM-FP-001)。
/// 正規化は CRLF → LF だけ。連続空白・タブ・インデント・末尾改行は保つ。
pub fn of_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    let digest = Sha256::digest(normalized.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_the_lowercase_hex_sha256() {
        assert_eq!(
            of_text("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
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
