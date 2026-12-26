// builds the exe icon and version info into a COFF object
use std::path::PathBuf;

fn icon(size: u32) -> Vec<u8> {
    let s = size as f32;
    let inside = |x: f32, y: f32, l: f32, t: f32, r: f32, b: f32, rad: f32| {
        let dx = (l + rad - x).max(x - (r - rad)).max(0.0);
        let dy = (t + rad - y).max(y - (b - rad)).max(0.0);
        x >= l && x <= r && y >= t && y <= b && dx * dx + dy * dy <= rad * rad
    };
    let mut v = Vec::new();
    for n in [40, size, size * 2] { v.extend(n.to_le_bytes()); }
    v.extend([1, 0, 32, 0]);
    v.extend([0u8; 24]);
    for row in (0..size).rev() {
        for col in 0..size {
            let (mut lum, mut alpha) = (0f32, 0f32);
            for i in 0..16 {
                let x = (col as f32 + (i % 4) as f32 / 4.0 + 0.125) / s;
                let y = (row as f32 + (i / 4) as f32 / 4.0 + 0.125) / s;
                if !inside(x, y, 0.0, 0.0, 1.0, 1.0, 0.2) { continue; }
                alpha += 1.0;
                lum += if inside(x, y, 0.19, 0.52, 0.35, 0.80, 0.04) { 120.0 }
                    else if inside(x, y, 0.42, 0.36, 0.58, 0.80, 0.04) { 180.0 }
                    else if inside(x, y, 0.65, 0.20, 0.81, 0.80, 0.04) { 255.0 }
                    else { 20.0 };
            }
            let l = if alpha > 0.0 { (lum / alpha) as u8 } else { 0 };
            v.extend([l, l, l, (alpha / 16.0 * 255.0) as u8]);
        }
    }
    v.extend(vec![0u8; (size.div_ceil(32) * 4 * size) as usize]);
    v
}

fn u16s(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
fn pad(v: &mut Vec<u8>) { while v.len() % 4 != 0 { v.push(0); } }

fn block(key: &str, kind: u16, value_len: u16, value: &[u8], kids: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend(value_len.to_le_bytes());
    v.extend(kind.to_le_bytes());
    v.extend(u16s(key));
    pad(&mut v);
    v.extend(value);
    for k in kids { pad(&mut v); v.extend(k); }
    let n = v.len() as u16;
    v[..2].copy_from_slice(&n.to_le_bytes());
    v
}

fn version() -> Vec<u8> {
    let s = |k: &str, t: &str| block(k, 1, t.encode_utf16().count() as u16 + 1, &u16s(t), &[]);
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
    let table = block("040904b0", 1, 0, &[], &[
        s("CompanyName", "accessT0ken"), s("FileDescription", "AppTime"), s("ProductName", "AppTime"),
        s("InternalName", "AppTime"), s("LegalCopyright", "accessT0ken 2026"),
        s("FileVersion", &ver), s("ProductVersion", &ver), s("OriginalFilename", "AppTime.exe"),
    ]);
    let n: Vec<u32> = ver.split('.').map(|p| p.parse().unwrap()).collect();
    let mut fixed = Vec::new();
    for x in [0xFEEF04BD, 0x10000, n[0] << 16 | n[1], n[2] << 16, n[0] << 16 | n[1], n[2] << 16, 0x3f, 0, 0x40004, 1, 0, 0, 0u32] {
        fixed.extend(x.to_le_bytes());
    }
    block("VS_VERSION_INFO", 0, 52, &fixed, &[
        block("StringFileInfo", 1, 0, &[], &[table]),
        block("VarFileInfo", 1, 0, &[], &[block("Translation", 0, 4, &[0x09, 0x04, 0xb0, 0x04], &[])]),
    ])
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness></windowsSettings></application>
</assembly>"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let sizes = [16u32, 20, 24, 32, 48, 64];
    let mut group = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut icons = Vec::new();
    for (i, &s) in sizes.iter().enumerate() {
        let data = icon(s);
        group.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((data.len() as u32).to_le_bytes());
        group.extend((i as u16 + 1).to_le_bytes());
        icons.push((i as u32 + 1, data));
    }
    let types: Vec<(u32, Vec<(u32, Vec<u8>)>)> = vec![
        (3, icons), (14, vec![(1, group)]), (16, vec![(1, version())]), (24, vec![(1, MANIFEST.as_bytes().to_vec())]),
    ];

    let dir = |n: usize| { let mut v = vec![0u8; 14]; v.extend((n as u16).to_le_bytes()); v };
    let count: usize = types.iter().map(|t| t.1.len()).sum();
    let l2 = 16 + 8 * types.len();
    let l3 = l2 + types.iter().map(|t| 16 + 8 * t.1.len()).sum::<usize>();
    let entries = l3 + 24 * count;
    let mut at = entries + 16 * count;
    let (mut a, mut b, mut c, mut e, mut blob, mut relocs) = (dir(types.len()), vec![], vec![], vec![], vec![], vec![]);
    for (ty, items) in &types {
        a.extend(ty.to_le_bytes());
        a.extend(((l2 + b.len()) as u32 | 1 << 31).to_le_bytes());
        b.extend(dir(items.len()));
        for (id, data) in items {
            b.extend(id.to_le_bytes());
            b.extend(((l3 + c.len()) as u32 | 1 << 31).to_le_bytes());
            c.extend(dir(1));
            c.extend(1033u32.to_le_bytes());
            c.extend(((entries + e.len()) as u32).to_le_bytes());
            relocs.push((entries + e.len()) as u32);
            for n in [at as u32, data.len() as u32, 0, 0] { e.extend(n.to_le_bytes()); }
            let mut d = data.clone();
            while d.len() % 8 != 0 { d.push(0); }
            at += d.len();
            blob.extend(d);
        }
    }
    let raw = [a, b, c, e, blob].concat();
    let reloc_at = 60 + raw.len() as u32;
    let sym_at = reloc_at + 10 * relocs.len() as u32;
    let mut o = Vec::new();
    o.extend(0x8664u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(0u32.to_le_bytes());
    o.extend(sym_at.to_le_bytes());
    o.extend(1u32.to_le_bytes());
    o.extend([0u8; 4]);
    o.extend(b".rsrc\0\0\0");
    for n in [0, 0, raw.len() as u32, 60, reloc_at, 0] { o.extend(n.to_le_bytes()); }
    o.extend((relocs.len() as u16).to_le_bytes());
    o.extend(0u16.to_le_bytes());
    o.extend(0x4040_0040u32.to_le_bytes());
    o.extend(raw);
    for r in relocs { o.extend(r.to_le_bytes()); o.extend(0u32.to_le_bytes()); o.extend(3u16.to_le_bytes()); }
    o.extend(b".rsrc\0\0\0");
    o.extend(0u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(0u16.to_le_bytes());
    o.extend([3, 0]);
    o.extend(4u32.to_le_bytes());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("resources.o");
    std::fs::write(&out, o).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
