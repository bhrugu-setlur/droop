use std::collections::{HashMap, HashSet};
use std::fmt;

pub type StaticNodeId = usize;
pub const GROUND_NODE: StaticNodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeClass {
    Grid,
    InstanceTerminal,
    BoundaryPin,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericRange {
    pub minimum: f64,
    pub maximum: f64,
}

impl NumericRange {
    fn include(&mut self, value: f64) {
        self.minimum = self.minimum.min(value);
        self.maximum = self.maximum.max(value);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Decimal {
    pub mantissa: i128,
    pub exponent: i32,
}

impl Decimal {
    pub const ZERO: Self = Self {
        mantissa: 0,
        exponent: 0,
    };

    /// Parses a plain decimal or scientific-notation token without engineering
    /// suffixes. The mantissa deliberately keeps trailing zeroes because they
    /// define the source token's precision.
    pub fn from_token(token: &str) -> Result<Self, SpiceError> {
        if token.is_empty() {
            return Err(SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "value is empty".to_owned(),
            });
        }

        let exponent_at = token.find('e').or_else(|| token.find('E'));
        let (significand, exponent_text) = match exponent_at {
            Some(index) => (&token[..index], Some(&token[index + 1..])),
            None => (token, None),
        };
        let scientific_exponent = match exponent_text {
            Some(text) if !text.is_empty() => {
                text.parse::<i32>()
                    .map_err(|_| SpiceError::InvalidDecimal {
                        token: token.to_owned(),
                        message: "scientific exponent is not a signed decimal integer".to_owned(),
                    })?
            }
            Some(_) => {
                return Err(SpiceError::InvalidDecimal {
                    token: token.to_owned(),
                    message: "scientific exponent is empty".to_owned(),
                });
            }
            None => 0,
        };

        let (negative, unsigned) = match significand.as_bytes().first() {
            Some(b'-') => (true, &significand[1..]),
            Some(b'+') => (false, &significand[1..]),
            _ => (false, significand),
        };
        if unsigned.is_empty() {
            return Err(SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "significand has no digits".to_owned(),
            });
        }

        let mut digits = String::new();
        let mut seen_decimal_point = false;
        let mut fractional_digits = 0u32;
        for character in unsigned.chars() {
            match character {
                '0'..='9' => {
                    digits.push(character);
                    if seen_decimal_point {
                        fractional_digits = fractional_digits.checked_add(1).ok_or_else(|| {
                            SpiceError::InvalidDecimal {
                                token: token.to_owned(),
                                message: "too many fractional digits".to_owned(),
                            }
                        })?;
                    }
                }
                '.' if !seen_decimal_point => seen_decimal_point = true,
                _ => {
                    return Err(SpiceError::InvalidDecimal {
                        token: token.to_owned(),
                        message: "significand is not a decimal number".to_owned(),
                    });
                }
            }
        }
        if digits.is_empty() {
            return Err(SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "significand has no digits".to_owned(),
            });
        }

        let unsigned_mantissa = digits
            .parse::<i128>()
            .map_err(|_| SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "significand does not fit in the exact decimal representation".to_owned(),
            })?;
        let mantissa = if negative {
            unsigned_mantissa
                .checked_neg()
                .ok_or_else(|| SpiceError::InvalidDecimal {
                    token: token.to_owned(),
                    message: "significand does not fit in the exact decimal representation"
                        .to_owned(),
                })?
        } else {
            unsigned_mantissa
        };
        let fractional_digits =
            i32::try_from(fractional_digits).map_err(|_| SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "too many fractional digits".to_owned(),
            })?;
        let exponent = scientific_exponent
            .checked_sub(fractional_digits)
            .ok_or_else(|| SpiceError::InvalidDecimal {
                token: token.to_owned(),
                message: "decimal exponent is out of range".to_owned(),
            })?;

        Ok(Self { mantissa, exponent })
    }

    pub fn half_unit_in_last_place(self) -> Result<Self, SpiceError> {
        let exponent = self.exponent.checked_sub(1).ok_or_else(|| {
            SpiceError::DecimalArithmetic("half-unit exponent is out of range".to_owned())
        })?;
        Ok(Self {
            mantissa: 5,
            exponent,
        })
    }

    pub fn checked_add(self, other: Self) -> Result<Self, SpiceError> {
        let exponent = self.exponent.min(other.exponent);
        let left = self.rescaled_mantissa(exponent)?;
        let right = other.rescaled_mantissa(exponent)?;
        let mantissa = left.checked_add(right).ok_or_else(|| {
            SpiceError::DecimalArithmetic("decimal addition overflowed".to_owned())
        })?;
        Ok(Self { mantissa, exponent })
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, SpiceError> {
        let exponent = self.exponent.min(other.exponent);
        let left = self.rescaled_mantissa(exponent)?;
        let right = other.rescaled_mantissa(exponent)?;
        let mantissa = left.checked_sub(right).ok_or_else(|| {
            SpiceError::DecimalArithmetic("decimal subtraction overflowed".to_owned())
        })?;
        Ok(Self { mantissa, exponent })
    }

    pub fn to_f64(self) -> f64 {
        (self.mantissa as f64) * 10_f64.powi(self.exponent)
    }

    fn rescaled_mantissa(self, exponent: i32) -> Result<i128, SpiceError> {
        debug_assert!(exponent <= self.exponent);
        if self.mantissa == 0 {
            return Ok(0);
        }
        let shift = self.exponent.checked_sub(exponent).ok_or_else(|| {
            SpiceError::DecimalArithmetic("decimal exponent is out of range".to_owned())
        })?;
        let shift = u32::try_from(shift).map_err(|_| {
            SpiceError::DecimalArithmetic("decimal exponent is out of range".to_owned())
        })?;
        let scale = 10_i128.checked_pow(shift).ok_or_else(|| {
            SpiceError::DecimalArithmetic(
                "decimal scale exceeds the exact representation".to_owned(),
            )
        })?;
        self.mantissa.checked_mul(scale).ok_or_else(|| {
            SpiceError::DecimalArithmetic(
                "decimal scale exceeds the exact representation".to_owned(),
            )
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecimalInterval {
    pub lower: Decimal,
    pub upper: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticResistor {
    pub name: String,
    pub a: StaticNodeId,
    pub b: StaticNodeId,
    pub ohms: f64,
    pub conductance_siemens: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticSink {
    pub name: String,
    pub node: StaticNodeId,
    pub current_amps: f64,
    pub current_token: String,
    pub current_decimal: Decimal,
    pub current_half_unit: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FixedVoltage {
    pub name: String,
    pub node: StaticNodeId,
    pub volts: f64,
    pub voltage_token: String,
    pub voltage_decimal: Decimal,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StaticPdnStatistics {
    pub grid_node_count: usize,
    pub instance_terminal_node_count: usize,
    pub boundary_pin_node_count: usize,
    pub resistance_ohms: Option<NumericRange>,
    pub conductance_siemens: Option<NumericRange>,
    pub signed_current_amps: Option<NumericRange>,
    pub absolute_current_amps: Option<NumericRange>,
    pub current_rounding_half_units: Option<NumericRange>,
    pub signed_current_sum_amps: f64,
    pub absolute_current_sum_amps: f64,
    pub signed_current_sum_decimal: Decimal,
    pub current_rounding_half_unit_sum: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticPdn {
    pub node_names: Vec<String>,
    pub resistors: Vec<StaticResistor>,
    pub sinks: Vec<StaticSink>,
    pub fixed_voltages: Vec<FixedVoltage>,
    pub statistics: StaticPdnStatistics,
    node_classes: Vec<Option<NodeClass>>,
    node_lookup: HashMap<String, StaticNodeId>,
    dbu_per_micron: Option<u32>,
}

impl StaticPdn {
    fn new() -> Self {
        let mut node_lookup = HashMap::new();
        node_lookup.insert("0".to_owned(), GROUND_NODE);
        Self {
            node_names: vec!["0".to_owned()],
            resistors: Vec::new(),
            sinks: Vec::new(),
            fixed_voltages: Vec::new(),
            statistics: StaticPdnStatistics::default(),
            node_classes: vec![None],
            node_lookup,
            dbu_per_micron: None,
        }
    }

    pub fn node_id(&self, name: &str) -> Option<StaticNodeId> {
        self.node_lookup.get(name).copied()
    }

    pub fn node_class(&self, node: StaticNodeId) -> Option<NodeClass> {
        self.node_classes.get(node).copied().flatten()
    }

    pub fn attach_dbu_per_micron(&mut self, dbu_per_micron: u32) -> Result<(), SpiceError> {
        if dbu_per_micron == 0 {
            return Err(SpiceError::InvalidDbuPerMicron);
        }
        if self.dbu_per_micron.is_some() {
            return Err(SpiceError::DbuPerMicronAlreadyAttached);
        }
        self.dbu_per_micron = Some(dbu_per_micron);
        Ok(())
    }

    pub fn dbu_per_micron(&self) -> Result<u32, SpiceError> {
        self.dbu_per_micron.ok_or(SpiceError::MissingDbuPerMicron)
    }

    pub fn current_interval(&self) -> Result<DecimalInterval, SpiceError> {
        Ok(DecimalInterval {
            lower: self
                .statistics
                .signed_current_sum_decimal
                .checked_sub(self.statistics.current_rounding_half_unit_sum)?,
            upper: self
                .statistics
                .signed_current_sum_decimal
                .checked_add(self.statistics.current_rounding_half_unit_sum)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpiceError {
    Line { line: usize, message: String },
    MissingEnd,
    MissingDbuPerMicron,
    DbuPerMicronAlreadyAttached,
    InvalidDbuPerMicron,
    InvalidDecimal { token: String, message: String },
    DecimalArithmetic(String),
}

impl SpiceError {
    fn line(line: usize, message: impl Into<String>) -> Self {
        Self::Line {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for SpiceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpiceError::Line { line, message } => write!(formatter, "line {line}: {message}"),
            SpiceError::MissingEnd => {
                write!(formatter, "OpenROAD SPICE export is missing final .END")
            }
            SpiceError::MissingDbuPerMicron => {
                write!(formatter, "OpenDB DBU-per-micron provenance is missing")
            }
            SpiceError::DbuPerMicronAlreadyAttached => {
                write!(
                    formatter,
                    "OpenDB DBU-per-micron provenance is already attached"
                )
            }
            SpiceError::InvalidDbuPerMicron => {
                write!(
                    formatter,
                    "OpenDB DBU-per-micron provenance must be positive"
                )
            }
            SpiceError::InvalidDecimal { token, message } => {
                write!(formatter, "invalid decimal `{token}`: {message}")
            }
            SpiceError::DecimalArithmetic(message) => {
                write!(formatter, "decimal arithmetic: {message}")
            }
        }
    }
}

impl std::error::Error for SpiceError {}

pub fn parse_openroad_spice(text: &str) -> Result<StaticPdn, SpiceError> {
    let mut pdn = StaticPdn::new();
    let mut device_names = HashSet::new();
    let mut footer_directives = HashSet::new();
    let mut footer_started = false;
    let mut saw_end = false;

    for (index, raw) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        if saw_end {
            return Err(SpiceError::line(line_number, "record appears after .END"));
        }
        if line.starts_with('.') {
            let directive = parse_footer_directive(line, line_number)?;
            if !footer_directives.insert(directive) {
                return Err(SpiceError::line(
                    line_number,
                    format!("duplicate footer directive {directive}"),
                ));
            }
            footer_started = true;
            saw_end = directive == ".END";
            continue;
        }
        if footer_started {
            return Err(SpiceError::line(
                line_number,
                "device record appears after the OpenROAD footer",
            ));
        }

        let fields: Vec<&str> = line.split_whitespace().collect();
        let name = fields
            .first()
            .copied()
            .ok_or_else(|| SpiceError::line(line_number, "record is empty"))?;
        if !device_names.insert(name.to_owned()) {
            return Err(SpiceError::line(
                line_number,
                format!("duplicate device `{name}`"),
            ));
        }

        match name.as_bytes().first().copied() {
            Some(b'R') => parse_resistor(&mut pdn, &fields, line_number)?,
            Some(b'I') => parse_sink(&mut pdn, &fields, line_number)?,
            Some(b'V') => parse_fixed_voltage(&mut pdn, &fields, line_number)?,
            _ => {
                return Err(SpiceError::line(
                    line_number,
                    format!("unsupported device record `{name}`"),
                ));
            }
        }
    }

    if !saw_end {
        return Err(SpiceError::MissingEnd);
    }
    Ok(pdn)
}

fn parse_footer_directive(line: &str, line_number: usize) -> Result<&'static str, SpiceError> {
    match line {
        ".OPTION NUMDGT=6" => Ok(".OPTION"),
        ".OP" => Ok(".OP"),
        ".SAVE TYPE=IC FILE=compare.ic" => Ok(".SAVE"),
        ".END" => Ok(".END"),
        _ => Err(SpiceError::line(
            line_number,
            format!("unknown directive `{line}`"),
        )),
    }
}

fn parse_resistor(
    pdn: &mut StaticPdn,
    fields: &[&str],
    line_number: usize,
) -> Result<(), SpiceError> {
    if fields.len() != 4 {
        return Err(SpiceError::line(
            line_number,
            "resistor record must be `Rname node_a node_b R=<positive finite>`",
        ));
    }
    let value_token = fields[3].strip_prefix("R=").ok_or_else(|| {
        SpiceError::line(
            line_number,
            "resistor record must use `R=<positive finite>`",
        )
    })?;
    let (ohms, _) = parse_finite_number(value_token, line_number)?;
    if ohms <= 0.0 {
        return Err(SpiceError::line(
            line_number,
            "resistance must be positive and finite",
        ));
    }
    let conductance_siemens = 1.0 / ohms;
    if !conductance_siemens.is_finite() {
        return Err(SpiceError::line(
            line_number,
            "resistance produces a non-finite conductance",
        ));
    }

    let a = intern_node(pdn, fields[1], line_number)?;
    let b = intern_node(pdn, fields[2], line_number)?;
    pdn.resistors.push(StaticResistor {
        name: fields[0].to_owned(),
        a,
        b,
        ohms,
        conductance_siemens,
    });
    include_range(&mut pdn.statistics.resistance_ohms, ohms);
    include_range(&mut pdn.statistics.conductance_siemens, conductance_siemens);
    Ok(())
}

fn parse_sink(pdn: &mut StaticPdn, fields: &[&str], line_number: usize) -> Result<(), SpiceError> {
    if fields.len() != 5 || fields[3] != "DC" {
        return Err(SpiceError::line(
            line_number,
            "current source record must be `Iname node 0 DC <finite-number>`",
        ));
    }
    if fields[1] == "0" || fields[2] != "0" {
        return Err(SpiceError::line(
            line_number,
            "current source must be grounded as `Iname node 0 DC <finite-number>`",
        ));
    }
    let node = intern_node(pdn, fields[1], line_number)?;
    let (current_amps, current_decimal) = parse_finite_number(fields[4], line_number)?;
    let current_half_unit = current_decimal.half_unit_in_last_place()?;
    let absolute_current_amps = current_amps.abs();
    let rounding_amps = current_half_unit.to_f64();
    if !rounding_amps.is_finite() {
        return Err(SpiceError::line(
            line_number,
            "current token produces a non-finite rounding half-unit",
        ));
    }

    pdn.statistics.signed_current_sum_amps += current_amps;
    pdn.statistics.absolute_current_sum_amps += absolute_current_amps;
    if !pdn.statistics.signed_current_sum_amps.is_finite()
        || !pdn.statistics.absolute_current_sum_amps.is_finite()
    {
        return Err(SpiceError::line(
            line_number,
            "current totals must remain finite",
        ));
    }
    pdn.statistics.signed_current_sum_decimal = pdn
        .statistics
        .signed_current_sum_decimal
        .checked_add(current_decimal)?;
    pdn.statistics.current_rounding_half_unit_sum = pdn
        .statistics
        .current_rounding_half_unit_sum
        .checked_add(current_half_unit)?;
    include_range(&mut pdn.statistics.signed_current_amps, current_amps);
    include_range(
        &mut pdn.statistics.absolute_current_amps,
        absolute_current_amps,
    );
    include_range(
        &mut pdn.statistics.current_rounding_half_units,
        rounding_amps,
    );
    pdn.sinks.push(StaticSink {
        name: fields[0].to_owned(),
        node,
        current_amps,
        current_token: fields[4].to_owned(),
        current_decimal,
        current_half_unit,
    });
    Ok(())
}

fn parse_fixed_voltage(
    pdn: &mut StaticPdn,
    fields: &[&str],
    line_number: usize,
) -> Result<(), SpiceError> {
    if fields.len() != 5 || fields[3] != "DC" {
        return Err(SpiceError::line(
            line_number,
            "voltage source record must be `Vname node 0 DC <finite-number>`",
        ));
    }
    if fields[1] == "0" || fields[2] != "0" {
        return Err(SpiceError::line(
            line_number,
            "voltage source must be grounded as `Vname node 0 DC <finite-number>`",
        ));
    }
    let node = intern_node(pdn, fields[1], line_number)?;
    let (volts, voltage_decimal) = parse_finite_number(fields[4], line_number)?;

    if let Some(existing) = pdn.fixed_voltages.iter().find(|source| source.node == node) {
        let same_exact_voltage = existing
            .voltage_decimal
            .checked_sub(voltage_decimal)
            .map_err(|error| SpiceError::line(line_number, error.to_string()))?
            .mantissa
            == 0;
        if !same_exact_voltage {
            return Err(SpiceError::line(
                line_number,
                format!(
                    "conflicting fixed voltages on node {}: {} and {}",
                    fields[1], existing.voltage_token, fields[4]
                ),
            ));
        }
        return Ok(());
    }

    pdn.fixed_voltages.push(FixedVoltage {
        name: fields[0].to_owned(),
        node,
        volts,
        voltage_token: fields[4].to_owned(),
        voltage_decimal,
    });
    Ok(())
}

fn parse_finite_number(token: &str, line_number: usize) -> Result<(f64, Decimal), SpiceError> {
    let decimal = Decimal::from_token(token)
        .map_err(|error| SpiceError::line(line_number, error.to_string()))?;
    let value = token.parse::<f64>().map_err(|_| {
        SpiceError::line(
            line_number,
            format!("`{token}` is not a finite decimal number"),
        )
    })?;
    if !value.is_finite() {
        return Err(SpiceError::line(
            line_number,
            format!("`{token}` is not a finite decimal number"),
        ));
    }
    Ok((value, decimal))
}

fn intern_node(
    pdn: &mut StaticPdn,
    name: &str,
    line_number: usize,
) -> Result<StaticNodeId, SpiceError> {
    if name == "0" {
        return Ok(GROUND_NODE);
    }
    if let Some(node) = pdn.node_lookup.get(name) {
        return Ok(*node);
    }

    let class = classify_node(name).map_err(|message| SpiceError::line(line_number, message))?;
    let node = pdn.node_names.len();
    pdn.node_names.push(name.to_owned());
    pdn.node_classes.push(Some(class));
    pdn.node_lookup.insert(name.to_owned(), node);
    match class {
        NodeClass::Grid => pdn.statistics.grid_node_count += 1,
        NodeClass::InstanceTerminal => pdn.statistics.instance_terminal_node_count += 1,
        NodeClass::BoundaryPin => pdn.statistics.boundary_pin_node_count += 1,
    }
    Ok(node)
}

fn classify_node(name: &str) -> Result<NodeClass, String> {
    let fields: Vec<&str> = name.split('_').collect();
    if fields.len() != 4 {
        return Err(format!(
            "node `{name}` does not match an OpenROAD node grammar"
        ));
    }
    let class = match fields[0] {
        "Node" => NodeClass::Grid,
        "ITermNode" => NodeClass::InstanceTerminal,
        "BPinNode" => NodeClass::BoundaryPin,
        _ => return Err(format!("node `{name}` has an unsupported prefix")),
    };
    if fields[1].is_empty() || !fields[1].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("node `{name}` has a malformed layer"));
    }
    for coordinate in [fields[2], fields[3]] {
        if coordinate.is_empty() || !coordinate.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("node `{name}` has malformed DBU coordinates"));
        }
        coordinate
            .parse::<u64>()
            .map_err(|_| format!("node `{name}` has DBU coordinates out of range"))?;
    }
    Ok(class)
}

fn include_range(range: &mut Option<NumericRange>, value: f64) {
    match range {
        Some(range) => range.include(value),
        None => {
            *range = Some(NumericRange {
                minimum: value,
                maximum: value,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: &str = "Node_met5_0_0";
    const ITERM: &str = "ITermNode_met4_100_200";
    const BPIN: &str = "BPinNode_met5_200_300";

    fn fragment(records: &str) -> String {
        format!("{records}\n.END\n")
    }

    fn error_for(records: &str) -> SpiceError {
        parse_openroad_spice(&fragment(records)).unwrap_err()
    }

    #[test]
    fn parses_the_complete_openroad_fragment_and_interns_nodes_in_order() {
        let mut pdn = parse_openroad_spice(include_str!("../tests/fixtures/openroad_small.sp"))
            .expect("the committed OpenROAD fragment parses");

        assert_eq!(
            pdn.node_names,
            vec!["0", GRID, ITERM, BPIN],
            "ground is node zero and every other node keeps first-appearance order"
        );
        assert_eq!(pdn.node_class(1), Some(NodeClass::Grid));
        assert_eq!(pdn.node_class(2), Some(NodeClass::InstanceTerminal));
        assert_eq!(pdn.node_class(3), Some(NodeClass::BoundaryPin));
        assert_eq!(pdn.node_id(ITERM), Some(2));

        assert_eq!(pdn.resistors.len(), 2);
        assert_eq!(pdn.resistors[0].name, "Rgrid");
        assert_eq!(pdn.resistors[0].a, 1);
        assert_eq!(pdn.resistors[0].b, 2);
        assert_eq!(pdn.resistors[0].ohms, 2.0);
        assert_eq!(pdn.resistors[0].conductance_siemens, 0.5);

        assert_eq!(pdn.sinks.len(), 1);
        assert_eq!(pdn.sinks[0].name, "Iload");
        assert_eq!(pdn.sinks[0].node, 2);
        assert_eq!(pdn.sinks[0].current_amps, 1.234e-3);
        assert_eq!(pdn.sinks[0].current_token, "1.234e-03");
        assert_eq!(
            pdn.sinks[0].current_decimal,
            Decimal {
                mantissa: 1234,
                exponent: -6,
            }
        );
        assert_eq!(
            pdn.sinks[0].current_half_unit,
            Decimal {
                mantissa: 5,
                exponent: -7,
            }
        );

        assert_eq!(
            pdn.fixed_voltages.len(),
            1,
            "same-node, same-rail sources deduplicate"
        );
        assert_eq!(pdn.fixed_voltages[0].name, "Vstrap");
        assert_eq!(pdn.fixed_voltages[0].node, 3);
        assert_eq!(pdn.fixed_voltages[0].volts, 1.8);
        assert_eq!(pdn.fixed_voltages[0].voltage_token, "1.800000e+00");
        assert_eq!(
            pdn.fixed_voltages[0].voltage_decimal,
            Decimal {
                mantissa: 1_800_000,
                exponent: -6,
            }
        );

        assert_eq!(pdn.statistics.grid_node_count, 1);
        assert_eq!(pdn.statistics.instance_terminal_node_count, 1);
        assert_eq!(pdn.statistics.boundary_pin_node_count, 1);
        assert_eq!(
            pdn.statistics.resistance_ohms,
            Some(NumericRange {
                minimum: 2.0,
                maximum: 4.0,
            })
        );
        assert_eq!(
            pdn.statistics.conductance_siemens,
            Some(NumericRange {
                minimum: 0.25,
                maximum: 0.5,
            })
        );
        assert_eq!(
            pdn.statistics.signed_current_amps,
            Some(NumericRange {
                minimum: 1.234e-3,
                maximum: 1.234e-3,
            })
        );
        assert_eq!(
            pdn.statistics.absolute_current_amps,
            Some(NumericRange {
                minimum: 1.234e-3,
                maximum: 1.234e-3,
            })
        );
        assert_eq!(
            pdn.statistics.current_rounding_half_units,
            Some(NumericRange {
                minimum: 5e-7,
                maximum: 5e-7,
            })
        );
        assert_eq!(pdn.statistics.signed_current_sum_amps, 1.234e-3);
        assert_eq!(pdn.statistics.absolute_current_sum_amps, 1.234e-3);

        assert!(matches!(
            pdn.dbu_per_micron(),
            Err(SpiceError::MissingDbuPerMicron)
        ));
        pdn.attach_dbu_per_micron(1_000)
            .expect("the OpenDB provenance can be attached once");
        assert_eq!(pdn.dbu_per_micron().unwrap(), 1_000);
        assert!(matches!(
            pdn.attach_dbu_per_micron(2_000),
            Err(SpiceError::DbuPerMicronAlreadyAttached)
        ));
    }

    #[test]
    fn resistor_records_require_r_equals_and_positive_finite_resistance() {
        let valid = fragment(&format!("R1 {GRID} {ITERM} R=1.25e+00"));
        let pdn = parse_openroad_spice(&valid).expect("R=<finite positive> is accepted");
        assert_eq!(pdn.resistors[0].ohms, 1.25);

        for invalid in ["1.25", "R=0", "R=-1", "R=NaN", "R=inf", "R=1e309"] {
            let error = error_for(&format!("R1 {GRID} {ITERM} {invalid}"));
            assert!(format!("{error}").contains("line 1"), "{invalid}: {error}");
        }
    }

    #[test]
    fn grounded_dc_current_and_voltage_records_are_preserved() {
        let pdn = parse_openroad_spice(&fragment(&format!(
            "Iload {ITERM} 0 DC -2.345e-04\nVstrap {BPIN} 0 DC 1.8"
        )))
        .expect("grounded DC sources parse");

        assert_eq!(pdn.sinks[0].current_amps, -2.345e-4);
        assert_eq!(pdn.sinks[0].current_token, "-2.345e-04");
        assert_eq!(pdn.fixed_voltages[0].volts, 1.8);
    }

    #[test]
    fn fixed_voltage_conflicts_use_exact_decimal_values_not_f64_rounding() {
        // Break caught: 1.8000000000000001 rounds to the same f64 as 1.8, so
        // comparing only binary values would discard a distinct parsed source
        // rail and let the fixture-C power check substitute 1.8.
        let error = error_for(&format!(
            "Vfirst {BPIN} 0 DC 1.8\nVsecond {BPIN} 0 DC 1.8000000000000001"
        ));

        assert!(
            format!("{error}").contains("conflicting fixed voltages"),
            "{error}"
        );
    }

    #[test]
    fn rejects_non_grounded_current_and_voltage_sources() {
        for record in [
            format!("Iload {ITERM} {GRID} DC 1e-3"),
            format!("Iload 0 {ITERM} DC 1e-3"),
            format!("Vstrap {BPIN} {GRID} DC 1.8"),
            format!("Vstrap 0 {BPIN} DC 1.8"),
        ] {
            let error = error_for(&record);
            assert!(format!("{error}").contains("ground"), "{record}: {error}");
        }
    }

    #[test]
    fn accepts_only_the_pinned_openroad_footer_directives_and_a_final_end() {
        let valid = ".OPTION NUMDGT=6\n.OP\n.SAVE TYPE=IC FILE=compare.ic\n.END\n";
        parse_openroad_spice(valid).expect("the pinned footer directives parse");

        let unknown = parse_openroad_spice(".TRAN 1n\n.END\n").unwrap_err();
        assert!(format!("{unknown}").contains("unknown directive"));

        let missing = parse_openroad_spice(&format!("R1 {GRID} {ITERM} R=1\n")).unwrap_err();
        assert!(matches!(missing, SpiceError::MissingEnd));

        let trailing = parse_openroad_spice(&format!(".END\nR1 {GRID} {ITERM} R=1\n")).unwrap_err();
        assert!(format!("{trailing}").contains("after .END"));
    }

    #[test]
    fn rejects_duplicate_devices_and_conflicting_fixed_voltages() {
        let duplicate = error_for(&format!("R1 {GRID} {ITERM} R=1\nR1 {GRID} {ITERM} R=2"));
        assert!(format!("{duplicate}").contains("duplicate device"));

        let conflicting = error_for(&format!("V1 {BPIN} 0 DC 1.8\nV2 {BPIN} 0 DC 1.7"));
        assert!(format!("{conflicting}").contains("conflicting fixed voltages"));
    }

    #[test]
    fn rejects_unknown_or_malformed_non_ground_node_names() {
        for node in [
            "OtherNode_met5_0_0",
            "Node__0_0",
            "Node_met5_-1_0",
            "Node_met5_1_x",
            "Node_met5_1_2_3",
            "ITermNode_met4_100",
            "BPinNode_m-et5_1_2",
        ] {
            let error = error_for(&format!("R1 {node} {GRID} R=1"));
            assert!(format!("{error}").contains("node"), "{node}: {error}");
        }
    }

    #[test]
    fn rejects_unknown_device_records() {
        let error = error_for(&format!("C1 {GRID} {ITERM} 1e-12"));
        assert!(format!("{error}").contains("unsupported device"));
    }

    #[test]
    fn decimal_half_units_follow_the_original_four_significant_digit_token() {
        for (token, expected) in [
            (
                "1.234e-03",
                Decimal {
                    mantissa: 5,
                    exponent: -7,
                },
            ),
            (
                "-2.345e-04",
                Decimal {
                    mantissa: 5,
                    exponent: -8,
                },
            ),
            (
                "0.000e+00",
                Decimal {
                    mantissa: 5,
                    exponent: -4,
                },
            ),
            (
                "9.876e+02",
                Decimal {
                    mantissa: 5,
                    exponent: -2,
                },
            ),
        ] {
            let value = Decimal::from_token(token).expect("valid emitted current token");
            assert_eq!(
                value.half_unit_in_last_place().unwrap(),
                expected,
                "{token}"
            );
        }
    }

    #[test]
    fn summed_current_half_units_make_the_exact_conservative_closed_interval() {
        let pdn = parse_openroad_spice(&fragment(&format!(
            "I1 {ITERM} 0 DC 1.234e-03\nI2 {ITERM} 0 DC -2.345e-04\nI3 {ITERM} 0 DC 0.000e+00"
        )))
        .expect("the exact decimal currents parse");

        assert_eq!(
            pdn.current_interval().unwrap(),
            DecimalInterval {
                lower: Decimal {
                    mantissa: 49_895,
                    exponent: -8,
                },
                upper: Decimal {
                    mantissa: 150_005,
                    exponent: -8,
                },
            }
        );
    }
}
