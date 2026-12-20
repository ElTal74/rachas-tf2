// Crea los recursos de Windows del .exe (icono, manifiesto y versión) sin herramientas externas.
use std::fs;
use std::path::PathBuf;

fn push_u16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn push_u32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn push_wstr(v: &mut Vec<u8>, s: &str) {
    for c in s.encode_utf16() {
        push_u16(v, c);
    }
    push_u16(v, 0);
}
fn align4(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}

/// Una entrada de un archivo .res (tipo y nombre numéricos).
fn res_entry(out: &mut Vec<u8>, rtype: u16, name: u16, lang: u16, data: &[u8]) {
    let mut hdr = Vec::new();
    push_u32(&mut hdr, data.len() as u32);
    push_u32(&mut hdr, 0); // tamaño de la cabecera, se rellena luego
    push_u16(&mut hdr, 0xFFFF);
    push_u16(&mut hdr, rtype);
    push_u16(&mut hdr, 0xFFFF);
    push_u16(&mut hdr, name);
    align4(&mut hdr);
    push_u32(&mut hdr, 0); // DataVersion
    push_u16(&mut hdr, 0x1030); // MOVEABLE | PURE | DISCARDABLE
    push_u16(&mut hdr, lang);
    push_u32(&mut hdr, 0); // Version
    push_u32(&mut hdr, 0); // Characteristics
    let hl = hdr.len() as u32;
    hdr[4..8].copy_from_slice(&hl.to_le_bytes());
    out.extend_from_slice(&hdr);
    out.extend_from_slice(data);
    align4(out);
}

/// Nodo de VS_VERSIONINFO: wLength, wValueLength, wType, clave, valor e hijos.
fn ver_node(key: &str, value: &[u8], value_len: u16, wtype: u16, children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = Vec::new();
    push_u16(&mut v, 0);
    push_u16(&mut v, value_len);
    push_u16(&mut v, wtype);
    push_wstr(&mut v, key);
    align4(&mut v);
    v.extend_from_slice(value);
    for c in children {
        align4(&mut v);
        v.extend_from_slice(c);
    }
    let len = v.len() as u16;
    v[0..2].copy_from_slice(&len.to_le_bytes());
    v
}

fn ver_string(key: &str, val: &str) -> Vec<u8> {
    let mut value = Vec::new();
    push_wstr(&mut value, val);
    let chars = val.encode_utf16().count() as u16 + 1;
    ver_node(key, &value, chars, 1, &[])
}

fn version_resource(ver: &str) -> Vec<u8> {
    let parts: Vec<u16> = ver.split('.').map(|p| p.parse().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).collect();
    let ms = ((parts[0] as u32) << 16) | parts[1] as u32;
    let ls = ((parts[2] as u32) << 16) | parts[3] as u32;
    let mut fixed = Vec::new();
    for x in [0xFEEF04BDu32, 0x00010000, ms, ls, ms, ls, 0x3F, 0, 0x00040004, 1, 0, 0, 0] {
        push_u32(&mut fixed, x);
    }
    let full = format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3]);
    let strings = vec![
        ver_string("CompanyName", "ElTal"),
        ver_string("FileDescription", "Rachas TF2 - contador de rachas para Team Fortress 2"),
        ver_string("FileVersion", &full),
        ver_string("InternalName", "RachasTF2"),
        ver_string("LegalCopyright", "© 2026 ElTal · MIT"),
        ver_string("OriginalFilename", "RachasTF2.exe"),
        ver_string("ProductName", "Rachas TF2"),
        ver_string("ProductVersion", ver),
    ];
    let table = ver_node("040904B0", &[], 0, 1, &strings);
    let sfi = ver_node("StringFileInfo", &[], 0, 1, &[table]);
    let mut trans = Vec::new();
    push_u16(&mut trans, 0x0409);
    push_u16(&mut trans, 0x04B0);
    let var = ver_node("Translation", &trans, 4, 0, &[]);
    let vfi = ver_node("VarFileInfo", &[], 0, 1, &[var]);
    ver_node("VS_VERSION_INFO", &fixed, fixed.len() as u16, 0, &[sfi, vfi])
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="ElTal.RachasTF2" version="3.0.0.0"/>
  <description>Rachas TF2</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").map(|o| o != "windows").unwrap_or(true) {
        return;
    }
    let mut res = Vec::new();
    // entrada vacía obligatoria al principio de un .res
    res.extend_from_slice(&[0, 0, 0, 0, 0x20, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    res.extend_from_slice(&[0u8; 16]);

    // Icono: cada imagen del .ico es un RT_ICON y el grupo un RT_GROUP_ICON
    if let Ok(ico) = fs::read("assets/icon.ico") {
        if ico.len() > 6 && ico[2] == 1 {
            let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
            let mut group = Vec::new();
            push_u16(&mut group, 0);
            push_u16(&mut group, 1);
            push_u16(&mut group, count as u16);
            for i in 0..count {
                let e = &ico[6 + i * 16..6 + i * 16 + 16];
                let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
                let off = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
                let id = (i + 1) as u16;
                res_entry(&mut res, 3, id, 0x0409, &ico[off..off + size]);
                group.extend_from_slice(&e[0..8]);
                push_u32(&mut group, size as u32);
                push_u16(&mut group, id);
            }
            res_entry(&mut res, 14, 1, 0x0409, &group);
        }
    } else {
        println!("cargo:warning=assets/icon.ico no existe todavía: el .exe no llevará icono");
    }
    res_entry(&mut res, 24, 1, 0x0409, MANIFEST.as_bytes());
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    res_entry(&mut res, 16, 1, 0x0409, &version_resource(&ver));

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("rachas-tf2.res");
    fs::write(&out, &res).expect("no se pudo escribir el .res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
