//! `check:` predicates over measurement records (spec 4.3, 7.7).
//!
//! Grammar, clauses separated by commas:
//!   AGG(metric) OP NUMBER [UNIT]   AGG: min, max, mean, median, pNN (nearest rank)
//!   metric OP NUMBER [UNIT]        every sample must satisfy it
//!   n[(metric)] OP INTEGER         sample count
//!   env = NAME                     only records from this reference environment count
//! OP: <=, <, >=, >, =

use regex::Regex;
use std::fmt;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Le,
    Lt,
    Ge,
    Gt,
    Eq,
}

impl Op {
    fn parse(s: &str) -> Op {
        match s {
            "<=" => Op::Le,
            "<" => Op::Lt,
            ">=" => Op::Ge,
            ">" => Op::Gt,
            _ => Op::Eq,
        }
    }
    fn holds(self, a: f64, b: f64) -> bool {
        let eps = 1e-9 * a.abs().max(b.abs()).max(1.0);
        match self {
            Op::Le => a <= b + eps,
            Op::Lt => a < b,
            Op::Ge => a + eps >= b,
            Op::Gt => a > b,
            Op::Eq => (a - b).abs() <= eps,
        }
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Op::Le => "<=",
            Op::Lt => "<",
            Op::Ge => ">=",
            Op::Gt => ">",
            Op::Eq => "=",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Agg {
    Every,
    Min,
    Max,
    Mean,
    Median,
    Percentile(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Clause {
    Cmp {
        agg: Agg,
        metric: String,
        op: Op,
        value: f64,
        unit: String,
    },
    Count {
        metric: Option<String>,
        op: Op,
        value: f64,
    },
    Env(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Predicate {
    pub clauses: Vec<Clause>,
}

static ENV: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^env\s*=\s*([A-Za-z0-9_.-]+)$").unwrap());
static COUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^n(?:\(([A-Za-z_][\w.-]*)\))?\s*(<=|>=|<|>|=)\s*(\d+)$").unwrap()
});
static CMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(min|max|mean|median|p\d+(?:\.\d+)?)\(([A-Za-z_][\w.-]*)\)|([A-Za-z_][\w.-]*))\s*(<=|>=|<|>|=)\s*(-?\d+(?:\.\d+)?)\s*(\S*)$")
        .unwrap()
});

impl Predicate {
    pub fn parse(src: &str) -> Result<Predicate, String> {
        let mut clauses = Vec::new();
        for raw in src.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let clause = if let Some(c) = ENV.captures(raw) {
                Clause::Env(c[1].to_owned())
            } else if let Some(c) = COUNT.captures(raw) {
                Clause::Count {
                    metric: c.get(1).map(|m| m.as_str().to_owned()),
                    op: Op::parse(&c[2]),
                    value: c[3].parse().unwrap(),
                }
            } else if let Some(c) = CMP.captures(raw) {
                let (agg, metric) = match (c.get(1), c.get(2), c.get(3)) {
                    (Some(a), Some(m), _) => (parse_agg(a.as_str())?, m.as_str()),
                    (_, _, Some(m)) => (Agg::Every, m.as_str()),
                    _ => unreachable!(),
                };
                let unit = c[6].to_owned();
                if !unit.is_empty() && dimension(&unit).is_none() {
                    return Err(format!(
                        "unknown unit '{unit}' in '{raw}'; use a unit from the units table (ms, s, MB, Hz, %, ...)"
                    ));
                }
                Clause::Cmp {
                    agg,
                    metric: metric.to_owned(),
                    op: Op::parse(&c[4]),
                    value: c[5].parse().unwrap(),
                    unit,
                }
            } else {
                return Err(format!(
                    "cannot parse '{raw}'; write e.g. `p95(latency) <= 200 ms`, `n >= 100` or `env = ref`"
                ));
            };
            clauses.push(clause);
        }
        let metrics: Vec<&str> = clauses
            .iter()
            .filter_map(|c| {
                if let Clause::Cmp { metric, .. } = c {
                    Some(metric.as_str())
                } else {
                    None
                }
            })
            .collect();
        if metrics.is_empty() {
            return Err("a check needs at least one comparison on a metric".into());
        }
        let distinct = metrics
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if distinct > 1
            && clauses
                .iter()
                .any(|c| matches!(c, Clause::Count { metric: None, .. }))
        {
            return Err("with several metrics, write the count as n(metric)".into());
        }
        Ok(Predicate { clauses })
    }

    pub fn env(&self) -> Option<&str> {
        self.clauses.iter().find_map(|c| {
            if let Clause::Env(e) = c {
                Some(e.as_str())
            } else {
                None
            }
        })
    }

    pub fn metrics(&self) -> Vec<&str> {
        let mut m: Vec<&str> = self
            .clauses
            .iter()
            .filter_map(|c| {
                if let Clause::Cmp { metric, .. } = c {
                    Some(metric.as_str())
                } else {
                    None
                }
            })
            .collect();
        m.dedup();
        m
    }

    /// Evaluates against `(metric, samples, unit)` already filtered to the right env.
    pub fn eval(&self, samples: &dyn Fn(&str) -> Vec<(f64, String)>) -> Outcome {
        let mut lines = Vec::new();
        let mut pass = true;
        for c in &self.clauses {
            match c {
                Clause::Env(_) => {}
                Clause::Count { metric, op, value } => {
                    let m = metric
                        .clone()
                        .unwrap_or_else(|| self.metrics()[0].to_owned());
                    let n = samples(&m).len() as f64;
                    let ok = op.holds(n, *value);
                    pass &= ok;
                    lines.push(format!("{} n({m}) = {n} {op} {value}", mark(ok)));
                }
                Clause::Cmp {
                    agg,
                    metric,
                    op,
                    value,
                    unit,
                } => {
                    let raw = samples(metric);
                    if raw.is_empty() {
                        pass = false;
                        lines.push(format!("FAIL no measurements of '{metric}'"));
                        continue;
                    }
                    let mut vals = Vec::new();
                    for (v, u) in &raw {
                        match convert(*v, u, unit) {
                            Some(x) => vals.push(x),
                            None => {
                                pass = false;
                                lines.push(format!("FAIL '{metric}' recorded in '{u}', not comparable with '{unit}'"));
                                vals.clear();
                                break;
                            }
                        }
                    }
                    if vals.is_empty() {
                        continue;
                    }
                    let (label, ok, shown) = match agg {
                        Agg::Every => {
                            let worst = vals.iter().copied().find(|v| !op.holds(*v, *value));
                            ("every", worst.is_none(), worst.unwrap_or(vals[0]))
                        }
                        a => {
                            let x = aggregate(a, &mut vals);
                            (agg_name(a), op.holds(x, *value), x)
                        }
                    };
                    pass &= ok;
                    lines.push(
                        format!(
                            "{} {label}({metric}) = {} {unit} {op} {value} {unit}",
                            mark(ok),
                            round(shown)
                        )
                        .replace("  ", " "),
                    );
                }
            }
        }
        Outcome { pass, lines }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub pass: bool,
    pub lines: Vec<String>,
}

fn mark(ok: bool) -> &'static str {
    if ok { "ok" } else { "FAIL" }
}

fn round(x: f64) -> String {
    let s = format!("{x:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn parse_agg(s: &str) -> Result<Agg, String> {
    Ok(match s {
        "min" => Agg::Min,
        "max" => Agg::Max,
        "mean" => Agg::Mean,
        "median" => Agg::Median,
        p => {
            let q: f64 = p[1..]
                .parse()
                .map_err(|_| format!("bad percentile '{p}'"))?;
            if !(0.0..=100.0).contains(&q) {
                return Err(format!("percentile '{p}' must be within p0 to p100"));
            }
            Agg::Percentile(q)
        }
    })
}

fn agg_name(a: &Agg) -> &'static str {
    match a {
        Agg::Every => "every",
        Agg::Min => "min",
        Agg::Max => "max",
        Agg::Mean => "mean",
        Agg::Median => "median",
        Agg::Percentile(_) => "percentile",
    }
}

fn aggregate(a: &Agg, v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let rank = |q: f64| {
        let k = ((q / 100.0) * v.len() as f64).ceil() as usize;
        v[k.clamp(1, v.len()) - 1]
    };
    match a {
        Agg::Min => v[0],
        Agg::Max => v[v.len() - 1],
        Agg::Mean => v.iter().sum::<f64>() / v.len() as f64,
        Agg::Median => rank(50.0),
        Agg::Percentile(q) => rank(*q),
        Agg::Every => unreachable!(),
    }
}

/// (dimension, factor to base unit).
fn dimension(u: &str) -> Option<(&'static str, f64)> {
    Some(match u {
        "ns" => ("time", 1e-9),
        "us" | "µs" => ("time", 1e-6),
        "ms" => ("time", 1e-3),
        "s" => ("time", 1.0),
        "min" => ("time", 60.0),
        "h" => ("time", 3600.0),
        "B" => ("size", 1.0),
        "kB" | "KB" => ("size", 1e3),
        "MB" => ("size", 1e6),
        "GB" => ("size", 1e9),
        "KiB" => ("size", 1024.0),
        "MiB" => ("size", 1048576.0),
        "GiB" => ("size", 1073741824.0),
        "bit/s" => ("bitrate", 1.0),
        "kbit/s" => ("bitrate", 1e3),
        "Mbit/s" => ("bitrate", 1e6),
        "B/s" => ("byterate", 1.0),
        "kB/s" => ("byterate", 1e3),
        "MB/s" => ("byterate", 1e6),
        "Hz" => ("freq", 1.0),
        "kHz" => ("freq", 1e3),
        "MHz" => ("freq", 1e6),
        "%" => ("percent", 1.0),
        "m" => ("length", 1.0),
        "mm" => ("length", 1e-3),
        "km" => ("length", 1e3),
        "count" => ("count", 1.0),
        _ => return None,
    })
}

/// Converts `v` in unit `from` to unit `to`. Empty units are only comparable with each other.
pub fn convert(v: f64, from: &str, to: &str) -> Option<f64> {
    if from == to {
        return Some(v);
    }
    let (df, ff) = dimension(from)?;
    let (dt, ft) = dimension(to)?;
    (df == dt).then(|| v * ff / ft)
}

pub fn known_unit(u: &str) -> bool {
    u.is_empty() || dimension(u).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &str, data: &[(&str, &[f64], &str)]) -> Outcome {
        let pred = Predicate::parse(p).unwrap();
        pred.eval(&|m| {
            data.iter()
                .filter(|d| d.0 == m)
                .flat_map(|d| d.1.iter().map(|v| (*v, d.2.to_owned())))
                .collect()
        })
    }

    #[test]
    fn parses_spec_example() {
        let p = Predicate::parse("p95(export_time) <= 2 s, n >= 100, env = ref").unwrap();
        assert_eq!(p.env(), Some("ref"));
        assert_eq!(
            p.clauses[0],
            Clause::Cmp {
                agg: Agg::Percentile(95.0),
                metric: "export_time".into(),
                op: Op::Le,
                value: 2.0,
                unit: "s".into()
            }
        );
    }

    #[test]
    fn rejects_bad_syntax_and_units() {
        assert!(
            Predicate::parse("fast enough")
                .unwrap_err()
                .contains("cannot parse")
        );
        assert!(
            Predicate::parse("max(t) <= 2 parsecs")
                .unwrap_err()
                .contains("unknown unit")
        );
        assert!(Predicate::parse("n >= 3").is_err());
        assert!(Predicate::parse("max(a) < 1, max(b) < 1, n >= 3").is_err());
    }

    #[test]
    fn percentile_nearest_rank_with_unit_conversion() {
        let samples: Vec<f64> = (1..=100).map(|i| i as f64 * 20.0).collect(); // 20..2000 ms
        assert!(run("p95(t) <= 1.9 s, n >= 100", &[("t", &samples, "ms")]).pass);
        let o = run("p95(t) <= 1.8 s", &[("t", &samples, "ms")]);
        assert!(!o.pass);
        assert_eq!(o.lines[0], "FAIL percentile(t) = 1.9 s <= 1.8 s");
    }

    #[test]
    fn every_sample_and_missing_data() {
        assert!(!run("t <= 10 ms", &[("t", &[1.0, 11.0], "ms")]).pass);
        assert!(run("t <= 10 ms", &[("t", &[1.0, 10.0], "ms")]).pass);
        assert!(!run("max(t) <= 10 ms", &[]).pass);
        assert!(
            !run("max(t) <= 10 ms", &[("t", &[1.0], "MB")]).pass,
            "incompatible units fail"
        );
    }
}
