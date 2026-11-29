//! mizan-license — the vendor's tool for Mizan licences (ADR-0007).
//!
//!   mizan-license keygen --out mizan-vendor.key
//!       Creates the signing key. Run once, on the vendor's own computer. Keep the file
//!       secret and backed up: whoever has it can issue licences. Prints the public key
//!       to embed in the app (crates/cabinet-core/src/license.rs, VENDOR_PUBLIC_KEY).
//!
//!   mizan-license issue --key mizan-vendor.key --licensee "Cabinet X" --seats 4 \
//!                       --edition firm --expires 2027-12-31
//!       Prints a licence to send to the customer.
//!
//!   mizan-license verify --public <hex> <licence>
//!       Checks a licence and prints what it contains.

use cabinet_core::license::{self, License};
use ed25519_dalek::SigningKey;
use std::collections::HashMap;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("keygen") => keygen(&flags(&args[1..])),
        Some("issue") => issue(&flags(&args[1..])),
        Some("verify") => verify(&args[1..]),
        // Double-clicked in Windows Explorer: ask questions instead of expecting arguments.
        None => return interactive(),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage:
  mizan-license keygen --out FILE
  mizan-license issue --key FILE --licensee NAME --seats N --edition solo|firm --expires YYYY-MM-DD [--id ID]
  mizan-license verify --public HEX LICENCE";

fn flags(args: &[String]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(name) = a.strip_prefix("--") {
            m.insert(name.to_string(), it.next().cloned().unwrap_or_default());
        }
    }
    m
}

fn need<'a>(f: &'a HashMap<String, String>, name: &str) -> Result<&'a str, String> {
    f.get(name).map(String::as_str).filter(|v| !v.is_empty()).ok_or_else(|| format!("missing --{name}\n\n{USAGE}"))
}

fn keygen(f: &HashMap<String, String>) -> Result<(), String> {
    let out = need(f, "out")?;
    if std::path::Path::new(out).exists() {
        return Err(format!("{out} already exists; refusing to overwrite a signing key"));
    }
    let key = SigningKey::generate(&mut rand::rngs::OsRng);
    std::fs::write(out, hex::encode(key.to_bytes())).map_err(|e| format!("cannot write {out}: {e}"))?;
    println!("Signing key written to {out}. Keep it secret and make a backup.");
    println!("Public key (put it in VENDOR_PUBLIC_KEY):");
    println!("{}", hex::encode(key.verifying_key().to_bytes()));
    Ok(())
}

fn load_key(path: &str) -> Result<SigningKey, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let bytes: [u8; 32] = hex::decode(text.trim()).ok().and_then(|b| b.try_into().ok())
        .ok_or_else(|| format!("{path} is not a Mizan signing key"))?;
    Ok(SigningKey::from_bytes(&bytes))
}

fn issue(f: &HashMap<String, String>) -> Result<(), String> {
    let key = load_key(need(f, "key")?)?;
    let edition = need(f, "edition")?;
    if edition != "solo" && edition != "firm" {
        return Err("--edition must be solo or firm".into());
    }
    let seats: u32 = need(f, "seats")?.parse().map_err(|_| "--seats must be a number")?;
    if seats == 0 || (edition == "solo" && seats != 1) {
        return Err("a solo licence has exactly 1 seat; a firm licence at least 1".into());
    }
    let expires = need(f, "expires")?.to_string();
    if license::day_number(&expires).is_none() {
        return Err("--expires must be a date like 2027-12-31".into());
    }
    let today = today();
    let lic = License {
        id: f.get("id").cloned().unwrap_or_else(|| format!("MZ-{}", &uuid::Uuid::now_v7().simple().to_string()[..12].to_uppercase())),
        licensee: need(f, "licensee")?.to_string(),
        seats,
        edition: edition.to_string(),
        issued: today,
        expires,
    };
    let text = license::sign(&lic, &key);
    // Self-check against the matching public key before handing it out.
    license::verify(&text, &hex::encode(key.verifying_key().to_bytes())).map_err(|e| e.to_string())?;
    eprintln!("Licence {} for {} — {} seat(s), {} edition, valid until {}", lic.id, lic.licensee, lic.seats, lic.edition, lic.expires);
    println!("{text}");
    Ok(())
}

fn verify(args: &[String]) -> Result<(), String> {
    let f = flags(args);
    let public = need(&f, "public")?;
    let text = args.iter().rev().find(|a| a.starts_with("MIZAN-")).ok_or("give the licence text")?;
    let lic = license::verify(text, public).map_err(|e| e.to_string())?;
    println!("{}", serde_json_pretty(&lic));
    Ok(())
}

fn serde_json_pretty(l: &License) -> String {
    format!(
        "id:       {}\nlicensee: {}\nseats:    {}\nedition:  {}\nissued:   {}\nexpires:  {}",
        l.id, l.licensee, l.seats, l.edition, l.issued, l.expires
    )
}

fn today() -> String {
    let days = cabinet_core::now_ms().div_euclid(86_400_000);
    // Civil date from days since 1970-01-01 (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn ask(question: &str) -> String {
    use std::io::Write;
    print!("{question} ");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok();
    line.trim().to_string()
}

/// Menu shown when the program is opened without arguments (double-click), so the
/// vendor never needs a command prompt. Keeps the window open until Enter is pressed.
fn interactive() -> ExitCode {
    // The key lives next to the program unless the vendor moves it.
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    let key_path = dir.join("mizan-vendor.key");
    let key = key_path.to_string_lossy().to_string();
    println!("=== Mizan licence tool / أداة مفاتيح ميزان ===\n");
    println!("1. Create my signing key (once) / إنشاء مفتاحي (مرة واحدة)");
    println!("2. Create a subscription key for a customer / إنشاء مفتاح اشتراك لزبون");
    println!("3. Show my public key again / عرض المفتاح العام");
    let result = match ask("\nChoose 1, 2 or 3 / اختر:").as_str() {
        "1" => keygen(&HashMap::from([("out".to_string(), key.clone())])),
        "2" => {
            let licensee = ask("Customer name (firm or lawyer) / اسم الزبون:");
            let edition = ask("Edition: solo or firm / النسخة (solo أو firm):").to_lowercase();
            let seats = if edition == "solo" { "1".to_string() } else { ask("Number of computers / عدد الحواسيب:") };
            let expires = ask("Valid until (YYYY-MM-DD, e.g. 2027-12-31) / صالح حتى:");
            let f = HashMap::from([
                ("key".to_string(), key.clone()),
                ("licensee".to_string(), licensee),
                ("edition".to_string(), edition),
                ("seats".to_string(), seats),
                ("expires".to_string(), expires),
            ]);
            println!("\nSend this line to the customer (Settings > Subscription > Activate):");
            println!("أرسل هذا السطر للزبون (الإعدادات > الاشتراك > تفعيل):\n");
            issue(&f)
        }
        "3" => load_key(&key).map(|k| {
            println!("\nPublic key / المفتاح العام:\n{}", hex::encode(k.verifying_key().to_bytes()));
        }),
        _ => Err("Nothing chosen.".to_string()),
    };
    if let Err(e) = &result {
        println!("\nError / خطأ: {e}");
    }
    ask("\nPress Enter to close / اضغط Enter للإغلاق");
    if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
