use indicatif::style::ProgressTracker;
use indicatif::{FormattedDuration, ProgressBar, ProgressState, ProgressStyle};
use std::fmt;
use std::time::{Duration, Instant};

use crate::options::OutputStyleOption;

#[cfg(not(windows))]
const TICK_SETTINGS: (&str, u64) = ("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ ", 80);

#[cfg(windows)]
const TICK_SETTINGS: (&str, u64) = (r"+-x| ", 200);

// Keep the message area 30 columns wide across preparation, the initial run,
// and estimates so that switching between them does not move the bar.
const DEFAULT_TEMPLATE: &str = " {spinner} {msg:<30} {wide_bar} ETA {eta_precise} ";
const INITIAL_TEMPLATE: &str =
    " {spinner} Initial run: {initial_elapsed:<17} {wide_bar} ETA {eta_precise} ";

// implemented as a patch/polyfill for `eta_precise` to fix regressions in newer
// versions of indicatif, see https://github.com/console-rs/indicatif/issues/580
#[derive(Clone, Default)]
struct AverageEta {
    pos: u64,
    elapsed_at_pos: Duration,
}

impl ProgressTracker for AverageEta {
    fn clone_box(&self) -> Box<dyn ProgressTracker> {
        Box::new(self.clone())
    }

    fn tick(&mut self, state: &ProgressState, _: Instant) {
        if state.pos() != self.pos {
            *self = Self {
                pos: state.pos(),
                elapsed_at_pos: state.elapsed(),
            };
        }
    }

    fn reset(&mut self, _: &ProgressState, _: Instant) {
        *self = Self::default();
    }

    fn write(&self, state: &ProgressState, w: &mut dyn fmt::Write) {
        let remaining = state.len().unwrap_or(0).saturating_sub(self.pos);
        let eta = match self.pos {
            0 => Duration::ZERO,
            pos => Duration::try_from_secs_f64(
                self.elapsed_at_pos.as_secs_f64() * remaining as f64 / pos as f64,
            )
            .unwrap_or(Duration::MAX),
        };
        write!(w, "{}", FormattedDuration(eta)).expect("writes to a String cannot fail");
    }
}

fn style_with_template(bar: &ProgressBar, template: &str) -> ProgressStyle {
    let template = if bar.prefix().is_empty() {
        template.to_owned()
    } else {
        format!("{{prefix}}\n{template}")
    };
    bar.style().template(&template).expect("no template error")
}

/// Show the benchmark heading above the progress bar, clearing both on completion.
pub fn set_benchmark_header(bar: &ProgressBar, header: String) {
    bar.set_prefix(header);
    bar.set_style(style_with_template(bar, DEFAULT_TEMPLATE));
}

/// Show the time elapsed since the initial benchmark command started.
pub fn start_initial_measurement(bar: &ProgressBar, started: Instant) {
    let style = style_with_template(bar, INITIAL_TEMPLATE).with_key(
        "initial_elapsed",
        move |_: &ProgressState, w: &mut dyn fmt::Write| {
            write!(w, "{}", FormattedDuration(started.elapsed())).unwrap();
        },
    );
    bar.set_style(style);
}

/// Stop showing the initial timer and display the next phase's message.
pub fn finish_initial_measurement(bar: &ProgressBar, message: String) {
    bar.set_message(message);
    bar.set_style(style_with_template(bar, DEFAULT_TEMPLATE));
}

/// Return a pre-configured progress bar
pub fn get_progress_bar(length: u64, msg: &str, option: OutputStyleOption) -> ProgressBar {
    let progressbar_style = match option {
        OutputStyleOption::Basic | OutputStyleOption::Color => ProgressStyle::default_bar(),
        _ => ProgressStyle::default_spinner()
            .tick_chars(TICK_SETTINGS.0)
            .template(DEFAULT_TEMPLATE)
            .expect("no template error")
            .with_key("eta_precise", AverageEta::default()),
    };

    let progress_bar = match option {
        OutputStyleOption::Basic | OutputStyleOption::Color => ProgressBar::hidden(),
        _ => ProgressBar::new(length),
    };
    progress_bar.set_style(progressbar_style);
    progress_bar.enable_steady_tick(Duration::from_millis(TICK_SETTINGS.1));
    progress_bar.set_message(msg.to_owned());

    progress_bar
}
