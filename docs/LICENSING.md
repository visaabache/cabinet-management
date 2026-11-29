# Issuing Mizan licences (vendor only)

**Day to day:** double-click `mizan-license.exe` (kept in a private folder such as
`C:\MizanVendor`, never inside a zip). Its menu creates subscriptions for new customers,
renews them (one year after the current end, or after today if it lapsed), lists every
customer with the days left and those to renew within 30 days, and shows a customer's
code again. Everything issued is recorded in `mizan-customers.csv` next to the program
(opens in Excel). Back up that folder: it holds the signing key and the register.

The vendor does not need Mizan installed to sell it; a copy on the vendor's PC is only
for demonstrations.

The command-line use below still works.

Mizan checks licences offline. A licence is signed with **your private key**; every copy
of the app holds only the matching **public key**. Whoever has the private key can create
licences, so it never goes into this repository, an email or a chat.

## 1. Create your key (once)

Download `mizan-license.exe` from the latest successful CI run on GitHub (Actions → CI →
artifact **mizan-license-tool-windows**), unzip it into a private folder, open a
Command Prompt there and run:

```
mizan-license keygen --out mizan-vendor.key
```

(With Rust installed you can instead run `cargo run -p mizan-license --release --` followed
by the same arguments, from a checkout of this repository.)

- `mizan-vendor.key` is your secret. Copy it to two safe places (e.g. an encrypted USB
  stick in a drawer and a password manager). If it is lost you cannot renew customers'
  licences without shipping a new app version; if it leaks, anyone can make licences.
- The command prints a **public key** (64 hex characters). That one is safe to share.

## 2. Put the public key in the app

In `crates/cabinet-core/src/license.rs` set:

```rust
pub const VENDOR_PUBLIC_KEY: Option<&str> = Some("<the 64 hex characters>");
```

Until this is set, installations run on the 30-day trial and refuse every licence key
(message: "this version does not accept keys yet").

## 3. Issue a licence for a customer

```
mizan-license issue --key mizan-vendor.key \
  --licensee "Cabinet X" --seats 4 --edition firm --expires 2027-12-31
```

- `--edition solo` needs `--seats 1`; `firm` takes the number of computers.
- `--expires` is the last valid day. For a yearly subscription: today plus one year.
- The command prints a line starting with `MIZAN-1.`. Send that line to the customer; they
  paste it in **Settings → Subscription → Activate**.

To check a key a customer sends back:

```
mizan-license verify --public <public key> MIZAN-1....
```

## What the customer sees

| Situation | Effect |
|---|---|
| First 30 days after setup | Trial, full use; banner in the last 7 days |
| Valid licence | Full use until the expiry date |
| Up to 14 days after expiry | Full use, warning banner on every page |
| Later, or no licence after the trial | Read-only: everything stays readable, nothing can be changed |
| Computer clock set back more than 2 days | Read-only until the clock is corrected |

Renewing is just a new key with a later expiry; it works while the app is read-only.
