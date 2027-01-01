use std::fmt::Display;

pub struct SnowGauge {
    pub resort: String,
    pub depth_cm: u32,
}

pub enum Reading {
    Measured(u32),
    Missing { reason: String },
}

pub trait Measure: Display {
    fn reading(&self) -> Reading;
}

impl SnowGauge {
    pub fn reading(&self) -> u32 {
        self.depth_cm
    }

    pub fn reset(&mut self) {
        self.depth_cm = 0;
    }
}

impl Display for SnowGauge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.resort)
    }
}

impl Measure for SnowGauge {
    fn reading(&self) -> Reading {
        Reading::Measured(self.depth_cm)
    }
}

pub fn labelled<T: Display>(value: T) -> String {
    value.to_string()
}

impl SnowGauge
where
    SnowGauge: Display,
{
    pub fn is_bare(&self) -> bool {
        self.depth_cm == 0
    }
}
