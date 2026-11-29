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

mod register;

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

/// Checks the inputs and signs a licence, then verifies it against the matching public
/// key before it is handed out.
fn make_licence(key: &SigningKey, licensee: &str, edition: &str, seats: &str, expires: &str, id: Option<String>) -> Result<(License, String), String> {
    let licensee = licensee.trim();
    if licensee.is_empty() {
        return Err("the customer's name is required".into());
    }
    if edition != "solo" && edition != "firm" {
        return Err("edition must be solo or firm".into());
    }
    let seats: u32 = seats.trim().parse().map_err(|_| "the number of computers must be a number")?;
    if seats == 0 || (edition == "solo" && seats != 1) || seats > 500 {
        return Err("a solo licence has exactly 1 computer; a firm licence 1 to 500".into());
    }
    let expires = expires.trim().to_string();
    if license::day_number(&expires).is_none() {
        return Err("the end date must look like 2027-12-31".into());
    }
    let issued = today();
    if expires < issued {
        return Err("the end date is in the past".into());
    }
    let lic = License {
        id: id.unwrap_or_else(|| format!("MZ-{}", &uuid::Uuid::now_v7().simple().to_string()[..12].to_uppercase())),
        licensee: licensee.to_string(),
        seats,
        edition: edition.to_string(),
        issued,
        expires,
    };
    let text = license::sign(&lic, key);
    license::verify(&text, &hex::encode(key.verifying_key().to_bytes())).map_err(|e| e.to_string())?;
    Ok((lic, text))
}

fn issue(f: &HashMap<String, String>) -> Result<(), String> {
    let key = load_key(need(f, "key")?)?;
    let (lic, text) = make_licence(&key, need(f, "licensee")?, need(f, "edition")?, need(f, "seats")?, need(f, "expires")?, f.get("id").cloned())?;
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

/// The vendor's subscription manager, shown when the program is opened by
/// double-click. The signing key and the customer register live next to the program.
fn interactive() -> ExitCode {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    let key_path = dir.join("mizan-vendor.key").to_string_lossy().to_string();
    let reg_path = dir.join("mizan-customers.csv");
    println!("=== Mizan — subscription manager / إدارة الاشتراكات ===");
    let where_ = dir.to_string_lossy().to_lowercase();
    if where_.contains("\\temp\\") || where_.contains("rar$") {
        println!("\nWARNING: this program is running from a temporary folder (inside a zip?).");
        println!("Extract it to a folder such as C:\\MizanVendor first, or your key and customer list will be lost.");
    }
    loop {
        let has_key = std::path::Path::new(&key_path).exists();
        println!();
        if has_key {
            println!("1. New customer subscription / اشتراك جديد");
            println!("2. Renew a subscription / تجديد اشتراك");
            println!("3. List customers / لائحة الزبناء");
            println!("4. Show a customer's code again / إظهار مفتاح زبون");
            println!("5. Show my public key / المفتاح العام");
        } else {
            println!("0. Create my signing key (once) / إنشاء مفتاحي (مرة واحدة)");
        }
        println!("Q. Quit / خروج");
        let choice = ask("\nChoose / اختر:").to_lowercase();
        let result = match (choice.as_str(), has_key) {
            ("0", false) => keygen(&HashMap::from([("out".to_string(), key_path.clone())])),
            ("1", true) => new_subscription(&key_path, &reg_path),
            ("2", true) => renew(&key_path, &reg_path),
            ("3", true) => list(&reg_path).map(|_| ()),
            ("4", true) => show_code(&reg_path),
            ("5", true) => load_key(&key_path).map(|k| println!("\n{}", hex::encode(k.verifying_key().to_bytes()))),
            ("q", _) | ("", _) => return ExitCode::SUCCESS,
            _ => Err("Not a choice in the menu.".into()),
        };
        if let Err(e) = result {
            println!("\nError / خطأ: {e}");
        }
        ask("\nPress Enter to continue / اضغط Enter للمتابعة");
    }
}

fn print_code(lic: &License, text: &str) {
    println!("\n{} — {} computer(s), {} — valid until {}", lic.licensee, lic.seats, lic.edition, lic.expires);
    println!("Send this code to the customer (Settings > Subscription > Activate):");
    println!("أرسل هذا المفتاح للزبون (الإعدادات > الاشتراك > تفعيل):\n");
    println!("{text}");
}

fn record(reg_path: &std::path::Path, lic: &License, text: &str, contact: &str) -> Result<(), String> {
    let mut rows = register::load(reg_path)?;
    rows.push(register::Row {
        id: lic.id.clone(), licensee: lic.licensee.clone(), edition: lic.edition.clone(), seats: lic.seats,
        issued: lic.issued.clone(), expires: lic.expires.clone(), contact: contact.to_string(), licence: text.to_string(),
    });
    register::save(reg_path, &rows)?;
    println!("\nSaved in {} (opens in Excel).", reg_path.display());
    Ok(())
}

fn new_subscription(key_path: &str, reg_path: &std::path::Path) -> Result<(), String> {
    let key = load_key(key_path)?;
    let licensee = ask("Customer name (firm or lawyer) / اسم الزبون:");
    if register::current(&register::load(reg_path)?).iter().any(|r| r.licensee.trim().eq_ignore_ascii_case(licensee.trim())) {
        println!("This customer already exists: use 2 (Renew) to extend or change their subscription.");
        return Ok(());
    }
    let contact = ask("Phone or e-mail (optional) / الهاتف أو البريد:");
    let edition = ask("Edition: solo or firm / النسخة (solo أو firm):").to_lowercase();
    let seats = if edition == "solo" { "1".to_string() } else { ask("Number of computers / عدد الحواسيب:") };
    let default_end = register::plus_one_year(&today()).unwrap_or_default();
    let end = ask(&format!("Valid until (Enter = {default_end}) / صالح حتى:"));
    let end = if end.is_empty() { default_end } else { end };
    let (lic, text) = make_licence(&key, &licensee, &edition, &seats, &end, None)?;
    record(reg_path, &lic, &text, &contact)?;
    print_code(&lic, &text);
    Ok(())
}

/// Prints the customers with their status; returns them in the order shown.
fn list(reg_path: &std::path::Path) -> Result<Vec<register::Row>, String> {
    let cur = register::current(&register::load(reg_path)?);
    if cur.is_empty() {
        println!("\nNo customers yet. / لا يوجد زبناء بعد.");
        return Ok(cur);
    }
    let today = license::day_number(&today()).unwrap_or(0);
    println!("\n  #  {:<34} {:>4}  {:<5} {:<10}  status", "customer", "PCs", "type", "until");
    for (i, r) in cur.iter().enumerate() {
        let left = license::day_number(&r.expires).unwrap_or(0) - today;
        let status = if left < 0 {
            format!("EXPIRED {} days ago / منتهي", -left)
        } else if left <= 30 {
            format!("RENEW SOON: {left} days left / يجدد قريباً")
        } else {
            format!("active, {left} days / ساري")
        };
        let name: String = r.licensee.chars().take(34).collect();
        println!("{:>3}  {:<34} {:>4}  {:<5} {:<10}  {status}", i + 1, name, r.seats, r.edition, r.expires);
    }
    let soon = cur.iter().filter(|r| license::day_number(&r.expires).unwrap_or(0) - today <= 30).count();
    println!("\n{} customer(s); {} to renew or expired.", cur.len(), soon);
    Ok(cur)
}

fn pick(reg_path: &std::path::Path) -> Result<Option<register::Row>, String> {
    let cur = list(reg_path)?;
    if cur.is_empty() {
        return Ok(None);
    }
    let n: usize = ask("\nCustomer number / رقم الزبون:").parse().map_err(|_| "type the number shown in the list")?;
    cur.get(n.wrapping_sub(1)).cloned().map(Some).ok_or_else(|| "no customer with that number".to_string())
}

fn renew(key_path: &str, reg_path: &std::path::Path) -> Result<(), String> {
    let key = load_key(key_path)?;
    let Some(old) = pick(reg_path)? else { return Ok(()) };
    let default_end = register::renewal_end(&old.expires, &today()).ok_or("bad date in the register")?;
    let end = ask(&format!("New end date (Enter = {default_end}) / تاريخ الانتهاء الجديد:"));
    let end = if end.is_empty() { default_end } else { end };
    let seats = ask(&format!("Number of computers (Enter = {}) / عدد الحواسيب:", old.seats));
    let seats = if seats.is_empty() { old.seats.to_string() } else { seats };
    let (lic, text) = make_licence(&key, &old.licensee, &old.edition, &seats, &end, None)?;
    record(reg_path, &lic, &text, &old.contact)?;
    print_code(&lic, &text);
    Ok(())
}

fn show_code(reg_path: &std::path::Path) -> Result<(), String> {
    let Some(r) = pick(reg_path)? else { return Ok(()) };
    println!("\n{} — valid until {}{}", r.licensee, r.expires, if r.contact.is_empty() { String::new() } else { format!(" — {}", r.contact) });
    println!("\n{}", r.licence);
    Ok(())
}
