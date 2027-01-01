//! An agent's id and the `name` in its definition.

use serde_json::Value;

/// The definition's `name`, from the agent's id when it has none: the id is
/// already in the URL, so asking for it twice only invites a mismatch. A
/// different name is kept, and the push warns, unless the controller sent a
/// `catalog` card, which is for ids of its own.
pub(crate) fn settle(
    agent: &str,
    package: &mut Value,
    cataloged: bool,
) -> Result<Option<String>, String> {
    let Some(definition) = package.as_object_mut() else {
        return Ok(None);
    };
    match definition.get("name") {
        None | Some(Value::Null) => {}
        Some(Value::String(name)) if name != agent && !name.is_empty() && !cataloged => {
            return Ok(Some(format!(
                "the definition's name is {name:?}, but sessions start this agent by its id, {agent:?}"
            )));
        }
        Some(_) => return Ok(None),
    }
    // Agentskit Core's rule for a name, narrower than the one for an id.
    let portable = agent
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !portable || agent.starts_with('-') || agent.ends_with('-') {
        return Err(format!(
            "agent: `name` is missing, and the id {agent:?} cannot be used as one: a name has lowercase letters, digits and hyphens"
        ));
    }
    definition.insert("name".into(), agent.into());
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_missing_name_is_the_id() {
        let mut package = json!({ "instructions": "Be brief." });
        assert_eq!(settle("bike-shop", &mut package, false), Ok(None));
        assert_eq!(package["name"], "bike-shop");
        crate::host::package(&package).unwrap();
    }

    #[test]
    fn an_id_that_cannot_be_a_name_says_so() {
        for id in ["My_agent", "-shop", "shop.v2"] {
            let error = settle(id, &mut json!({}), false).unwrap_err();
            assert!(error.contains("`name` is missing"), "{error}");
        }
    }

    #[test]
    fn a_different_name_is_kept_with_a_warning() {
        let mut package = json!({ "name": "other" });
        let warning = settle("a3", &mut package, false).unwrap().unwrap();
        assert!(warning.contains("other") && warning.contains("a3"));
        assert_eq!(package["name"], "other");
        // A controller's own ids come with a card and are meant to differ.
        assert_eq!(settle("a3", &mut package, true), Ok(None));
        assert_eq!(settle("other", &mut package, false), Ok(None));
    }
}
