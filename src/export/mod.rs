use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

mod asciidoc;
mod csv;
mod json;
mod markdown;
mod markup;
mod orgmode;
#[cfg(test)]
mod tests;

use self::asciidoc::AsciidocExporter;
use self::csv::CsvExporter;
use self::json::JsonExporter;
use self::markdown::MarkdownExporter;
use self::orgmode::OrgmodeExporter;

use crate::benchmark::benchmark_result::BenchmarkResult;
use crate::metric::MetricSelection;
use crate::output::console_writeln;

use anyhow::{bail, Context, Result};
use clap::ArgMatches;

/// The desired form of exporter to use for a given file.
#[derive(Clone)]
pub enum ExportType {
    /// Asciidoc Table
    Asciidoc,

    /// CSV (comma separated values) format
    Csv,

    /// JSON format
    Json,

    /// Markdown table
    Markdown,

    /// Emacs org-mode tables
    Orgmode,
}

/// Interface for different exporters.
trait Exporter {
    /// Export the given entries using a nonempty list of selected metrics, primary first.
    fn serialize(
        &self,
        results: &[BenchmarkResult],
        metrics: &[MetricSelection],
    ) -> Result<Vec<u8>>;
}

pub enum ExportTarget {
    File(String),
    Stdout,
}

struct ExporterWithTarget {
    exporter: Box<dyn Exporter>,
    target: ExportTarget,
}

/// Handles the management of multiple file exporters.
pub struct ExportManager {
    exporters: Vec<ExporterWithTarget>,
    metrics: Vec<MetricSelection>,
}

impl ExportManager {
    /// Build the ExportManager that will export the results specified
    /// in the given ArgMatches
    pub fn from_cli_arguments(matches: &ArgMatches, metrics: &[MetricSelection]) -> Result<Self> {
        let mut export_manager = Self {
            exporters: vec![],
            metrics: metrics.to_vec(),
        };
        let exports = [
            ("export-asciidoc", ExportType::Asciidoc),
            ("export-json", ExportType::Json),
            ("export-csv", ExportType::Csv),
            ("export-markdown", ExportType::Markdown),
            ("export-orgmode", ExportType::Orgmode),
        ];

        // Check all destinations before add_exporter creates or truncates any files.
        let mut paths = HashMap::new();
        for (flag, _) in &exports {
            if let Some(filename) = matches.get_one::<String>(flag) {
                let path = Path::new(filename);
                // Several exporters can write to stdout or to a device like /dev/null.
                if filename == "-" || (path.exists() && !path.is_file()) {
                    continue;
                }
                let Some(path) = resolve_path(path) else {
                    // add_exporter reports paths that cannot be resolved.
                    continue;
                };
                if let Some(previous) = paths.insert(path, flag) {
                    bail!("'--{previous}' and '--{flag}' write to the same file '{filename}'");
                }
            }
        }
        for (flag, export_type) in exports {
            if let Some(filename) = matches.get_one::<String>(flag) {
                export_manager.add_exporter(export_type, filename)?;
            }
        }
        Ok(export_manager)
    }

    /// Add an additional exporter to the ExportManager
    pub fn add_exporter(&mut self, export_type: ExportType, filename: &str) -> Result<()> {
        let exporter: Box<dyn Exporter> = match export_type {
            ExportType::Asciidoc => Box::<AsciidocExporter>::default(),
            ExportType::Csv => Box::<CsvExporter>::default(),
            ExportType::Json => Box::<JsonExporter>::default(),
            ExportType::Markdown => Box::<MarkdownExporter>::default(),
            ExportType::Orgmode => Box::<OrgmodeExporter>::default(),
        };

        self.exporters.push(ExporterWithTarget {
            exporter,
            target: if filename == "-" {
                ExportTarget::Stdout
            } else {
                let _ = File::create(filename)
                    .with_context(|| format!("Could not create export file '{filename}'"))?;
                ExportTarget::File(filename.to_string())
            },
        });

        Ok(())
    }

    /// Write the given results to all Exporters. The 'intermediate' flag specifies
    /// whether this is being called while still performing benchmarks, or if this
    /// is the final call after all benchmarks have been finished. In the former case,
    /// results are written to all file targets (to always have them up to date, even
    /// if a benchmark fails). In the latter case, we only print to stdout targets (in
    /// order not to clutter the output of hyperfine with intermediate results).
    pub fn write_results(&self, results: &[BenchmarkResult], intermediate: bool) -> Result<()> {
        for e in &self.exporters {
            let content = || e.exporter.serialize(results, &self.metrics);

            match e.target {
                ExportTarget::File(ref filename) => {
                    if intermediate {
                        write_to_file(filename, &content()?)?
                    }
                }
                ExportTarget::Stdout => {
                    if !intermediate {
                        let mut stdout = io::stdout().lock();
                        console_writeln!(stdout)?;
                        console_writeln!(stdout, "{}", String::from_utf8(content()?).unwrap())?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Resolve symlinks and ".." in the part of the path that exists, so that different
/// spellings of the same file compare equal.
fn resolve_path(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let existing = path.ancestors().find(|ancestor| ancestor.exists())?;
    let rest = path.strip_prefix(existing).ok()?;
    Some(existing.canonicalize().ok()?.join(rest))
}

/// Write the given content to a file with the specified name
fn write_to_file(filename: &str, content: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        // Avoid leaving trailing bytes when the new export is shorter.
        .truncate(true)
        .open(filename)?;
    file.write_all(content)
        .with_context(|| format!("Failed to export results to '{filename}'"))
}
