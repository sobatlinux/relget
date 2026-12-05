/// Receives progress events from core operations.
///
/// Frontends implement this to render progress; the core never writes to a
/// terminal itself.
pub trait Progress {
    /// Bytes written so far, and the total when known.
    fn download(&mut self, downloaded: u64, total: Option<u64>);
    /// One line of package-manager output, as it is produced.
    fn transaction_line(&mut self, line: &str);
}

/// A sink that discards every event.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoProgress;

impl Progress for NoProgress {
    fn download(&mut self, _downloaded: u64, _total: Option<u64>) {}
    fn transaction_line(&mut self, _line: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        downloads: Vec<(u64, Option<u64>)>,
        lines: Vec<String>,
    }

    impl Progress for Recorder {
        fn download(&mut self, downloaded: u64, total: Option<u64>) {
            self.downloads.push((downloaded, total));
        }

        fn transaction_line(&mut self, line: &str) {
            self.lines.push(line.to_owned());
        }
    }

    #[test]
    fn a_custom_sink_receives_events() {
        let mut recorder = Recorder::default();

        recorder.download(10, Some(100));
        recorder.download(100, Some(100));
        recorder.transaction_line("Installing: 1 package");

        assert_eq!(recorder.downloads, vec![(10, Some(100)), (100, Some(100))]);
        assert_eq!(recorder.lines, vec!["Installing: 1 package"]);
    }

    #[test]
    fn the_noop_sink_accepts_events() {
        let mut sink = NoProgress;

        sink.download(1, Some(2));
        sink.transaction_line("ignored");
    }
}
