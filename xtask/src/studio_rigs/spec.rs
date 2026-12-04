//! Read access to one rig's (or one light's) settings in rigs.json, with the generator's defaults

use super::blackbody::kelvin;
use super::vec3::Vec3;
use serde_json::{Map, Value};

/// One JSON object of rigs.json: a rig, a light, the floor, the tent
#[derive(Clone, Copy)]
pub struct Spec<'a> {
    map: &'a Map<String, Value>,
}

/// Named tints a spec may use instead of a temperature
const NAMED_TINTS: [(&str, Vec3); 3] = [("warm", [1.0, 0.972, 0.93]), ("cool", [0.93, 0.965, 1.0]), ("neu", [1.0, 1.0, 1.0])];

impl<'a> Spec<'a> {
    pub fn new(map: &'a Map<String, Value>) -> Spec<'a> {
        Spec { map }
    }

    pub fn has(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn opt(&self, key: &str) -> Option<f64> {
        self.map.get(key).and_then(Value::as_f64)
    }

    /// The number at `key`, `default` when unset
    pub fn number(&self, key: &str, default: f64) -> f64 {
        self.opt(key).unwrap_or(default)
    }

    /// Set and not zero or false
    pub fn on(&self, key: &str) -> bool {
        match self.map.get(key) {
            Some(Value::Bool(b)) => *b,
            Some(v) => v.as_f64().is_some_and(|x| x != 0.0),
            None => false,
        }
    }

    pub fn text(&self, key: &str, default: &'a str) -> &'a str {
        self.map.get(key).and_then(Value::as_str).unwrap_or(default)
    }

    pub fn list(&self, key: &str) -> Option<Vec<f64>> {
        self.map.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect())
    }

    /// A list of number pairs, such as `[[0.012, 0.6], [0.02, 2.5]]`
    pub fn pairs(&self, key: &str) -> Option<Vec<(f64, f64)>> {
        let items = self.map.get(key)?.as_array()?;
        Some(items.iter().filter_map(Value::as_array).filter_map(|p| Some((p.first()?.as_f64()?, p.get(1)?.as_f64()?))).collect())
    }

    pub fn child(&self, key: &str) -> Option<Spec<'a>> {
        self.map.get(key).and_then(Value::as_object).map(Spec::new)
    }

    /// A list of objects; a single object counts as a list of one
    pub fn children(&self, key: &str) -> Vec<Spec<'a>> {
        match self.map.get(key) {
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_object).map(Spec::new).collect(),
            Some(Value::Object(map)) => vec![Spec::new(map)],
            _ => Vec::new(),
        }
    }

    /// A colour: a temperature in kelvin, a named tint or RGB; `default` when unset
    pub fn tint(&self, key: &str, default: Vec3) -> Vec3 {
        match self.map.get(key) {
            Some(Value::Number(n)) => n.as_f64().map_or(default, kelvin),
            Some(Value::String(name)) => NAMED_TINTS.iter().find(|(n, _)| n == name).map_or(default, |(_, c)| *c),
            Some(Value::Array(_)) => match self.list(key).as_deref() {
                Some(&[r, g, b]) => [r, g, b],
                _ => default,
            },
            _ => default,
        }
    }

    /// A copy with `values` set (the generator's working values such as the exposure scale)
    pub fn with(&self, values: &[(&str, f64)]) -> Map<String, Value> {
        let mut map = self.map.clone();
        for &(key, v) in values {
            map.insert(key.to_owned(), Value::from(v));
        }
        map
    }
}
