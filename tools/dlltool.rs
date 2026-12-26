// rust's dlltool.exe needs as.exe, so build import libs with lld instead
use std::{env, fs, path::PathBuf, process::{exit, Command}};

fn main() {
    let a: Vec<String> = env::args().collect();
    let get = |f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1)).unwrap_or_else(|| panic!("missing {}", f)).clone();
    let (def, dll, out) = (get("-d"), get("-D"), get("-l"));
    let body: String = fs::read_to_string(&def).unwrap().lines().filter(|l| !l.trim_start().starts_with("LIBRARY")).map(|l| format!("{l}\n")).collect();
    let my = format!("{def}.lld.def");
    fs::write(&my, format!("LIBRARY \"{dll}\"\n{body}")).unwrap();
    let lld = PathBuf::from(env::var("RUST_LLD").expect("RUST_LLD"));
    let ok = Command::new(lld).args(["-flavor", "link", "/lib", "/nologo", "/machine:x64"]).arg(format!("/def:{my}")).arg(format!("/out:{out}")).status().unwrap();
    exit(ok.code().unwrap_or(1));
}
