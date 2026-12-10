use std::collections::BTreeMap;

use crate::model::{Scenario, Step};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedSteps(Vec<String>);

impl ExpandedSteps {
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    #[cfg(test)]
    pub fn from_texts(texts: &[&str]) -> ExpandedSteps {
        ExpandedSteps(texts.iter().map(|t| t.to_string()).collect())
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
            Step::Text(text) => out.push(text.clone()),
            Step::Use(u) => match u.procedure.as_deref().map(str::trim) {
                None | Some("") => errors.push(ExpandError::EmptyName),
                Some(name) => match procedures.get(name) {
                    Some(texts) => out.extend(texts.iter().cloned()),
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
            steps(&s, &procedures()),
            Ok(ExpandedSteps::from_texts(&[
                "first", "open", "sign in", "last"
            ]))
        );
    }

    #[test]
    fn the_name_of_a_use_is_trimmed() {
        let s = scenario(r#"[{use: " login "}]"#);
        assert_eq!(steps(&s, &procedures()).map(|v| v.as_slice().len()), Ok(2));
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
