//! Signs releases for the app's updater. Only for whoever publishes OpenM68; it is not part
//! of a release. Used by the scripts in `tools/release`.

use m68::update::{hex, public_key, Release, Version, PUBLIC_KEY};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["new-key", key] => new_key(key),
        ["sign", key, version, zip, out] => sign(key, version, zip, out, PUBLIC_KEY),
        // For replacing a leaked key: signs with the key that installed copies still expect.
        ["sign", key, version, zip, out, public] => sign(key, version, zip, out, public),
        ["verify", file, zip] => verify(file, zip, PUBLIC_KEY),
        _ => Err("Usage:\n  m68sign new-key KEY\n  m68sign sign KEY VERSION ZIP OUT [PUBLIC_KEY]\n  m68sign verify FILE ZIP".into()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("Could not read {path}: {e}"))
}

fn text(path: &str) -> Result<String, String> {
    String::from_utf8(read(path)?).map_err(|_| format!("{path} is not a text file."))
}

/// Creates a private key and prints the public one. Never replaces an existing key.
fn new_key(path: &str) -> Result<(), String> {
    let mut seed = [0; 32];
    let random = fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed));
    random.map_err(|e| format!("No source of random numbers; run this in the build container: {e}"))?;
    let seed = hex(&seed);
    let file = OpenOptions::new().write(true).create_new(true).open(path);
    file.and_then(|mut f| writeln!(f, "{seed}")).map_err(|e| format!("Could not create {path}: {e}"))?;
    println!("{}", public_key(&seed)?);
    Ok(())
}

fn sign(key: &str, version: &str, zip: &str, out: &str, public: &str) -> Result<(), String> {
    let seed = text(key)?;
    if public_key(&seed)? != public {
        return Err(format!("This is not the private key for {public}."));
    }
    let version = Version::parse(version).ok_or("The version must look like 1.2.3.")?;
    let signed = Release::describe(version, &read(zip)?).sign(&seed)?;
    fs::write(out, signed).map_err(|e| format!("Could not write {out}: {e}"))?;
    verify(out, zip, public)
}

fn verify(file: &str, zip: &str, public: &str) -> Result<(), String> {
    let release = Release::open(&text(file)?, public)?;
    if !release.matches(&read(zip)?) {
        return Err(format!("{zip} is not the file that was signed."));
    }
    println!("Signed for OpenM68 {}", release.version);
    Ok(())
}
