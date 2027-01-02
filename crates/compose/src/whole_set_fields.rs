use std::collections::HashMap;
use std::sync::Arc;

use crate::eval::{Field, FieldKey};

type StageCacheEntry = (usize, Arc<Field>, Vec<(usize, Arc<Field>)>);

/// Whole-set neighbourhood fields and intermediate stages retained across blocks of an evaluation.
#[derive(Clone, Default)]
pub(crate) struct WholeSetFields {
    fields: HashMap<FieldKey, Arc<Field>>,
    stages: HashMap<FieldKey, StageCacheEntry>,
}

impl WholeSetFields {
    pub(crate) fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.stages.is_empty()
    }

    pub(crate) fn field(&self, key: &FieldKey) -> Option<Arc<Field>> {
        self.fields.get(key).cloned()
    }

    pub(crate) fn stage(&self, key: &FieldKey) -> Option<StageCacheEntry> {
        self.stages.get(key).map(|(index, field, anchors)| (*index, Arc::clone(field), anchors.clone()))
    }

    pub(crate) fn insert_field(&mut self, key: FieldKey, field: Arc<Field>) {
        self.stages.remove(&key);
        self.fields.insert(key, field);
    }

    pub(crate) fn insert_stage(&mut self, key: FieldKey, filter_index: usize, field: Arc<Field>, anchors: Vec<(usize, Arc<Field>)>) {
        self.stages.insert(key, (filter_index, field, anchors));
    }
}
