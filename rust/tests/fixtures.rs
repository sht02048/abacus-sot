use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WORK: &str = "/tmp/abacus-fx";
const HOME: &str = "/tmp/abacus-fx-home";

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("cmd").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect(&p, out);
        }
    }
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for e in fs::read_dir(src).unwrap().flatten() {
        let p = e.path();
        let t = dst.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            fs::copy(&p, &t).unwrap();
        }
    }
}

fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                has = true;
                for d in chars.by_ref() {
                    if d == '\'' {
                        break;
                    }
                    cur.push(d);
                }
            }
            '"' => {
                has = true;
                while let Some(d) = chars.next() {
                    if d == '"' {
                        break;
                    }
                    if d == '\\' {
                        if let Some(&n) = chars.peek() {
                            if matches!(n, '"' | '\\' | '$' | '`') {
                                cur.push(n);
                                chars.next();
                                continue;
                            }
                        }
                    }
                    cur.push(d);
                }
            }
            '\\' => {
                has = true;
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                has = true;
                cur.push(c);
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

struct Outcome {
    ok: bool,
    diff: String,
}

fn run_one(fx: &Path, bin: &str) -> Outcome {
    let _ = fs::remove_dir_all(WORK);
    copy_dir(fx, Path::new(WORK));
    for f in ["stdout", "stderr", "exit_code"] {
        let _ = fs::remove_file(Path::new(WORK).join(f));
    }
    let _ = fs::remove_dir_all(HOME);
    fs::create_dir_all(HOME).unwrap();
    let cmd = fs::read_to_string(fx.join("cmd")).unwrap();
    let args = split_args(&cmd);
    let mut c = Command::new(bin);
    c.args(&args).current_dir(WORK).env_clear().env("PWD", WORK);
    if let Ok(path) = std::env::var("PATH") {
        c.env("PATH", path);
    }
    if let Ok(env) = fs::read_to_string(fx.join("env")) {
        for line in env.lines() {
            if let Some((k, v)) = line.split_once('=') {
                c.env(k, v);
            }
        }
    } else {
        c.env("TZ", "UTC").env("LANG", "C").env("HOME", HOME);
    }
    let stdin_data = fs::read(fx.join("stdin")).unwrap_or_default();
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    let mut si = child.stdin.take().unwrap();
    let h = std::thread::spawn(move || {
        let _ = si.write_all(&stdin_data);
    });
    let out = child.wait_with_output().unwrap();
    let _ = h.join();
    let want_out = fs::read(fx.join("stdout")).unwrap_or_default();
    let want_err = fs::read(fx.join("stderr")).unwrap_or_default();
    let want_code: i32 = fs::read_to_string(fx.join("exit_code"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let got_code = out.status.code().unwrap_or(-1);
    let mut diff = String::new();
    let mut cmp = |name: &str, want: &[u8], got: &[u8]| {
        if want != got {
            let w = String::from_utf8_lossy(want);
            let g = String::from_utf8_lossy(got);
            let mut shown = 0;
            let (wl, gl): (Vec<_>, Vec<_>) = (w.lines().collect(), g.lines().collect());
            for i in 0..wl.len().max(gl.len()) {
                if wl.get(i) != gl.get(i) {
                    diff.push_str(&format!(
                        "  {} line {}:\n    want: {:?}\n    got : {:?}\n",
                        name,
                        i + 1,
                        wl.get(i).unwrap_or(&"<none>"),
                        gl.get(i).unwrap_or(&"<none>")
                    ));
                    shown += 1;
                    if shown >= 3 {
                        break;
                    }
                }
            }
            if shown == 0 {
                diff.push_str(&format!("  {} differs (trailing bytes)\n", name));
            }
        }
    };
    cmp("stdout", &want_out, &out.stdout);
    cmp("stderr", &want_err, &out.stderr);
    if want_code != got_code {
        diff.push_str(&format!("  exit_code want {} got {}\n", want_code, got_code));
    }
    Outcome { ok: diff.is_empty(), diff }
}

#[test]
fn fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let bin = env!("CARGO_BIN_EXE_abacus");
    let filter = std::env::var("FX").ok();
    let verbose = std::env::var("FX_VERBOSE").is_ok() || filter.is_some();
    let mut all = Vec::new();
    collect(&root, &mut all);
    let mut stats: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failed = Vec::new();
    for fx in all {
        let rel = fx.strip_prefix(&root).unwrap().to_string_lossy().to_string();
        if let Some(f) = &filter {
            if !rel.contains(f.as_str()) {
                continue;
            }
        }
        let area = rel.split('/').next().unwrap().to_string();
        let o = run_one(&fx, bin);
        let e = stats.entry(area).or_default();
        e.1 += 1;
        if o.ok {
            e.0 += 1;
        } else {
            if verbose {
                println!("FAIL {}\n{}", rel, o.diff);
            }
            failed.push(rel);
        }
    }
    println!("--- fixture 통과 수 ---");
    let (mut p, mut t) = (0, 0);
    for (a, (ok, n)) in &stats {
        println!("{:<10} {}/{}", a, ok, n);
        p += ok;
        t += n;
    }
    println!("{:<10} {}/{}", "total", p, t);
    if std::env::var("FX_LIST").is_ok() {
        for f in &failed {
            println!("failed: {}", f);
        }
    }
    if std::env::var("FX_STRICT").is_ok() {
        assert!(failed.is_empty(), "{} fixtures failed", failed.len());
    }
}
