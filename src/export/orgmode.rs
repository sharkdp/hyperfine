use super::markup::Alignment;
use crate::export::markup::MarkupExporter;

#[derive(Default)]
pub struct OrgmodeExporter {}

impl MarkupExporter for OrgmodeExporter {
    fn table_row(&self, cells: &[&str]) -> String {
        format!(
            "| {}  |  {} |\n",
            cells.first().unwrap(),
            cells[1..].join(" |  ")
        )
    }

    fn table_divider(&self, cell_aligmnents: &[Alignment]) -> String {
        format!("|{}--|\n", "--+".repeat(cell_aligmnents.len() - 1))
    }

    fn escape_command(&self, command: &str) -> String {
        command.to_string()
    }

    fn command(&self, cmd: &str) -> String {
        if !cmd.contains('|') {
            return format!("={cmd}=");
        }

        cmd.split('|')
            .map(format_orgmode_verbatim)
            .collect::<Vec<_>>()
            .join(r"\vert{}")
    }
}

fn format_orgmode_verbatim(segment: &str) -> String {
    let trimmed_start = segment.trim_start();
    let leading = &segment[..segment.len() - trimmed_start.len()];
    let trimmed = trimmed_start.trim_end();
    let trailing = &trimmed_start[trimmed.len()..];
    if trimmed.is_empty() {
        segment.to_string()
    } else {
        format!("{leading}={trimmed}={trailing}")
    }
}

/// Check Emacs org-mode data row formatting
#[test]
fn test_orgmode_formatter_table_data() {
    let exporter = OrgmodeExporter::default();

    let actual = exporter.table_row(&["a", "b", "c"]);
    let expect = "| a  |  b |  c |\n";

    assert_eq!(expect, actual);
}

/// Check Emacs org-mode horizontal line formatting
#[test]
fn test_orgmode_formatter_table_line() {
    let exporter = OrgmodeExporter::default();

    let actual = exporter.table_divider(&[
        Alignment::Left,
        Alignment::Left,
        Alignment::Left,
        Alignment::Left,
        Alignment::Left,
    ]);
    let expect = "|--+--+--+--+--|\n";

    assert_eq!(expect, actual);
}

#[test]
fn test_orgmode_formatter_command_with_pipe() {
    let exporter = OrgmodeExporter::default();

    assert_eq!(exporter.command("echo foo"), "=echo foo=");
    assert_eq!(
        exporter.command("echo foo | wc -c"),
        r"=echo foo= \vert{} =wc -c="
    );
    assert_eq!(
        exporter.command("a | b | c"),
        r"=a= \vert{} =b= \vert{} =c="
    );
    assert_eq!(exporter.command("foo|bar"), r"=foo=\vert{}=bar=");
}

#[test]
fn test_orgmode_table_results_preserves_columns_with_pipe() {
    use crate::benchmark::benchmark_result::BenchmarkResult;
    use crate::benchmark::measurement::{Measurement, Measurements};
    use crate::export::Exporter;
    use crate::metric::MetricSelection;
    use crate::quantity::{second, Time};
    use std::collections::BTreeMap;
    use std::process::ExitStatus;

    let exporter = OrgmodeExporter::default();
    let result = BenchmarkResult {
        environment: BTreeMap::new(),
        command: "echo foo | wc -c".into(),
        name: None,
        display_name: "echo foo | wc -c".into(),
        measurements: Measurements::new(vec![Measurement {
            time_wall_clock: Time::new::<second>(0.01),
            time_cpu: Time::new::<second>(0.01),
            time_user: Time::new::<second>(0.005),
            time_system: Time::new::<second>(0.005),
            memory_peak_resident: None,
            hardware_counters: Default::default(),
            exit_status: ExitStatus::default(),
        }]),
        parameters: BTreeMap::new(),
    };

    let table = String::from_utf8(
        exporter
            .serialize(&[result], &[MetricSelection::default()])
            .unwrap(),
    )
    .unwrap();
    let data_row = table.lines().nth(2).unwrap();
    assert_eq!(
        data_row.matches('|').count(),
        5,
        "expected 4 columns (5 pipe delimiters), got: {data_row}"
    );
    assert!(data_row.contains(r"=echo foo= \vert{} =wc -c="));
}
