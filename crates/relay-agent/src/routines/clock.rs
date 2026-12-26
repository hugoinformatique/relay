//! Prochain passage d'une tâche : un calcul sur l'heure qu'il est, sans horloge ni attente.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};
use relay_protocol::routines::{Rhythm, Weekday};

const WEEK: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// `HH:MM`, sur 24 heures.
#[must_use]
pub fn time(text: &str) -> Option<Time> {
    let (hour, minute) = text.split_once(':')?;
    let number = |part: &str| {
        let written = part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit());
        part.parse::<i8>().ok().filter(|_| written)
    };
    Time::new(number(hour)?, number(minute)?, 0, 0).ok()
}

/// Premier passage strictement après `after_ms`. `None` s'il n'y en a plus, ou si le rythme ne se
/// lit pas.
#[must_use]
pub fn next_after(rhythm: &Rhythm, zone: &TimeZone, after_ms: i64) -> Option<i64> {
    let today = Timestamp::from_millisecond(after_ms).ok()?.to_zoned_datetime(zone.clone()).date();
    // La veille comprise : un changement d'heure peut repousser son passage à aujourd'hui.
    let days = std::iter::successors(today.yesterday().ok(), |date| date.tomorrow().ok());
    let later = |at: &str, wanted: &dyn Fn(Date) -> bool, span: usize| {
        let at = time(at)?;
        let mut matching = days.clone().take(span).filter(|date| wanted(*date));
        matching.find_map(|date| instant(zone, date, at).filter(|found| *found > after_ms))
    };
    match rhythm {
        Rhythm::Once { at_ms } => Some(*at_ms).filter(|at| *at > after_ms),
        Rhythm::Weekly { days: chosen, at } => {
            let wanted = |date: Date| {
                let day = usize::try_from(date.weekday().to_monday_zero_offset()).unwrap_or(0);
                chosen.contains(&WEEK[day])
            };
            later(at, &wanted, 10)
        }
        Rhythm::Monthly { day, at } => {
            let day = i8::try_from(*day).ok().filter(|day| (1..=31).contains(day))?;
            // Un mois plus court passe son dernier jour.
            later(at, &|date: Date| date.day() == day.min(date.days_in_month()), 70)
        }
    }
}

/// Heure du mur dans ce fuseau. Celle que le changement d'heure saute passe juste après le saut ;
/// celle qu'il répète passe la première fois.
fn instant(zone: &TimeZone, date: Date, time: Time) -> Option<i64> {
    let found = zone.to_ambiguous_timestamp(date.to_datetime(time));
    let gap = matches!(found.offset(), AmbiguousOffset::Gap { .. });
    let earlier = found.earlier().ok()?;
    let at = if gap { zone.following(earlier).next()?.timestamp() } else { earlier };
    Some(at.as_millisecond())
}
