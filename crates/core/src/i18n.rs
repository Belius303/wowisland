//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum LangCode {
    #[default]
    En = 0,
    Fr = 1,
    Pl = 2,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(code: LangCode) {
    LANG.store(code as u8, Ordering::Relaxed);
}
pub fn lang() -> LangCode {
    match LANG.load(Ordering::Relaxed) {
        1 => LangCode::Fr,
        2 => LangCode::Pl,
        _ => LangCode::En,
    }
}
pub fn set_polish(on: bool) {
    set_lang(if on { LangCode::Pl } else { LangCode::En });
}
pub fn polish() -> bool {
    lang() == LangCode::Pl
}
pub fn french() -> bool {
    lang() == LangCode::Fr
}

fn pl_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}
fn fr_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("fr.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match lang() {
        LangCode::Fr => fr_table().get(en).copied().unwrap_or(en),
        LangCode::Pl => pl_table().get(en).copied().unwrap_or(en),
        LangCode::En => en,
    }
}
pub fn known(en: &str) -> bool {
    pl_table().contains_key(en) || fr_table().contains_key(en)
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
pub fn plural(n: u64, one: &'static str, many: &'static str, pl: [&str; 3]) -> String {
    let word = match lang() {
        LangCode::Pl => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        LangCode::Fr => {
            tr(if n <= 1 { one } else { many })
        }
        LangCode::En => {
            if n == 1 {
                one
            } else {
                many
            }
        }
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const SHORT_FR: [&str; 7] = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

pub fn weekday(w: usize) -> &'static str {
    match lang() {
        LangCode::Fr => DAYS_FR[w % 7],
        LangCode::Pl => DAYS_PL[w % 7],
        LangCode::En => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match lang() {
        LangCode::Fr => SHORT_FR[w % 7],
        LangCode::Pl => SHORT_PL[w % 7],
        LangCode::En => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match lang() {
        LangCode::Fr => MONTHS_FR[i],
        LangCode::Pl => MONTHS_PL_NOM[i],
        LangCode::En => MONTHS[i],
    }
}
/// `May`, `Sept` / `mai`, `sept.`: as short as it is on a calendar.
pub fn month_short(m: u8) -> String {
    if lang() == LangCode::Fr {
        // By custom, not by length: June and July would not be told apart otherwise.
        const FR: [&str; 12] = ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"];
        return FR[(m.clamp(1, 12) - 1) as usize].into();
    }
    let m = month(m);
    if m.chars().count() <= 4 {
        return m.into();
    }
    m.chars().take(3).collect()
}
/// Polish & French names of days are written lowercase, except at the start of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `jeudi 24 décembre` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match lang() {
        LangCode::Fr => format!("{} {} {}", weekday(d.weekday()), d.d, MONTHS_FR[i]),
        LangCode::Pl => format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i]),
        LangCode::En => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_lang(LangCode::Fr);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 26)), "samedi 26 décembre");
        assert_eq!(tr("Settings"), "Paramètres");
        assert_eq!(tr("Quit"), "Quitter");
        assert_eq!([4, 7, 12].map(month_short), ["avr", "juil", "déc"].map(String::from));
        assert_eq!(f(2), "2 fichiers");
        set_polish(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_polish(false);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
