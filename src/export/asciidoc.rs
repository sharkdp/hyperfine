use super::markup::Alignment;
use crate::export::markup::MarkupExporter;

#[derive(Default)]
pub struct AsciidocExporter {}

impl MarkupExporter for AsciidocExporter {
    fn table_header(&self, cell_aligmnents: &[Alignment]) -> String {
        format!(
            "[cols=\"{}\"]\n|===",
            cell_aligmnents
                .iter()
                .map(|a| match a {
                    Alignment::Left => "<",
                    Alignment::Right => ">",
                })
                .collect::<Vec<&str>>()
                .join(",")
        )
    }

    fn table_footer(&self, _cell_aligmnents: &[Alignment]) -> String {
        "|===\n".to_string()
    }

    fn table_row(&self, cells: &[&str]) -> String {
        let mut row = String::from("\n");
        for cell in cells {
            row.push('|');
            if !cell.is_empty() {
                row.push(' ');
                row.push_str(cell);
            }
            row.push('\n');
        }
        row
    }

    fn table_divider(&self, _cell_aligmnents: &[Alignment]) -> String {
        "".to_string()
    }

    fn command(&self, cmd: &str) -> String {
        if !cmd.contains('`') {
            return format!("`{cmd}`");
        }
        // A backtick ends a constrained monospace span. Pick a passthrough
        // delimiter that is not itself present in the command.
        format!("`{}`", literal_command(cmd))
    }
}

fn literal_command(cmd: &str) -> String {
    if !cmd.contains("+++") {
        return format!("+++{cmd}+++");
    }
    if !cmd.contains("$$") {
        return format!("$${cmd}$$");
    }
    let trailing = cmd.len() - cmd.trim_end_matches('\\').len();
    let body = &cmd[..cmd.len() - trailing];
    let mut passthrough = format!("pass:[{}]", body.replace(']', r"\]"));
    if trailing > 0 {
        passthrough.push_str("+++");
        passthrough.push_str(&cmd[cmd.len() - trailing..]);
        passthrough.push_str("+++");
    }
    passthrough
}

/// Check Asciidoc-based data row formatting
#[test]
fn test_asciidoc_exporter_table_data() {
    let exporter = AsciidocExporter::default();
    let data = vec!["a", "b", "c"];

    let actual = exporter.table_row(&data);
    let expect = "\n| a\n| b\n| c\n";

    assert_eq!(expect, actual);
}

/// Check Asciidoc-based table header formatting
#[test]
fn test_asciidoc_exporter_table_header() {
    let exporter = AsciidocExporter::default();
    let cells_alignment = [
        Alignment::Left,
        Alignment::Right,
        Alignment::Right,
        Alignment::Right,
        Alignment::Right,
    ];

    let actual = exporter.table_header(&cells_alignment);
    let expect = "[cols=\"<,>,>,>,>\"]\n|===";

    assert_eq!(expect, actual);
}

#[test]
fn test_asciidoc_command_with_backticks() {
    let exporter = AsciidocExporter::default();

    for (command, expected) in [
        ("echo `uname`", "`+++echo `uname`+++`"),
        ("`", "`+++`+++`"),
        ("echo ``quoted``", "`+++echo ``quoted``+++`"),
        ("echo +++ `x`", "`$$echo +++ `x`$$`"),
        (
            "echo +++ $$ `x` a]b\\",
            "`pass:[echo +++ $$ `x` a\\]b]+++\\+++`",
        ),
        ("echo", "`echo`"),
    ] {
        assert_eq!(exporter.command(command), expected, "{command:?}");
    }
}
