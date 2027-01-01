use super::gauge::{SnowGauge, labelled};

pub fn summary(gauge: &SnowGauge) -> String {
    let depth = gauge.reading();
    labelled(depth)
}
