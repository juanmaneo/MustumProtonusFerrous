//! `main.c`: ordinal, case-sensitive, NUL-terminated activation-class selection.
use crate::{HResult, CLASS_E_CLASSNOTAVAILABLE, S_OK};

pub const RECOGNIZER: &str = "Windows.Media.SpeechRecognition.SpeechRecognizer";
pub const LIST_CONSTRAINT: &str = "Windows.Media.SpeechRecognition.SpeechRecognitionListConstraint";
pub const SYNTHESIZER: &str = "Windows.Media.SpeechSynthesis.SpeechSynthesizer";

pub fn get_activation_factory(class_id: &str) -> HResult {
    if matches!(
        class_id.split('\0').next(),
        Some(RECOGNIZER | LIST_CONSTRAINT | SYNTHESIZER)
    ) {
        S_OK
    } else {
        CLASS_E_CLASSNOTAVAILABLE
    }
}

pub fn get_class_object() -> HResult {
    CLASS_E_CLASSNOTAVAILABLE
}
