use kiln_core::{DatasetId, GeomKind};
use kiln_settings::Scalar;
use kiln_store::{FeatureView, Value};

use crate::LayerZoomRule;
use crate::features::{OutFeature, OutValue, out_value};
use crate::rule::{Source, step_zoom};

impl LayerZoomRule {
    // Whether the unit takes this feature of `ds` (classes, class rules, functions); part keeps aside.
    pub fn selects(&self, ds: DatasetId, feature: &FeatureView<'_>) -> bool {
        self.evaluate(ds, feature).is_some()
    }

    // The feature as the layer outputs it at this zoom (geometry aside); None when not selected.
    // In a line layer only `class` is filled: the other attributes come from the range tuples.
    pub(crate) fn evaluate(&self, ds: DatasetId, f: &FeatureView<'_>) -> Option<OutFeature> {
        let s = self.dataset(ds)?;
        let at = s.classes.binary_search(&f.class()).ok()?;
        let key = &s.keys[at];
        let order = *s.candidates[at].iter().find(|&&c| {
            self.classes[usize::from(c)]
                .matches
                .as_ref()
                .is_none_or(|m| {
                    f.attr(&m.attr)
                        .is_some_and(|v| m.values.iter().any(|s| equal(v, s)))
                })
        })?;
        let class = &self.classes[usize::from(order)];
        let area = f.area_m2();
        let shown = class.min_zoom <= self.zoom
            && class.by.as_ref().is_none_or(|by| {
                f.attr(&by.attr)
                    .and_then(number)
                    .and_then(|v| step_zoom(&by.steps, v))
                    .is_some_and(|z| z <= self.zoom)
            })
            && (class.by_area.is_empty()
                || step_zoom(&class.by_area, area).is_some_and(|z| z <= self.zoom))
            && class
                .area_m2
                .is_none_or(|(lo, hi)| lo <= area && area <= hi);
        if !shown {
            return None;
        }
        let line = self.kind == GeomKind::Line;
        let attrs: Vec<Option<OutValue>> = self
            .attrs
            .iter()
            .map(|a| match &a.source {
                Source::Class => Some(OutValue::Str(class.out.clone())),
                _ if line || !self.attr_active(a, area) => None,
                Source::Path(path) => f.attr(path).map(out_value),
                Source::Fn(func) => (func.feature)(f, key),
            })
            .collect();
        if class.require.iter().any(|&r| attrs[r].is_none()) {
            return None;
        }
        Some(OutFeature {
            id: f.id(),
            tiebreak: f.tiebreak(),
            class_order: order,
            attrs,
            geom: 0,
        })
    }
}

fn number(v: Value<'_>) -> Option<f64> {
    match v {
        Value::Int(i) => Some(i as f64),
        Value::Float(x) => Some(x),
        _ => None,
    }
}

fn equal(v: Value<'_>, s: &Scalar) -> bool {
    match (v, s) {
        (Value::Bool(a), Scalar::Bool(b)) => a == *b,
        (Value::Str(a), Scalar::Str(b)) => a == b,
        (Value::StrList(l), Scalar::Str(b)) => l.iter().any(|a| a == b),
        (v, Scalar::Int(b)) => number(v).is_some_and(|a| a == *b as f64),
        (v, Scalar::Float(b)) => number(v).is_some_and(|a| a == *b),
        _ => false,
    }
}
