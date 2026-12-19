//! Timestamped annotations attached to a task. Unlike the single rich notes
//! body, annotations are an append-only log of short notes with their own time.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::AnnotationId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    pub id: AnnotationId,
    pub at: DateTime<Utc>,
    pub text: String,
}

impl Annotation {
    pub fn new(text: impl Into<String>, at: DateTime<Utc>) -> Self {
        Self {
            id: AnnotationId::new(),
            at,
            text: text.into(),
        }
    }
}
