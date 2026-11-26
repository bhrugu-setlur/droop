use crate::netlist::{Element, Netlist, Pulse, Pwl};
use std::fmt;

#[derive(Debug)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}
impl std::error::Error for ParseError {}

/// Parse an engineering-notation value: `500p`, `2n`, `2meg`, `1.5`, `1e-7`.
pub fn value(s: &str) -> Result<f64, String> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(head) = s.strip_suffix("meg") {
        return head
            .parse::<f64>()
            .map(|v| v * 1e6)
            .map_err(|e| e.to_string());
    }
    let mult = match s.chars().last() {
        Some('t') => 1e12,
        Some('g') => 1e9,
        Some('k') => 1e3,
        Some('m') => 1e-3,
        Some('u') => 1e-6,
        Some('n') => 1e-9,
        Some('p') => 1e-12,
        Some('f') => 1e-15,
        _ => 1.0,
    };
    let head = if mult == 1.0 {
        &s[..]
    } else {
        &s[..s.len() - 1]
    };
    head.parse::<f64>()
        .map(|v| v * mult)
        .map_err(|e| e.to_string())
}

/// Join SPICE continuation lines: a line starting with `+` continues the
/// previous non-comment line. Blank and `*` comment lines are dropped and do
/// not break a continuation. Each logical line keeps its first line number.
fn logical_lines(src: &str) -> Result<Vec<(usize, String)>, ParseError> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('+') {
            let (_, previous) = lines.last_mut().ok_or_else(|| ParseError {
                line: i + 1,
                message: "continuation line `+` has no line to continue".into(),
            })?;
            previous.push(' ');
            previous.push_str(rest.trim());
        } else {
            lines.push((i + 1, line.to_string()));
        }
    }
    Ok(lines)
}

/// Parse the parameter list of `PULSE(...)` or `PWL(...)`, case-insensitively.
fn source_parameters<'a>(rest: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = rest.trim();
    let head = rest.get(..keyword.len() + 1)?;
    if !head.eq_ignore_ascii_case(&format!("{keyword}(")) {
        return None;
    }
    rest[keyword.len() + 1..].strip_suffix(')')
}

pub fn parse(src: &str) -> Result<Netlist, ParseError> {
    let mut net = Netlist::default();
    net.node_names.push("0".to_string()); // ground is always NodeId 0
    let mut in_control = false;

    for (lineno, logical) in logical_lines(src)? {
        let line = logical.as_str();
        let lower = line.to_ascii_lowercase();

        if lower.starts_with(".control") {
            in_control = true;
            continue;
        }
        if lower.starts_with(".endc") {
            in_control = false;
            continue;
        }
        // Everything inside .control is interactive commands, not elements.
        // Without this, `run` would be dispatched as a resistor.
        if in_control || line.starts_with('.') {
            continue;
        }

        let tok: Vec<&str> = line.split_whitespace().collect();
        let err = |m: String| ParseError {
            line: lineno,
            message: m,
        };
        if tok.len() < 4 {
            return Err(err(format!(
                "expected at least 4 fields, got {}",
                tok.len()
            )));
        }
        let name = tok[0].to_string();
        let kind = name.chars().next().unwrap().to_ascii_uppercase();

        let id = |net: &mut Netlist, n: &str| -> usize {
            match net.node_names.iter().position(|x| x == n) {
                Some(k) => k,
                None => {
                    net.node_names.push(n.to_string());
                    net.node_names.len() - 1
                }
            }
        };
        let a = id(&mut net, tok[1]);
        let b = id(&mut net, tok[2]);

        let element = match kind {
            'R' => Element::Resistor {
                name,
                a,
                b,
                ohms: value(tok[3]).map_err(&err)?,
            },
            'C' => {
                if a != 0 && b != 0 {
                    return Err(err(format!(
                        "capacitor {name} is between {} and {}, neither of which is ground -- \
                         spec section 1 allows node-to-ground capacitance only, floating/coupled \
                         capacitors are an error, not a silent approximation",
                        tok[1], tok[2]
                    )));
                }
                Element::Capacitor {
                    name,
                    a,
                    b,
                    farads: value(tok[3]).map_err(&err)?,
                }
            }
            'V' => {
                // `Vdd vdd 0 DC 1.8` or `Vdd vdd 0 1.8`
                let v = if tok[3].eq_ignore_ascii_case("dc") {
                    tok.get(4).ok_or_else(|| err("DC with no value".into()))?
                } else {
                    tok[3]
                };
                Element::VoltageSource {
                    name,
                    pos: a,
                    neg: b,
                    volts: value(v).map_err(&err)?,
                }
            }
            'I' if source_parameters(&tok[3..].join(" "), "PWL").is_some() => {
                let rest = tok[3..].join(" ");
                let inner = source_parameters(&rest, "PWL").unwrap();
                let values: Vec<f64> = inner
                    .split([' ', ','])
                    .filter(|s| !s.is_empty())
                    .map(|s| value(s).map_err(&err))
                    .collect::<Result<_, _>>()?;
                if values.is_empty() || values.len() % 2 != 0 {
                    return Err(err(format!(
                        "PWL needs time/current pairs, got {} values",
                        values.len()
                    )));
                }
                let points = values.chunks(2).map(|pair| (pair[0], pair[1])).collect();
                Element::PwlCurrentSource {
                    name,
                    pos: a,
                    neg: b,
                    waveform: Pwl::new(points).map_err(&err)?,
                }
            }
            'I' => {
                let rest = tok[3..].join(" ");
                let inner = rest
                    .trim()
                    .strip_prefix("PULSE(")
                    .or_else(|| rest.trim().strip_prefix("pulse("))
                    .and_then(|r| r.strip_suffix(')'))
                    .ok_or_else(|| {
                        err(format!(
                            "only PULSE and PWL sources are supported, got `{rest}`"
                        ))
                    })?;
                let p: Vec<f64> = inner
                    .split([' ', ','])
                    .filter(|s| !s.is_empty())
                    .map(|s| value(s).map_err(&err))
                    .collect::<Result<_, _>>()?;
                if p.len() != 7 {
                    return Err(err(format!("PULSE needs 7 parameters, got {}", p.len())));
                }
                Element::CurrentSource {
                    name,
                    pos: a,
                    neg: b,
                    pulse: Pulse {
                        i_initial: p[0],
                        i_peak: p[1],
                        delay: p[2],
                        rise: p[3],
                        fall: p[4],
                        width: p[5],
                        period: p[6],
                    },
                }
            }
            other => {
                return Err(err(format!(
                    "unsupported element `{other}` -- spec section 1 allows only R, C, I, V"
                )))
            }
        };
        net.elements.push(element);
    }
    Ok(net)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::Element;

    #[test]
    fn parses_each_supported_element() {
        let net = parse(
            "Vdd vdd 0 DC 1.8\nRs  vdd n1 0.5\nCn  n1  0  500p\n\
                         Il  n1  0  PULSE(0 0.1 200p 100p 100p 300p 2n)\n",
        )
        .unwrap();
        assert_eq!(net.elements.len(), 4);
        assert!(matches!(net.elements[1], Element::Resistor { ohms, .. } if ohms == 0.5));
        assert!(matches!(net.elements[2], Element::Capacitor { farads, .. } if farads == 500e-12));
    }

    #[test]
    fn pulse_fall_and_width_keep_spice_order() {
        let net = parse("I1 n1 0 PULSE(0 1 10p 20p 30p 40p 200p)\n").unwrap();

        let pulse = match &net.elements[0] {
            Element::CurrentSource { pulse, .. } => *pulse,
            other => panic!("expected current source, got {other:?}"),
        };

        assert_eq!(pulse.delay, 10e-12);
        assert_eq!(pulse.rise, 20e-12);
        assert_eq!(pulse.fall, 30e-12);
        assert_eq!(pulse.width, 40e-12);

        let assert_waveform = |time: f64, expected: f64, label: &str| {
            let actual = pulse.at(time);
            assert!(
                (actual - expected).abs() < 1e-12,
                "{label}: expected {expected}, got {actual}"
            );
        };

        assert_waveform(10e-12, 0.0, "TD");
        assert_waveform(10e-12 + 20e-12 / 2.0, 0.5, "mid-rise");
        assert_waveform(10e-12 + 20e-12, 1.0, "TD+TR");
        assert_waveform(10e-12 + 20e-12 + 40e-12, 1.0, "TD+TR+PW");
        assert_waveform(10e-12 + 20e-12 + 40e-12 + 30e-12 / 2.0, 0.5, "mid-fall");
        assert_waveform(10e-12 + 20e-12 + 40e-12 + 30e-12, 0.0, "fall completion");
    }

    #[test]
    fn ground_is_node_zero() {
        let net = parse("Rs a 0 1.0\n").unwrap();
        assert_eq!(net.node_id("0"), Some(0));
    }

    #[test]
    fn skips_control_blocks_so_run_is_not_read_as_a_resistor() {
        let net =
            parse("Rs a 0 1.0\n.control\nrun\nmeas tran vmin MIN v(a)\n.endc\n.end\n").unwrap();
        assert_eq!(net.elements.len(), 1, "only the resistor is an element");
    }

    #[test]
    fn understands_engineering_suffixes() {
        assert_eq!(value("500p").unwrap(), 500e-12);
        assert_eq!(value("2n").unwrap(), 2e-9);
        assert_eq!(value("1.5").unwrap(), 1.5);
        assert_eq!(value("2meg").unwrap(), 2e6);
        assert_eq!(value("1e-7").unwrap(), 1e-7);
    }

    #[test]
    fn rejects_unsupported_elements_rather_than_ignoring_them() {
        let err = parse("L1 a 0 1n\n").unwrap_err();
        assert!(
            format!("{err}").contains("line 1"),
            "error names the line: {err}"
        );
    }

    #[test]
    fn rejects_a_capacitor_between_two_non_ground_nodes() {
        // Spec section 1: capacitance is node-to-ground only. A coupled/floating
        // capacitor must be a parse error naming the line, not silently accepted
        // and then silently ignored by the DC solver.
        let err = parse("V1 vdd 0 DC 1.8\nR1 vdd a 1.0\nR2 a b 1.0\nCc a b 1p\n").unwrap_err();
        assert_eq!(err.line, 4, "error names the offending line: {err}");
    }

    #[test]
    fn parses_both_frozen_fixtures() {
        let a = parse(&std::fs::read_to_string("fixtures/a_single_node.cir").unwrap()).unwrap();
        assert_eq!(a.elements.len(), 4);
        let b = parse(&std::fs::read_to_string("fixtures/b_mesh10x10.cir").unwrap()).unwrap();
        // 1 supply + 10 straps + 180 mesh resistors + 100 caps + 5 loads
        assert_eq!(b.elements.len(), 296);
        assert_eq!(b.node_count(), 102, "100 mesh nodes + vdd + ground");
    }

    #[test]
    fn pwl_source_spans_continuation_lines_across_comments() {
        let net = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 1\nI1 n1 0 PWL(0 0 1p 1m\n* comment\n\n+ 2p 0.5m,\n+ 3p 0)\n",
        )
        .unwrap();
        match &net.elements[2] {
            Element::PwlCurrentSource {
                name,
                pos,
                neg,
                waveform,
            } => {
                assert_eq!(name, "I1");
                assert_eq!(*pos, net.node_id("n1").unwrap());
                assert_eq!(*neg, 0);
                assert_eq!(
                    waveform.points(),
                    &[(0.0, 0.0), (1e-12, 1e-3), (2e-12, 0.5e-3), (3e-12, 0.0)]
                );
            }
            other => panic!("expected a PWL source, got {other:?}"),
        }
        let lower = parse("V1 vdd 0 DC 1.8\nI1 vdd 0 pwl(0 1m)\n").unwrap();
        assert!(matches!(
            lower.elements[1],
            Element::PwlCurrentSource { .. }
        ));
    }

    #[test]
    fn pwl_rejects_unpaired_values_repeated_times_and_orphan_continuations() {
        let unpaired = parse("V1 vdd 0 DC 1.8\nI1 vdd 0 PWL(0 0 1p)\n").unwrap_err();
        assert!(unpaired.message.contains("pairs"), "{unpaired}");
        let repeated = parse("V1 vdd 0 DC 1.8\nI1 vdd 0 PWL(0 0 1p 1m\n+ 1p 2m)\n").unwrap_err();
        assert_eq!(repeated.line, 2, "error names the source's first line");
        assert!(repeated.message.contains("not after"), "{repeated}");
        let orphan = parse("* only a comment\n+ 1p 0\n").unwrap_err();
        assert_eq!(orphan.line, 2);
    }
}
