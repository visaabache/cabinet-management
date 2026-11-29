# ADR-0008: Sealed messages instead of HTTPS on the office network

- Status: Accepted (replaces the HTTPS-with-pinned-certificate part of the ADR-0002
  amendment; everything else in that amendment stands)
- Date: 2026-11-29

## Context
The ADR-0002 amendment planned HTTPS on the office network with a certificate the
office computer generates and every computer pins at pairing. That means generating
and storing a certificate, pinning it in a custom TLS verifier, renewing it, and two
more large dependencies (rustls, rcgen) for a 4-computer office.

## Decision
Plain HTTP carries sealed messages:
- Pairing: the office computer issues a one-time code (valid 24 h) holding the server
  id, the addresses to try, the port, a token and a random 256-bit key. The joining
  computer sends its id sealed with that key; from then on the key is that computer's
  key. A code works for one computer only; seats from the licence cap how many.
- Every request and answer is AES-256-GCM sealed with the computer's key. The
  additional data binds the message to its kind (pair, push, pull), the computer and,
  for answers, the request id, so messages cannot be moved, replayed elsewhere or
  answered with another answer.
- Requests carry a time and a random id; older than 5 minutes or seen before means
  refused (replay).
- The server database is SQLCipher-encrypted with a key kept inside the office
  computer's own encrypted database; computer keys live only in encrypted databases.

## Consequences
- Same protections that matter here as pinned TLS: confidentiality, integrity,
  authentication of each computer and of the server's answers, replay refusal.
- Not hidden on the network: that Mizan traffic exists, its size and timing, the
  computer id in each request, the URL path. No forward secrecy: anyone who later
  obtains a computer's key and has recorded traffic can read that computer's past
  messages. Acceptable for an office network; revisit for any use over the internet.
- The office computer's firewall must allow the app on the private network (Windows
  asks the first time server mode starts).
- Revoking a computer on the server stops it at once; its key is useless afterwards.
