//! The arguments a tool of this image is made with: the `arguments` of
//! its template.

use serde::{Deserialize, Serialize};

// Every member is stated here and nowhere else: `--schema` prints this
// type's JSON Schema, which is the `schema` of the image's
// `.diverge/DIVERGE.md`, and `/register` reads the arguments as this
// type. An unknown member is refused, so a misspelled setting is never
// silently ignored.
//
// The doc comments here are the schema's descriptions: write them for
// whoever makes a tool of the image.

/// Whose accounts the tool acts as.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    /// The Identity-Diverge-Network tool whose accounts this tool acts
    /// as, by its tool template's id. Left out, the tool acts as no
    /// account: it only reads what is public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(equal = 64), pattern(r"^[0-9a-f]{64}$"))]
    pub identity_diverge_network: Option<String>,
}

impl Arguments {
    /// What is wrong with the arguments as they are written, or `None`
    /// where nothing is.
    pub fn refused(&self) -> Option<String> {
        let id = self.identity_diverge_network.as_deref()?;
        let written = id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (!written).then(|| format!("`identity_diverge_network` is a tool template's id, 64 lowercase hexadecimal characters, and {id:?} is not"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identity_tool_is_named_or_left_out() {
        let id = "a1".repeat(32);
        let arguments: Arguments = serde_json::from_value(serde_json::json!({ "identity_diverge_network": id })).expect("the identity tool");
        assert_eq!((arguments.refused(), arguments.identity_diverge_network), (None, Some(id)));
        let arguments: Arguments = serde_json::from_str("{}").expect("no identity tool");
        assert_eq!((arguments.refused(), arguments), (None, Arguments::default()));
        // Nothing else is taken.
        assert!(serde_json::from_str::<Arguments>(r#"{"namespace":"my-team"}"#).is_err());
        assert!(serde_json::from_str::<Arguments>(r#"{"identity_diverge_network":7}"#).is_err());
    }

    #[test]
    fn a_template_id_is_64_lowercase_hexadecimal_characters() {
        for id in ["", "my-team", &"a".repeat(63), &"a".repeat(65), &"A1".repeat(32), &"g".repeat(64), &format!("sha256:{}", "a".repeat(57))] {
            assert!(Arguments { identity_diverge_network: Some(id.to_string()) }.refused().is_some(), "{id}");
        }
    }
}
