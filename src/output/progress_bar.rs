use indicatif::{FormattedDuration, ProgressBar, ProgressState, ProgressStyle};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::options::OutputStyleOption;

#[derive(Debug, Default)]
struct EtaEstimator {
    last_pos: u64,
    last_pos_elapsed: Duration,
}

impl EtaEstimator {
    fn estimate(&mut self, pos: u64, len: Option<u64>, elapsed: Duration) -> Duration {
        let Some(len) = len else {
            return Duration::ZERO;
        };

        if pos == 0 {
            self.last_pos = 0;
            self.last_pos_elapsed = Duration::ZERO;
            return Duration::ZERO;
        }

        if pos >= len {
            return Duration::ZERO;
        }

        if pos != self.last_pos {
            self.last_pos = pos;
            self.last_pos_elapsed = elapsed;
        }

        let avg_per_step = self.last_pos_elapsed.div_f64(self.last_pos as f64);
        let remaining_steps = len - pos;
        let current_step_elapsed = elapsed.saturating_sub(self.last_pos_elapsed);

        let current_step_remaining = avg_per_step.saturating_sub(current_step_elapsed);
        let future_steps_remaining = avg_per_step.mul_f64((remaining_steps - 1) as f64);

        current_step_remaining.saturating_add(future_steps_remaining)
    }
}

#[cfg(not(windows))]
const TICK_SETTINGS: (&str, u64) = ("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ ", 80);

#[cfg(windows)]
const TICK_SETTINGS: (&str, u64) = (r"+-x| ", 200);

// Keep the message area 30 columns wide across preparation, the initial run,
// and estimates so that switching between them does not move the bar.
const DEFAULT_TEMPLATE: &str = " {spinner} {msg:<30} {wide_bar} ETA {eta_precise} ";
const INITIAL_TEMPLATE: &str =
    " {spinner} Initial run: {initial_elapsed:<17} {wide_bar} ETA {eta_precise} ";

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
    let estimator = Arc::new(Mutex::new(EtaEstimator::default()));
    let progressbar_style = match option {
        OutputStyleOption::Basic | OutputStyleOption::Color => ProgressStyle::default_bar(),
        _ => ProgressStyle::default_spinner()
            .tick_chars(TICK_SETTINGS.0)
            .template(DEFAULT_TEMPLATE)
            .expect("no template error")
            .with_key(
                "eta_precise",
                move |state: &ProgressState, w: &mut dyn fmt::Write| {
                    let mut est = estimator.lock().unwrap();
                    let eta = est.estimate(state.pos(), state.len(), state.elapsed());
                    write!(w, "{}", FormattedDuration(eta)).unwrap();
                },
            ),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eta_counts_down_during_long_run() {
        let mut estimator = EtaEstimator::default();

        // No completed runs yet.
        assert_eq!(
            estimator.estimate(0, Some(2), Duration::from_secs(3)),
            Duration::ZERO
        );

        // First 5s run completes -> ETA starts at 5s.
        assert_eq!(
            estimator.estimate(1, Some(2), Duration::from_secs(5)),
            Duration::from_secs(5)
        );

        // Mid-way through the second run, ETA decreases instead of freezing or growing.
        assert_eq!(
            estimator.estimate(1, Some(2), Duration::from_secs(6)),
            Duration::from_secs(4)
        );
        assert_eq!(
            estimator.estimate(1, Some(2), Duration::from_secs(8)),
            Duration::from_secs(2)
        );
        assert_eq!(
            estimator.estimate(1, Some(2), Duration::from_secs(10)),
            Duration::ZERO
        );

        // If the current run exceeds the previous average, ETA stays clamped at 0.
        assert_eq!(
            estimator.estimate(1, Some(2), Duration::from_secs(12)),
            Duration::ZERO
        );

        // Completed.
        assert_eq!(
            estimator.estimate(2, Some(2), Duration::from_secs(12)),
            Duration::ZERO
        );
    }

    #[test]
    fn eta_updates_for_multi_run_benchmark_and_overrun() {
        let mut estimator = EtaEstimator::default();

        // First 2-hour run finishes out of 10 total runs -> 18h remaining.
        let two_hours = Duration::from_secs(2 * 3600);
        assert_eq!(
            estimator.estimate(1, Some(10), two_hours),
            Duration::from_secs(18 * 3600)
        );

        // 30 minutes into run 2 -> 17h30m remaining.
        assert_eq!(
            estimator.estimate(1, Some(10), Duration::from_secs(2 * 3600 + 1800)),
            Duration::from_secs(17 * 3600 + 1800)
        );

        // Run 2 overruns the 2h average by 10m -> current run remaining clamps to 0,
        // leaving 8 future runs * 2h = 16h (does not runaway or subtract from future runs).
        assert_eq!(
            estimator.estimate(1, Some(10), Duration::from_secs(4 * 3600 + 600)),
            Duration::from_secs(16 * 3600)
        );

        // Run 2 completes at 4h10m -> new average is 2h05m, 8 runs remain = 16h40m.
        assert_eq!(
            estimator.estimate(2, Some(10), Duration::from_secs(4 * 3600 + 600)),
            Duration::from_secs(8 * (2 * 3600 + 300))
        );
    }

    #[test]
    fn eta_handles_missing_length_and_reset() {
        let mut estimator = EtaEstimator::default();

        assert_eq!(
            estimator.estimate(1, None, Duration::from_secs(5)),
            Duration::ZERO
        );
        assert_eq!(
            estimator.estimate(1, Some(4), Duration::from_secs(5)),
            Duration::from_secs(15)
        );
        // Reset back to 0 clears recorded state.
        assert_eq!(
            estimator.estimate(0, Some(4), Duration::from_secs(10)),
            Duration::ZERO
        );
        assert_eq!(
            estimator.estimate(1, Some(4), Duration::from_secs(12)),
            Duration::from_secs(36)
        );
    }
}
