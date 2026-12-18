use std::collections::BTreeMap;

use crate::model::{Scenario, Step};

/// 展開後の1つの手順。共通手順から来たときは、その名前を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStep {
    pub text: String,
    pub procedure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedSteps(Vec<ExpandedStep>);

impl ExpandedSteps {
    pub fn as_slice(&self) -> &[ExpandedStep] {
        &self.0
    }

    pub fn texts(&self) -> Vec<&str> {
        self.0.iter().map(|s| s.text.as_str()).collect()
    }

    #[cfg(test)]
    pub fn from_texts(texts: &[&str]) -> ExpandedSteps {
        ExpandedSteps(
            texts
                .iter()
                .map(|t| ExpandedStep {
                    text: t.to_string(),
                    procedure: None,
                })
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpandError {
    EmptyName,
    UnknownProcedure(String),
}

pub fn steps(
    scenario: &Scenario,
    procedures: &BTreeMap<String, Vec<String>>,
) -> Result<ExpandedSteps, Vec<ExpandError>> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for step in &scenario.steps {
        match step {
            Step::Text(text) => out.push(ExpandedStep {
                text: text.clone(),
                procedure: None,
            }),
            Step::Use(u) => match u.procedure.as_deref().map(str::trim) {
                None | Some("") => errors.push(ExpandError::EmptyName),
                Some(name) => match procedures.get(name) {
                    Some(texts) => out.extend(texts.iter().map(|text| ExpandedStep {
                        text: text.clone(),
                        procedure: Some(name.to_string()),
                    })),
                    None => errors.push(ExpandError::UnknownProcedure(name.to_string())),
                },
            },
        }
    }
    if errors.is_empty() {
        Ok(ExpandedSteps(out))
    } else {
        Err(errors)
    }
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
            steps(&s, &procedures()).map(|v| v.texts().join("|")),
            Ok("first|open|sign in|last".to_string())
        );
    }

    #[test]
    fn each_step_from_a_use_names_its_procedure_and_a_text_step_does_not() {
        let s = scenario("[first, {use: login}]");
        let expanded = steps(&s, &procedures()).unwrap();
        let origins: Vec<(&str, Option<&str>)> = expanded
            .as_slice()
            .iter()
            .map(|s| (s.text.as_str(), s.procedure.as_deref()))
            .collect();
        assert_eq!(
            origins,
            vec![
                ("first", None),
                ("open", Some("login")),
                ("sign in", Some("login")),
            ]
        );
    }

    #[test]
    fn the_origin_of_a_step_does_not_change_the_case_revision() {
        let s = scenario("[first, {use: login}]");
        let expanded = steps(&s, &procedures()).unwrap();
        let results = ["r".to_string()];
        assert_eq!(
            crate::fingerprint::case_revision(&expanded, &results),
            crate::fingerprint::case_revision(
                &ExpandedSteps::from_texts(&["first", "open", "sign in"]),
                &results
            )
        );
    }

    #[test]
    fn the_name_of_a_use_is_trimmed() {
        let s = scenario(r#"[{use: " login "}]"#);
        assert_eq!(steps(&s, &procedures()).map(|v| v.texts().len()), Ok(2));
    }

    #[test]
    fn every_use_that_cannot_be_expanded_is_reported() {
        let s = scenario(r#"[{use: other}, {use: " "}, {use: }, {use: login}]"#);
        assert_eq!(
            steps(&s, &procedures()),
            Err(vec![
                ExpandError::UnknownProcedure("other".to_string()),
                ExpandError::EmptyName,
                ExpandError::EmptyName,
            ])
        );
    }
}
