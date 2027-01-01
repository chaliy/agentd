//! The words of a turn that failed for its provider.
//!
//! Agentskit Core says to "ask an administrator to check the provider in
//! Models", a page of the hosted product. The sentence becomes a message of
//! the conversation, so people read it in apps that have no such page.
//!
//! Decision: it is reworded before the event is committed, not at each read:
//! messages, events, streams, exports and the feed then agree. Core
//! recognizes such a message by its `error_code`, never shown to the model,
//! so new words change nothing for the turns after it.

use agentskit_contracts::user_facing_error::codes::PROVIDER_MISCONFIGURED;
use agentskit_core::events::EventData;
use agentskit_core::message::ContentPart;

const HOSTED: &str = "Ask an administrator to check the provider in Models.";
const HERE: &str = "Check that the agent's provider exists and that its key works.";

/// Replace the hosted sentence in a failed turn's message and error.
pub(crate) fn reword(data: &mut EventData) {
    let fix = |text: &mut String| {
        if text.contains(HOSTED) {
            *text = text.replace(HOSTED, HERE);
        }
    };
    match data {
        EventData::OutputMessageCompleted(done)
            if done.error_code.as_deref() == Some(PROVIDER_MISCONFIGURED) =>
        {
            for part in &mut done.message.content {
                if let ContentPart::Text(part) = part {
                    fix(&mut part.text);
                }
            }
        }
        EventData::TurnFailed(failed)
            if failed.error_code.as_deref() == Some(PROVIDER_MISCONFIGURED) =>
        {
            fix(&mut failed.error);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentskit_contracts::user_facing_error::UserFacingError;
    use agentskit_core::events::TurnFailedData;

    fn reworded(code: &str, error: String) -> String {
        let mut data = EventData::TurnFailed(TurnFailedData {
            turn_id: agentskit_contracts::typed_id::TurnId::new(),
            error,
            error_code: Some(code.into()),
            error_fields: None,
            error_disclosure: None,
        });
        reword(&mut data);
        let EventData::TurnFailed(failed) = data else {
            unreachable!()
        };
        failed.error
    }

    /// Fails when an upgrade changes Core's sentence, which this replaces.
    #[test]
    fn a_missing_provider_is_told_in_words_that_fit_agentd() {
        let core = UserFacingError::new(PROVIDER_MISCONFIGURED).fallback_message();
        assert_eq!(
            reworded(PROVIDER_MISCONFIGURED, core),
            "The AI provider is not set up correctly. Check that the agent's provider exists and that its key works."
        );
    }

    #[test]
    fn other_errors_keep_their_words() {
        assert_eq!(reworded("processing_error", HOSTED.into()), HOSTED);
    }
}
