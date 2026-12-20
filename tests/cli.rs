//! End-to-end tests for the `xkcd` binary.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn xkcd(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xkcd"))
        .args(args)
        .output()
        .unwrap()
}

fn xkcd_stdin(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_xkcd"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// A fresh scratch directory per test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("xkcd-cli-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[track_caller]
fn assert_svg(o: &Output) {
    assert!(o.status.success(), "failed: {}", stderr(o));
    assert!(stdout(o).starts_with("<svg"), "not svg: {}", stdout(o));
}

#[test]
fn inline_bar_to_stdout() {
    let o = xkcd(&[
        "bar", "--labels", "a,b", "--series", "s=1,2", "--title", "Hello",
    ]);
    assert_svg(&o);
    assert!(stdout(&o).contains("<title>Hello</title>"));
}

#[test]
fn every_chart_type_inline() {
    assert_svg(&xkcd(&[
        "line",
        "--series",
        "a=1,3,2",
        "--series",
        "b=2,2,2",
        "--markers",
        "dot",
        "--note",
        "1,3=peak",
    ]));
    assert_svg(&xkcd(&[
        "pie",
        "--slice",
        "x=1",
        "--slice",
        "y=2",
        "--donut",
        "0.5",
        "--percent",
    ]));
    assert_svg(&xkcd(&[
        "radar", "--labels", "a,b,c", "--series", "s=1,2,3", "--max", "5",
    ]));
    assert_svg(&xkcd(&[
        "bar",
        "--series",
        "s=1,-2",
        "--theme",
        "classic",
        "--size",
        "300x200",
        "--legend",
        "on",
        "--y-range",
        "-5,5",
        "--vline",
        "0.5=mid",
        "--hline",
        "1",
        "--grid",
        "--arrows",
        "--fill",
        "hatch",
    ]));
}

#[test]
fn csv_inputs() {
    let dir = scratch("csv");
    let bar = dir.join("bar.csv");
    std::fs::write(&bar, "day,Coffee,Tea\nMon,3,1\nTue,5,\n").unwrap();
    let o = xkcd(&["bar", bar.to_str().unwrap(), "--legend", "top-left"]);
    assert_svg(&o);
    assert!(stdout(&o).contains("Coffee") && stdout(&o).contains("Tea"));

    // Numeric first column: an XY line chart.
    let xy = dir.join("xy.csv");
    std::fs::write(&xy, "0,0\n1,1\n2,4\n").unwrap();
    assert_svg(&xkcd(&["line", xy.to_str().unwrap(), "--scatter"]));

    let pie = dir.join("pie.csv");
    std::fs::write(&pie, "label,value\nA,1\nB,2\n").unwrap();
    assert_svg(&xkcd(&["pie", pie.to_str().unwrap()]));

    // CSV from stdin.
    assert_svg(&xkcd_stdin(&["radar", "-"], "a,1\nb,2\nc,3\n"));
}

#[test]
fn png_output_and_scale() {
    let dir = scratch("png");
    let out = dir.join("chart.png");
    let o = xkcd(&[
        "pie",
        "--slice",
        "x=1",
        "-o",
        out.to_str().unwrap(),
        "--scale",
        "0.5",
    ]);
    assert!(o.status.success(), "{}", stderr(&o));
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    // 600x400 at 0.5x: the IHDR width field is 300.
    assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 300);

    // --format png to a pipe.
    let o = xkcd(&["pie", "--slice", "x=1", "--format", "png"]);
    assert!(o.status.success());
    assert_eq!(&o.stdout[1..4], b"PNG");
}

#[test]
fn init_templates_render() {
    let dir = scratch("init");
    for kind in ["bar", "line", "pie", "radar"] {
        let o = xkcd(&["init", kind]);
        assert!(o.status.success());
        let spec = dir.join(format!("{kind}.toml"));
        std::fs::write(&spec, &o.stdout).unwrap();
        let out = dir.join(format!("{kind}.svg"));
        let r = xkcd(&[
            "render",
            spec.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        assert!(r.status.success(), "{kind}: {}", stderr(&r));
        assert!(std::fs::read_to_string(&out).unwrap().starts_with("<svg"));
    }
}

#[test]
fn render_json_from_stdin() {
    let o = xkcd_stdin(
        &["render", "-"],
        r#"{"type": "bar", "labels": ["a"], "series": [{"name": "s", "values": [1]}]}"#,
    );
    assert_svg(&o);
}

#[test]
fn errors_are_reported() {
    let cases: &[(&[&str], &str)] = &[
        (&["bar"], "no data"),
        (&["bar", "--series", "a=1,x"], "is not a number"),
        (
            &["bar", "--series", "a=1", "--theme", "neon"],
            "unknown theme",
        ),
        (&["bar", "--series", "a=1", "-o", "x.bmp"], ".bmp"),
        (&["pie"], "--slice"),
        (&["render", "/definitely/missing.toml"], "can't read"),
    ];
    for (args, needle) in cases {
        let o = xkcd(args);
        assert!(!o.status.success(), "{args:?} should fail");
        assert!(stderr(&o).contains(needle), "{args:?}: {}", stderr(&o));
    }
    let o = xkcd_stdin(&["render", "-"], "type = \"bar\"\ntitel = \"x\"\n");
    assert!(stderr(&o).contains("titel"), "{}", stderr(&o));

    let dir = scratch("errors");
    let bad = dir.join("bad.csv");
    std::fs::write(&bad, "a,b\nx,1\ny,oops\n").unwrap();
    let o = xkcd(&["bar", bad.to_str().unwrap()]);
    assert!(stderr(&o).contains("row 3, column 2"), "{}", stderr(&o));
}
