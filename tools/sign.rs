use ed25519_compact::{KeyPair, Seed};
use std::{env, fs, path::Path};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    let s = s.trim();
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn main() {
    let a: Vec<String> = env::args().collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[1..] {
        ["keygen", file] => {
            assert!(!Path::new(file).exists(), "{file} already exists");
            let seed = Seed::generate();
            fs::write(file, hex(&*seed)).unwrap();
            println!("{}", hex(&*KeyPair::from_seed(seed).pk));
        }
        ["sign", file, version, exe] => {
            let seed = Seed::from_slice(&unhex(&fs::read_to_string(file).unwrap())).unwrap();
            let mut msg = format!("AppTime {version}\n").into_bytes();
            msg.extend(fs::read(exe).unwrap());
            println!("{version}\n{}", hex(&*KeyPair::from_seed(seed).sk.sign(msg, None)));
        }
        _ => panic!("sign keygen <file> | sign sign <file> <version> <exe>"),
    }
}
