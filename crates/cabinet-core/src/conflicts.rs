//! M2: conflict-of-interest check.
//!
//! Every live contact is compared with each prospective party:
//! - the same identity number (CIN, passport, RC...) is always a hit;
//! - names are compared through a phonetic skeleton shared by Arabic and Latin
//!   script, so "محمد العلمي", "Mohamed El Alami" and "Mohammed Alami" meet. Small
//!   spelling differences are allowed (edit distance), word order does not matter.
//!
//! A hit becomes a *conflict* when the roles clash: the prospective client is, or was,
//! an adverse party in one of the firm's matters, or the prospective adverse party is
//! one of the firm's clients. Every other hit is shown for the lawyer to judge.
//!
//! The whole contact list is scanned on each check (no separate index to go stale).

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::normalize::normalize;

/// Score from which a name counts as a possible match (0..1).
pub const POSSIBLE: f64 = 0.6;
/// Score from which a name match is shown as strong.
pub const STRONG: f64 = 0.9;
const MAX_HITS_PER_PARTY: usize = 50;
const MAX_PARTIES: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Party {
    pub name: String,
    #[serde(default)]
    pub id_number: Option<String>,
    /// "client", "adverse" or "other".
    pub role: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MatterLink {
    pub matter_id: String,
    pub title: String,
    pub reference: Option<String>,
    pub status: String,
    /// The contact's role in that matter ("client", "adverse", ...).
    pub role: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Hit {
    pub contact_id: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub id_number: Option<String>,
    pub is_client: bool,
    /// 0..1; 1 for the same identity number or the same name.
    pub score: f64,
    /// "id", "name_exact" or "name_similar".
    pub reason: String,
    pub matters: Vec<MatterLink>,
    /// The roles clash (see the module comment).
    pub conflict: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PartyResult {
    pub party: Party,
    pub hits: Vec<Hit>,
}

fn invalid(field: &str, code: &'static str) -> Error {
    Error::Validation { field: field.into(), code }
}

/// Checks the parties entered by the user.
pub fn clean_parties(parties: &[Party]) -> Result<Vec<Party>> {
    let out: Vec<Party> = parties
        .iter()
        .map(|p| Party {
            name: p.name.trim().to_string(),
            id_number: p.id_number.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            role: p.role.clone(),
        })
        .filter(|p| !p.name.is_empty() || p.id_number.is_some())
        .collect();
    if out.is_empty() {
        return Err(invalid("parties", "required"));
    }
    if out.len() > MAX_PARTIES {
        return Err(invalid("parties", "too_long"));
    }
    for p in &out {
        if !["client", "adverse", "other"].contains(&p.role.as_str()) {
            return Err(invalid("role", "invalid"));
        }
        if p.name.chars().count() > 200 || p.id_number.as_ref().is_some_and(|s| s.chars().count() > 60) {
            return Err(invalid("parties", "too_long"));
        }
    }
    Ok(out)
}

struct Candidate {
    id: String,
    name_ar: Option<String>,
    name_latin: Option<String>,
    id_number: Option<String>,
    is_client: bool,
    organization: bool,
}

/// Runs the check against the live data.
pub fn search(conn: &Connection, parties: &[Party]) -> Result<Vec<PartyResult>> {
    let mut stmt = conn.prepare(
        "SELECT id, name_ar, name_latin, id_number, is_client, kind FROM contact WHERE deleted_at IS NULL",
    )?;
    let contacts: Vec<Candidate> = stmt
        .query_map([], |r| {
            Ok(Candidate {
                id: r.get(0)?,
                name_ar: r.get(1)?,
                name_latin: r.get(2)?,
                id_number: r.get(3)?,
                is_client: r.get::<_, i64>(4)? != 0,
                organization: r.get::<_, String>(5)? == "organization",
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // Skeletons of every contact name, computed once per check.
    let keyed: Vec<(Vec<String>, Vec<String>)> = contacts
        .iter()
        .map(|c| (c.name_ar.as_deref().map(skeleton).unwrap_or_default(), c.name_latin.as_deref().map(skeleton).unwrap_or_default()))
        .collect();

    let mut results = Vec::new();
    for party in parties {
        let q_norm = normalize(&party.name);
        let q_skel = skeleton(&party.name);
        let q_id = party.id_number.as_deref().map(id_key).filter(|k| k.len() >= 4);
        let mut hits = Vec::new();
        for (c, (sk_ar, sk_lat)) in contacts.iter().zip(&keyed) {
            let mut best: Option<(f64, &'static str)> = None;
            if let (Some(q), Some(cid)) = (&q_id, c.id_number.as_deref().map(id_key)) {
                if *q == cid {
                    best = Some((1.0, "id"));
                }
            }
            if best.is_none() && !q_norm.is_empty() {
                let exact = [&c.name_ar, &c.name_latin].iter().any(|n| n.as_deref().map(normalize).as_deref() == Some(q_norm.as_str()));
                if exact {
                    best = Some((1.0, "name_exact"));
                } else {
                    let score = |sk: &[String]| if c.organization { org_score(&q_skel, sk) } else { name_score(&q_skel, sk) };
                    let s = score(sk_ar).max(score(sk_lat));
                    if s >= POSSIBLE {
                        best = Some((s, "name_similar"));
                    }
                }
            }
            if let Some((score, reason)) = best {
                let matters = matters_of(conn, &c.id)?;
                let is_client = c.is_client || matters.iter().any(|m| m.role == "client");
                let adverse = matters.iter().any(|m| m.role == "adverse" || m.role == "adverse_counsel");
                let conflict = match party.role.as_str() {
                    "client" => adverse,
                    "adverse" => is_client,
                    _ => false,
                };
                hits.push(Hit {
                    contact_id: c.id.clone(),
                    name_ar: c.name_ar.clone(),
                    name_latin: c.name_latin.clone(),
                    id_number: c.id_number.clone(),
                    is_client,
                    score: (score * 100.0).round() / 100.0,
                    reason: reason.to_string(),
                    matters,
                    conflict,
                });
            }
        }
        hits.sort_by(|a, b| b.conflict.cmp(&a.conflict).then(b.score.total_cmp(&a.score)));
        hits.truncate(MAX_HITS_PER_PARTY);
        results.push(PartyResult { party: party.clone(), hits });
    }
    Ok(results)
}

fn matters_of(conn: &Connection, contact_id: &str) -> Result<Vec<MatterLink>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.title, m.reference, m.status, 'client' FROM matter m
          WHERE m.client_id = ?1 AND m.deleted_at IS NULL
         UNION
         SELECT m.id, m.title, m.reference, m.status, p.role FROM matter_party p JOIN matter m ON m.id = p.matter_id
          WHERE p.contact_id = ?1 AND p.deleted_at IS NULL AND m.deleted_at IS NULL
         ORDER BY 2",
    )?;
    let rows = stmt.query_map([contact_id], |r| {
        Ok(MatterLink { matter_id: r.get(0)?, title: r.get(1)?, reference: r.get(2)?, status: r.get(3)?, role: r.get(4)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Identity numbers compared without spaces, dashes or case: "ab 123-456" = "AB123456".
fn id_key(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

/// Phonetic skeleton of each word of a name, the same for Arabic and Latin spellings:
/// consonants only, sounds that are written differently in the two scripts folded
/// together, doubled letters collapsed, the article (ال / el / al) dropped.
pub fn skeleton(name: &str) -> Vec<String> {
    normalize(name)
        .split(|c: char| c.is_whitespace() || c == '-' || c == '\'' || c == '’' || c == '.' || c == ',')
        .filter(|w| !w.is_empty())
        .filter(|w| !matches!(*w, "el" | "al" | "l" | "d"))
        .filter(|w| !LEGAL_FORMS.contains(w))
        .map(word_skeleton)
        .filter(|w| !w.is_empty())
        .collect()
}

/// Words naming a company's legal form, not the company: ignored when comparing.
const LEGAL_FORMS: &[&str] = &[
    "societe", "ste", "sarl", "sarlau", "sa", "sas", "snc", "group", "groupe", "company", "ltd", "inc",
    "شركه", "مؤسسه", "مجموعه", "ش.م.م",
];

fn word_skeleton(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let arabic = chars.iter().any(|c| ('\u{0600}'..='\u{06FF}').contains(c));
    let mut out: Vec<char> = Vec::new();
    if arabic {
        let start = if chars.len() > 3 && chars[0] == 'ا' && chars[1] == 'ل' { 2 } else { 0 };
        for &c in &chars[start..] {
            let m = match c {
                'ب' | 'پ' => 'b',
                'ت' | 'ط' | 'ث' => 't',
                'ج' => 'j',
                'ح' | 'ه' => 'h',
                'خ' | 'ق' | 'ك' => 'k',
                'د' | 'ض' | 'ذ' => 'd',
                'ر' => 'r',
                'ز' | 'ظ' => 'z',
                'س' | 'ص' => 's',
                'ش' => 'x',
                'غ' | 'گ' | 'ڭ' => 'g',
                'ف' | 'ڤ' => 'f',
                'ل' => 'l',
                'م' => 'm',
                'ن' => 'n',
                _ => continue, // ا و ي ع ء and anything else: vowels or not written in Latin
            };
            out.push(m);
        }
    } else {
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            let next = chars.get(i + 1).copied();
            let (m, used) = match (c, next) {
                ('s' | 'c', Some('h')) => (Some('x'), 2),
                ('k', Some('h')) => (Some('k'), 2),
                ('g', Some('h')) => (Some('g'), 2),
                ('t', Some('h')) => (Some('t'), 2),
                ('d', Some('h')) => (Some('d'), 2),
                ('p', Some('h')) => (Some('f'), 2),
                ('d', Some('j')) => (Some('j'), 2),
                ('c', Some('e' | 'i' | 'y')) => (Some('s'), 1),
                ('c' | 'q' | 'k', _) => (Some('k'), 1),
                ('x', _) => {
                    out.push('k');
                    (Some('s'), 1)
                }
                ('p', _) => (Some('b'), 1),
                ('v', _) => (Some('f'), 1),
                ('a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'w', _) => (None, 1),
                (c, _) if c.is_ascii_lowercase() => (Some(c), 1),
                _ => (None, 1),
            };
            if let Some(m) = m {
                out.push(m);
            }
            i += used;
        }
    }
    out.dedup();
    // A final h is mostly silent (ة, "Fatimah", "Abdellah").
    if out.len() > 1 && out.last() == Some(&'h') {
        out.pop();
    }
    out.into_iter().collect()
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let len = a.len().max(b.len());
    if len == 0 {
        return 0.0;
    }
    1.0 - levenshtein(&a, &b) as f64 / len as f64
}

/// How alike two names are (0..1), from their skeletons.
pub fn name_score(q: &[String], c: &[String]) -> f64 {
    if q.is_empty() || c.is_empty() {
        return 0.0;
    }
    // Word by word, in any order: each word pairs with its most similar unused word.
    let mut used = vec![false; c.len()];
    let mut matched = 0.0;
    for w in q {
        let best = c.iter().enumerate().filter(|(i, _)| !used[*i])
            .map(|(i, cw)| (i, word_similarity(w, cw)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, s)) = best {
            if s > 0.0 {
                used[i] = true;
                matched += s;
            }
        }
    }
    let by_word = matched / q.len().max(c.len()) as f64;
    // The whole name at once, which catches words written together or apart
    // ("Abdellah" / "عبد الله"). Only a near-identical whole counts: names sharing a
    // common first name are otherwise too alike.
    let joined = |w: &[String]| {
        let mut v: Vec<char> = w.concat().chars().collect();
        v.dedup();
        v.into_iter().collect::<String>()
    };
    let (jq, jc) = (joined(q), joined(c));
    let whole = if jq.chars().count() >= 3 && jc.chars().count() >= 3 { similarity(&jq, &jc) } else { 0.0 };
    if whole >= STRONG { by_word.max(whole) } else { by_word }
}

/// Company names: also a hit when every word searched for is in the name, so "Atlas"
/// finds "Atlas Immobilier". (Not for people: "Mohamed" would find every Mohamed.)
pub fn org_score(q: &[String], c: &[String]) -> f64 {
    let full = name_score(q, c);
    if q.is_empty() || q.iter().all(|w| w.chars().count() < 3) {
        return full;
    }
    let contained = q.iter().all(|w| c.iter().any(|cw| word_similarity(w, cw) >= STRONG));
    if contained { full.max(0.75) } else { full }
}

fn word_similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    // Very short words must be identical; longer ones may differ a little.
    if a.chars().count() <= 2 || b.chars().count() <= 2 {
        return 0.0;
    }
    let s = similarity(a, b);
    if s >= 0.75 { s } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(a: &str, b: &str) -> f64 {
        name_score(&skeleton(a), &skeleton(b))
    }

    #[test]
    fn same_name_in_both_scripts() {
        assert!(score("محمد العلمي", "Mohamed El Alami") >= STRONG, "{}", score("محمد العلمي", "Mohamed El Alami"));
        assert!(score("Mohammed Alami", "محمد العلمي") >= STRONG);
        assert!(score("فاطمة الزهراء بناني", "Fatima Zahra Bennani") >= STRONG);
        assert!(score("عبد الله الشرقاوي", "Abdellah Cherkaoui") >= STRONG);
        assert!(score("Youssef Naciri", "يوسف الناصري") >= STRONG);
        assert!(score("خديجة", "Khadija") >= STRONG);
    }

    #[test]
    fn order_and_spelling_variants() {
        assert!(score("Alami Mohamed", "Mohamed Alami") >= STRONG);
        assert!(score("Mohamed Alamy", "Mouhamad Alami") >= STRONG);
        assert!(score("Mohamed Alami", "Mohamed Alami Idrissi") >= POSSIBLE);
    }

    #[test]
    fn different_people_do_not_match() {
        assert!(score("Mohamed Alami", "Mohamed Amrani") < POSSIBLE, "{}", score("Mohamed Alami", "Mohamed Amrani"));
        assert!(score("Mohamed Alami", "Mohamed Bennani") < POSSIBLE);
        assert!(score("محمد", "محمد العلمي") < POSSIBLE);
        assert!(score("Ali", "Said") < POSSIBLE);
    }

    #[test]
    fn companies_match_on_part_of_their_name() {
        let org = |a: &str, b: &str| org_score(&skeleton(a), &skeleton(b));
        assert!(org("Atlas", "Société Atlas Immobilier") >= POSSIBLE);
        assert!(org("أطلس", "Société Atlas Immobilier") >= POSSIBLE);
        assert!(org("Atlas Immobilier SARL", "Ste ATLAS IMMOBILIER") >= STRONG);
        assert!(org("Atlantic", "Société Atlas Immobilier") < POSSIBLE);
        // People keep the strict rule.
        assert!(score("Alami", "Mohamed Alami") < POSSIBLE);
    }

    #[test]
    fn identity_numbers_ignore_layout() {
        assert_eq!(id_key(" ab 123-456 "), "AB123456");
    }
}
