//! Local time without a date library: what Windows says now against the clock in UTC.

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millisecond: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(out: *mut SystemTime);
    fn GetLocaleInfoEx(name: *const u16, kind: u32, out: *mut u16, len: i32) -> i32;
}

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

fn local_now() -> SystemTime {
    let mut t = SystemTime::default();
    // SAFETY: the pointer is to a SYSTEMTIME-shaped struct that lives through the call.
    unsafe { GetLocalTime(&mut t) };
    t
}

/// "2026-12-31 14.05", for file names.
pub fn stamp() -> String {
    let t = local_now();
    format!("{:04}-{:02}-{:02} {:02}.{:02}", t.year, t.month, t.day, t.hour, t.minute)
}

/// Days since 1970-01-01 of a calendar date.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// Year, month and day of a day number.
pub fn date(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// Today's day number (from 1970-01-01) and the minute of the day.
pub fn local_now_parts() -> (i64, u32) {
    let t = local_now();
    (days(t.year.into(), t.month.into(), t.day.into()), u32::from(t.hour) * 60 + u32::from(t.minute))
}

/// The local day number of a moment given in milliseconds since 1970 UTC.
pub fn local_day(ms: u64) -> i64 {
    (ms as i64 + offset(crate::model::now_ms())).div_euclid(DAY)
}

/// Whether Windows is set to show times as 18:00 rather than 6:00 pm.
pub fn uses_24_hours() -> bool {
    static SET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        const LOCALE_ITIME: u32 = 0x23;
        let mut out = [0u16; 4];
        // SAFETY: a null name means the user's locale; the length given is the buffer's.
        let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_ITIME, out.as_mut_ptr(), out.len() as i32) };
        n > 0 && out[0] == u16::from(b'1')
    })
}

pub fn greeting() -> &'static str {
    match local_now().hour {
        5..=11 => crate::lang::t("Good morning"),
        12..=16 => crate::lang::t("Good afternoon"),
        17..=21 => crate::lang::t("Good evening"),
        _ => crate::lang::t("Good night"),
    }
}

/// "just now", "5 min ago", "2 h ago", "yesterday", "Tue", "3 Dec", "3 Dec 2025".
pub fn relative(then: u64, now: u64) -> String {
    let offset = offset(now);
    describe(then as i64 + offset, now as i64 + offset)
}

/// Local time minus UTC, in milliseconds. `now` is this moment in UTC.
fn offset(now: u64) -> i64 {
    let t = local_now();
    let wall = days(t.year.into(), t.month.into(), t.day.into()) * DAY
        + i64::from(t.hour) * HOUR
        + i64::from(t.minute) * 60_000
        + i64::from(t.second) * 1000;
    // Time zones are whole quarter hours.
    let quarter = HOUR / 4;
    (wall - now as i64 + quarter / 2).div_euclid(quarter) * quarter
}

/// Both in local milliseconds.
fn describe(then: i64, now: i64) -> String {
    let tr=crate::lang::TR.get();
    let age = now - then;
    let (day, today) = (then.div_euclid(DAY), now.div_euclid(DAY));
    if age < 60_000 {
        if tr{"şimdi"}else{"just now"}.into()
    } else if age < HOUR {
        if tr{format!("{} dk önce",age/60_000)}else{format!("{} min ago", age / 60_000)}
    } else if day == today {
        if tr{format!("{} sa önce",age/HOUR)}else{format!("{} h ago", age / HOUR)}
    } else if today - day == 1 {
        if tr{"dün"}else{"yesterday"}.into()
    } else if today - day < 7 {
        // 1970-01-01 was a Thursday.
        (if tr{["Per","Cum","Cmt","Paz","Pzt","Sal","Çar"]}else{["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]})[day.rem_euclid(7) as usize].into()
    } else {
        let (year, month, d) = date(day);
        let month = (if tr{["Oca","Şub","Mar","Nis","May","Haz","Tem","Ağu","Eyl","Eki","Kas","Ara"]}else{["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]})[month as usize - 1];
        if year == date(today).0 { format!("{d} {month}") } else { format!("{d} {month} {year}") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_like_openink() {
        let now = days(2026, 12, 31) * DAY + 12 * HOUR;
        assert_eq!(describe(now - 10_000, now), "just now");
        assert_eq!(describe(now - 5 * 60_000, now), "5 min ago");
        assert_eq!(describe(now - 2 * HOUR, now), "2 h ago");
        assert_eq!(describe(now - 13 * HOUR, now), "yesterday");
        assert_eq!(describe(now - 2 * DAY, now), "Tue");
        assert_eq!(describe(days(2026, 12, 3) * DAY, now), "3 Dec");
        assert_eq!(describe(days(2025, 12, 3) * DAY, now), "3 Dec 2025");
    }
}
