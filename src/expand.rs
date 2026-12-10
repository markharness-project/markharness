use std::collections::BTreeMap;

use crate::model::{Scenario, Step};

/// `use:` を所属 Feature の共通手順の手順に置き換えた `steps`。
/// 名前が空、または共通手順に無いときは `None`。共通手順は入れ子にしない。
pub fn steps(
    scenario: &Scenario,
    procedures: &BTreeMap<String, Vec<String>>,
) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for step in &scenario.steps {
        match step {
            Step::Text(text) => out.push(text.clone()),
            Step::Use(u) => {
                let name = u.procedure.as_deref().map(str::trim)?;
                out.extend(procedures.get(name)?.iter().cloned());
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario(steps: &str) -> Scenario {
        serde_yaml_ng::from_str(&format!(
            "uid: 01J8AAAAAAAAAAAAAAAAAAAAAA\nid: sc-a\ntitle: t\nauthored_by: human\n\
             steps: {steps}\nresults: [r]\n"
        ))
        .unwrap()
    }

    fn procedures() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([(
            "login".to_string(),
            vec!["open".to_string(), "sign in".to_string()],
        )])
    }

    #[test]
    fn a_use_is_replaced_by_the_steps_of_the_procedure_in_place() {
        let s = scenario("[first, {use: login}, last]");
        assert_eq!(
            steps(&s, &procedures()),
            Some(vec![
                "first".into(),
                "open".into(),
                "sign in".into(),
                "last".into()
            ])
        );
    }

    #[test]
    fn the_name_of_a_use_is_trimmed() {
        let s = scenario(r#"[{use: " login "}]"#);
        assert_eq!(steps(&s, &procedures()).map(|v| v.len()), Some(2));
    }

    #[test]
    fn an_unknown_or_empty_name_cannot_be_expanded() {
        assert_eq!(steps(&scenario("[{use: other}]"), &procedures()), None);
        assert_eq!(steps(&scenario(r#"[{use: " "}]"#), &procedures()), None);
        assert_eq!(steps(&scenario("[{use: }]"), &procedures()), None);
    }
}
