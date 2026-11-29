# ADR-0007: Mizan — a product for any law firm

- Status: Accepted (2026-11-29)

## Context
The system started for one firm (Abache & Sadik). The owner now sells it to other
lawyers in Morocco, as a yearly subscription, to solo lawyers and to firms.

## Decisions

### Name and branding
- Product name **Mizan / ميزان**. Abache & Sadik is the first customer.
- Nothing firm-specific is built into the app. At setup each firm enters its own name;
  its logo can be added in Settings. The firm's name and logo appear inside the app;
  the login screen shows Mizan, because the firm's details live in the encrypted
  database and are only readable after unlock.
- Installations made before the rename keep their data: on first start the app moves
  the old data folder to the new one.

### Editions
One installer, three setup choices:
| Choice | For | Sync |
|---|---|---|
| Solo | One lawyer, one computer | None (backups only) |
| Office server | One computer per firm | Serves the firm's other computers (M9) |
| Join a firm | Every other computer in the firm | Pairs with the office server (M9) |

### Licence (offline)
- A licence is a small signed document: licence id, licensee (firm name), number of
  seats (computers), edition, issue date, **expiry date**. Signed with **Ed25519**; the
  app embeds only the public key and verifies the signature offline. No activation
  server, no internet needed.
- The vendor issues licences with `tools/mizan-license`, using a private key kept off
  the repository (never committed; kept by the vendor on their own computer and in a
  backup).
- **Trial:** 30 days of full use from setup, no key needed.
- **Expired or missing licence after the trial: read-only.** The lawyer keeps full
  access to every client file and can export, but cannot add or change records until
  the licence is renewed. Locking lawyers out of their clients' files would harm their
  clients; read-only does not.
- Clock tampering: the app remembers the latest time it has seen (the hybrid logical
  clock) and treats a clock set far back as expired.
- Seats are counted by the office server once sync exists (M9): it refuses to pair
  more computers than the licence allows. A solo licence has one seat.

### Updates
Signed automatic updates through the Tauri updater (free, Ed25519-signed update
packages). Hosting: a public download location (a public releases repository or the
vendor's Cloudflare storage), decided before the first sale. Updates never touch data
except through migrations, which are tested before each release.

### Code signing
A Windows code-signing certificate (~100–300 USD a year) removes the "unknown
publisher" warning. Recommended before selling; the build already supports adding it.

### Data protection
Customer data never leaves the customer's computers; the vendor never receives or
processes client data. This keeps the vendor outside the processing for law 09-08 and is
a selling point. Each firm remains the data controller for its own clients.
