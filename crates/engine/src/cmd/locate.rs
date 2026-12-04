//! A latitude and a longitude typed into the search box.
//!
//! Five writings read as one place: decimal degrees (`40.7128, -74.006`), degrees and minutes
//! (`113°23.5′E 23°30′N`), degrees, minutes and seconds (`113°23′11.5″E, 23°30′23.4″N`), with the
//! hemisphere before or after each number (`N23.5 E113.38`, `23.5N 113.38E`), and the same pair
//! read out of a URL query (`?lng=113.23&lat=23.3`) or a JSON object (`{"lat":23.3,"lng":113.23}`)
//! in either order.
//!
//! The text may hold more than one reading: two numbers that both fit a latitude
//! (`13.3, 23.5`) are a point read two ways, and both come back, neither recommended, so the box
//! can offer the choice. A hemisphere, or a number past 90°, settles it.
//!
//! This module is pure: standard library only, no map, no UI.

/// A point in degrees, longitude east and latitude north positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub lon: f64,
    pub lat: f64,
}

/// Which of the two numbers is which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    LonLat,
    LatLon,
}

impl Order {
    /// The line under the row, in the words the rest of the engine uses.
    pub fn note(self) -> &'static str {
        match self {
            Order::LonLat => "longitude, latitude",
            Order::LatLon => "latitude, longitude",
        }
    }
}

/// One reading of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub at: Position,
    /// Order the two numbers are read in.
    pub order: Order,
    /// The hemispheres said which was which, rather than the ranges.
    pub by_hemisphere: bool,
    /// The text reads one way only, so the box may go there without asking.
    pub recommended: bool,
}

/// The best reading: the recommended one, else the first. `None` when nothing reads.
pub fn best(text: &str) -> Option<Candidate> {
    let found = parse(text);
    found.iter().copied().find(|c| c.recommended).or_else(|| found.first().copied())
}

/// Every reading of `text`, in the order to show them.
pub fn parse(text: &str) -> Vec<Candidate> {
    let normalized = normalize(text);
    let t = normalized.trim();
    if t.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (left, right) in splits(t) {
        if let (Some(a), Some(b)) = (axis(&left), axis(&right)) {
            out.extend(pair(a, b));
        }
    }
    out.extend(named_pair(t));
    dedup(out)
}

// ---------------------------------------------------------------- normalization

/// The full-width marks and digits an input method types, as the ASCII ones. Everything else is
/// left as it is: the separators are read where they are needed.
fn normalize(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{FF10}'..='\u{FF19}' => char::from(b'0' + (c as u32 - 0xFF10) as u8),
            '\u{FF21}'..='\u{FF3A}' => char::from(b'A' + (c as u32 - 0xFF21) as u8),
            '\u{FF41}'..='\u{FF5A}' => char::from(b'a' + (c as u32 - 0xFF41) as u8),
            '\u{FF0E}' => '.',
            '\u{FF0D}' => '-',
            '\u{FF0B}' => '+',
            '\u{3000}' | '\u{00A0}' => ' ',
            c => c,
        })
        .collect()
}

// ---------------------------------------------------------------- splitting

/// The ways of cutting `text` into two axes. Usually one; two when a hemisphere letter between the
/// numbers may end the first axis (`113d20m30sE`) or start the second (`E113°`), and only a
/// reading that parses says which.
fn splits(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let parts: Vec<&str> = text.split([',', ';', '，', '；']).map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        out.push((parts[0].to_string(), parts[1].to_string()));
        return out;
    }
    // Where a number starts an axis: a number with a degree mark after it, spaces aside.
    let chars: Vec<char> = text.chars().collect();
    let mut starts = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        if !c.is_ascii_digit() {
            continue;
        }
        if i > 0 && (chars[i - 1].is_ascii_digit() || chars[i - 1] == '.') {
            continue; // inside a number
        }
        let mut j = i;
        while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
            j += 1;
        }
        let mut k = j;
        while k < chars.len() && chars[k].is_whitespace() {
            k += 1;
        }
        if k < chars.len() && is_degree(chars[k]) {
            starts.push(i);
        }
    }
    if starts.len() == 2 {
        // A sign belongs to the number it stands before, so it goes to the right-hand axis.
        let mut cut = starts[1];
        let mut sign = cut;
        while sign > 0 && chars[sign - 1].is_whitespace() {
            sign -= 1;
        }
        if sign > 0 && matches!(chars[sign - 1], '-' | '−' | '+') {
            cut = sign - 1;
        }
        out.push((take(&chars, 0, cut), take(&chars, cut, chars.len())));
        // A hemisphere letter just before the cut belongs to the axis it touches either way round.
        let mut m = cut;
        while m > 0 && chars[m - 1].is_whitespace() {
            m -= 1;
        }
        if m > 0 && is_hemisphere(chars[m - 1]) {
            let at = m - 1;
            out.push((take(&chars, 0, at), take(&chars, at, chars.len())));
        }
        return out;
    }
    // No marks either: a hemisphere on each axis says where the first ends and the second starts,
    // whether the letter is written before the numbers (`N 40.7 W 74`) or after them
    // (`40.7N 74.0W`), so the cut is taken at the second letter.
    let hemis: Vec<usize> = chars.iter().enumerate().filter(|(_, c)| is_hemisphere(**c)).map(|(i, _)| i).collect();
    if hemis.len() == 2 {
        // The second letter may start the second axis (`W 74`), end the first (`40.7N`), or the
        // second axis may open with a bare number after a letter that ends the first.
        for cut in [hemis[1], hemis[1] + 1, hemis[0] + 1] {
            out.push((take(&chars, 0, cut), take(&chars, cut, chars.len())));
        }
        return out;
    }
    // No marks and no separators: two bare numbers, spaces aside, are a pair.
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() == 2 {
        out.push((words[0].to_string(), words[1].to_string()));
    }
    out
}

fn take(chars: &[char], from: usize, to: usize) -> String {
    chars[from..to].iter().collect::<String>().trim().to_string()
}

fn is_degree(c: char) -> bool {
    matches!(c, '°' | 'º' | 'd' | 'D')
}

fn is_minute(c: char) -> bool {
    matches!(c, '\'' | '′' | '’' | '‘' | '＇' | 'm' | 'M')
}

fn is_second(c: char) -> bool {
    matches!(c, '"' | '″' | '”' | '“' | '＂' | 's' | 'S')
}

fn is_hemisphere(c: char) -> bool {
    matches!(c, 'N' | 'S' | 'E' | 'W' | 'n' | 's' | 'e' | 'w')
}

// ---------------------------------------------------------------- one axis

#[derive(Clone, Copy, Debug)]
struct Axis {
    /// Degrees, sign carried; minutes and seconds positive.
    degrees: f64,
    minutes: f64,
    seconds: f64,
    hemisphere: Option<char>,
}

impl Axis {
    fn value(self) -> f64 {
        let magnitude = self.degrees.abs() + self.minutes / 60.0 + self.seconds / 3600.0;
        let negative = self.degrees < 0.0 || matches!(self.hemisphere, Some('S') | Some('W'));
        round6(if negative { -magnitude } else { magnitude })
    }

    fn is_latitude(&self) -> bool {
        matches!(self.hemisphere, Some('N') | Some('S'))
    }

    fn is_longitude(&self) -> bool {
        matches!(self.hemisphere, Some('E') | Some('W'))
    }
}

/// Degrees, and maybe minutes and seconds, with a hemisphere before or after.
fn axis(chunk: &str) -> Option<Axis> {
    let c: Vec<char> = chunk.trim().chars().collect();
    let mut i = 0;
    skip(&c, &mut i);
    let mut hemisphere = None;
    if i < c.len() && is_hemisphere(c[i]) {
        hemisphere = Some(c[i].to_ascii_uppercase());
        i += 1;
    }
    skip(&c, &mut i);
    let (degrees, next) = number(&c, i)?;
    i = next;
    let mut minutes = 0.0;
    let mut seconds = 0.0;
    let mut has_seconds = false;
    skip(&c, &mut i);
    if i < c.len() && is_degree(c[i]) {
        i += 1;
        skip(&c, &mut i);
        if let Some((value, next)) = number(&c, i) {
            // Minutes follow whole degrees and seconds whole minutes.
            minutes = value;
            i = next;
            skip(&c, &mut i);
            if i < c.len() && is_minute(c[i]) {
                i += 1;
                skip(&c, &mut i);
            }
            if let Some((value, next)) = number(&c, i) {
                seconds = value;
                has_seconds = true;
                i = next;
                skip(&c, &mut i);
                if i < c.len() && is_second(c[i]) {
                    i += 1;
                }
            }
        }
    } else if hemisphere.is_some() || c[i..].iter().any(|c| is_hemisphere(*c)) {
        // Degrees, minutes and seconds written bare (`40 42 46 N`): the hemisphere is what tells
        // the three numbers apart from a pair and a height, so they are read only when one is
        // there. Without it `113 23 45` stays a text, not a place.
        let start = i;
        let mut bare: Vec<f64> = Vec::new();
        let mut probe = i;
        while bare.len() < 2 {
            skip(&c, &mut probe);
            match number(&c, probe) {
                Some((value, next)) => {
                    bare.push(value);
                    probe = next;
                }
                None => break,
            }
        }
        let mut after = probe;
        skip(&c, &mut after);
        if bare.is_empty() || !(after < c.len() && is_hemisphere(c[after])) {
            i = start;
        } else {
            minutes = bare[0];
            if let Some(sec) = bare.get(1) {
                seconds = *sec;
                has_seconds = true;
            }
            i = probe;
        }
    }
    skip(&c, &mut i);
    if i < c.len() && is_hemisphere(c[i]) {
        if hemisphere.is_some() {
            return None; // Two hemispheres on one axis: a reading to ask about, not to guess.
        }
        hemisphere = Some(c[i].to_ascii_uppercase());
        i += 1;
    }
    if !(0.0..60.0).contains(&minutes) || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    // A hemisphere and a minus sign say the same thing twice: `-40 N` reads as two places.
    if hemisphere.is_some() && degrees.is_sign_negative() {
        return None;
    }
    if has_seconds && minutes.fract() != 0.0 {
        return None;
    }
    let rest: String = c[i..].iter().collect();
    if !trailing_ok(&rest) {
        return None;
    }
    Some(Axis { degrees, minutes, seconds, hemisphere })
}

/// What may follow an axis: nothing, one number (a height, `45m`), a bracketed note
/// (`(WGS84)`), or words.
fn trailing_ok(rest: &str) -> bool {
    let r = rest.trim();
    if r.is_empty() {
        return true;
    }
    let bracketed =
        [('(', ')'), ('[', ']'), ('（', '）'), ('【', '】')].iter().any(|(open, close)| r.starts_with(*open) && r.ends_with(*close));
    if bracketed {
        return true;
    }
    if !r.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    // A single number with an optional unit, and nothing else.
    let c: Vec<char> = r.chars().collect();
    let mut i = 0;
    skip(&c, &mut i);
    let Some((_, next)) = number(&c, i) else { return false };
    i = next;
    skip(&c, &mut i);
    let unit: String = c[i..].iter().collect();
    let unit = unit.trim();
    if unit.is_empty() {
        return true;
    }
    matches!(unit.to_ascii_lowercase().as_str(), "m" | "米" | "ft" | "feet")
}

fn skip(c: &[char], i: &mut usize) {
    while *i < c.len() && (c[*i].is_whitespace() || c[*i] == ',') {
        *i += 1;
    }
}

/// A number at `from`, and where it ends.
fn number(c: &[char], from: usize) -> Option<(f64, usize)> {
    let mut i = from;
    skip(c, &mut i);
    let start = i;
    if i < c.len() && matches!(c[i], '-' | '−' | '+') {
        i += 1;
    }
    let digits_start = i;
    while i < c.len() && c[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    if i < c.len() && c[i] == '.' {
        let after = i + 1;
        let mut j = after;
        while j < c.len() && c[j].is_ascii_digit() {
            j += 1;
        }
        if j > after {
            i = j;
        }
    }
    let text: String = c[start..i].iter().collect();
    let value = text.replace('−', "-").parse::<f64>().ok()?;
    Some((value, i))
}

fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

// ---------------------------------------------------------------- the pair

/// Which number is which: a hemisphere says so, else the ranges do.
fn pair(a: Axis, b: Axis) -> Vec<Candidate> {
    let mut out = Vec::new();
    let (ha, hb) = (a.hemisphere, b.hemisphere);
    if ha.is_some() && hb.is_some() {
        // Two latitudes, or two longitudes, are not a place: `40N 50S` names none.
        let (lon, lat) = if a.is_longitude() && b.is_latitude() {
            (a.value(), b.value())
        } else if a.is_latitude() && b.is_longitude() {
            (b.value(), a.value())
        } else {
            return out;
        };
        if valid(lon, lat) {
            let order = if a.is_longitude() { Order::LonLat } else { Order::LatLon };
            out.push(Candidate { at: Position { lon, lat }, order, by_hemisphere: true, recommended: true });
        }
        return out;
    }
    // One hemisphere only: the other number takes the other slot.
    if ha.is_some() || hb.is_some() {
        let (lon, lat) = if a.is_longitude() || b.is_latitude() { (a.value(), b.value()) } else { (b.value(), a.value()) };
        if valid(lon, lat) {
            let order = if a.is_longitude() { Order::LonLat } else { Order::LatLon };
            out.push(Candidate { at: Position { lon, lat }, order, by_hemisphere: true, recommended: true });
        }
        return out;
    }
    by_range(a.value(), b.value())
}

/// Neither number says what it is: a number past 90° can only be a longitude; otherwise both
/// readings stand, neither recommended.
fn by_range(first: f64, second: f64) -> Vec<Candidate> {
    let (a, b) = (first.abs(), second.abs());
    let mut out = Vec::new();
    if a <= 90.0 && b > 90.0 && b <= 180.0 {
        if valid(second, first) {
            out.push(Candidate { at: Position { lon: second, lat: first }, order: Order::LatLon, by_hemisphere: false, recommended: true });
        }
    } else if b <= 90.0 && a > 90.0 && a <= 180.0 {
        if valid(first, second) {
            out.push(Candidate { at: Position { lon: first, lat: second }, order: Order::LonLat, by_hemisphere: false, recommended: true });
        }
    } else if a <= 90.0 && b <= 90.0 {
        // Both fit a latitude. Latitude first, as the box has always read a bare pair, then the
        // other way round; neither recommended, the row asks.
        if valid(second, first) {
            out.push(Candidate {
                at: Position { lon: second, lat: first },
                order: Order::LatLon,
                by_hemisphere: false,
                recommended: false,
            });
        }
        if valid(first, second) {
            out.push(Candidate {
                at: Position { lon: first, lat: second },
                order: Order::LonLat,
                by_hemisphere: false,
                recommended: false,
            });
        }
    }
    out
}

fn valid(lon: f64, lat: f64) -> bool {
    (-180.0..=180.0).contains(&lon) && (-90.0..=90.0).contains(&lat)
}

// ---------------------------------------------------------------- URL and JSON

/// `lng=113.23&lat=23.3`, `{"latitude":23.3,"longitude":113.23}`, `x: 113.23; y: 23.3` — whichever
/// order, whichever separators, as long as both keys are named.
fn named_pair(text: &str) -> Vec<Candidate> {
    let lon = named(text, &["lng", "lon", "longitude", "x"]);
    let lat = named(text, &["lat", "latitude", "y"]);
    match (lon, lat) {
        (Some(lon), Some(lat)) if valid(lon, lat) => {
            vec![Candidate { at: Position { lon, lat }, order: Order::LonLat, by_hemisphere: false, recommended: true }]
        }
        _ => Vec::new(),
    }
}

/// The number written after `keys`, as `key=1`, `key: 1` or `"key": 1`.
fn named(text: &str, keys: &[&str]) -> Option<f64> {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for key in keys {
        let mut from = 0;
        while let Some(at) = lower[from..].find(key) {
            let start = from + at;
            let end = start + key.len();
            from = start + 1;
            // A word on its own: `max` holds `x`, but not as a word.
            let before_ok = start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            let after_ok = end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
            if !before_ok || !after_ok {
                continue;
            }
            let mut i = end;
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if i < bytes.len() && matches!(bytes[i], b'"' | b'\'') {
                i += 1;
            }
            while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || !matches!(bytes[i], b'=' | b':') {
                continue;
            }
            i += 1;
            let rest: String = text[i..].to_string();
            let c: Vec<char> = rest.chars().collect();
            if let Some((value, _)) = number(&c, 0) {
                return Some(value);
            }
        }
    }
    None
}

// ---------------------------------------------------------------- output

/// One candidate per point: a text that reads both as decimal degrees and as degrees and minutes
/// comes back once.
fn dedup(found: Vec<Candidate>) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for c in found {
        if out.iter().any(|o| (o.at.lon - c.at.lon).abs() < 5e-7 && (o.at.lat - c.at.lat).abs() < 5e-7) {
            continue;
        }
        out.push(c);
    }
    // A recommended reading comes first: the box takes the first row unless it says otherwise.
    out.sort_by_key(|c| !c.recommended);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Option<(f64, f64)> {
        best(text).map(|c| (c.at.lon, c.at.lat))
    }

    fn all(text: &str) -> Vec<(f64, f64)> {
        parse(text).iter().map(|c| (c.at.lon, c.at.lat)).collect()
    }

    #[test]
    fn decimals_read_in_either_order() {
        assert_eq!(at("113.391667, 23.508611"), Some((113.391667, 23.508611)));
        assert_eq!(at("23.508611, 113.391667"), Some((113.391667, 23.508611)));
        assert_eq!(at("40.7 -74.0"), Some((-74.0, 40.7)));
        assert_eq!(at("-113.386527, -23.506511"), Some((-113.386527, -23.506511)));
        // A height, or a third column, is not read as a coordinate.
        assert_eq!(at("113.386527, 23.506511, 45"), Some((113.386527, 23.506511)));
    }

    #[test]
    fn degrees_minutes_and_seconds() {
        assert_eq!(at("113°23′30″E, 23°30′31″N"), Some((113.391667, 23.508611)));
        assert_eq!(at("113d20m30sE 23d30m31sN"), Some((113.341667, 23.508611)));
        assert_eq!(at("40°42'46\"N 74°0'21\"W"), Some((-74.005833, 40.712778)));
        assert_eq!(at("113°23′11.5″ 23°30′23.4″"), Some((113.386528, 23.5065)));
    }

    #[test]
    fn a_hemisphere_before_each_number() {
        // The letter between the axes may end the first or start the second: only one reads.
        assert_eq!(at("N23°30′23.4″ E113°23′11.5″"), Some((113.386528, 23.5065)));
        assert_eq!(at("N23°30′23.4″E113°23′11.5″"), Some((113.386528, 23.5065)));
        assert_eq!(at("E113°23′11.5″ N23°30′23.4″"), Some((113.386528, 23.5065)));
        assert_eq!(at("S23°30′23.4″ W113°23′11.5″"), Some((-113.386528, -23.5065)));
        // A hemisphere after each number still reads.
        assert_eq!(at("113°23′11.5″E 23°30′23.4″N"), Some((113.386528, 23.5065)));
        assert_eq!(at("113d20m30sE,23d30m31sN"), Some((113.341667, 23.508611)));
    }

    #[test]
    fn hemispheres_on_decimal_degrees() {
        assert_eq!(at("42.8689845164N, 132.517761198E"), Some((132.517761, 42.868985)));
        assert_eq!(at("N23.5, E113.38"), Some((113.38, 23.5)));
        assert_eq!(at("23.5N, 113.38E"), Some((113.38, 23.5)));
        assert_eq!(at("74.0 W, 40.7 N"), Some((-74.0, 40.7)));
    }

    #[test]
    fn minutes_and_seconds_stay_below_sixty() {
        assert_eq!(at("113°75′, 23°30′"), None);
        assert_eq!(at("113°23′11.5″E, 23°30′75″N"), None);
        assert_eq!(at("113°23.5′30″E, 23°30′23″N"), None);
        // A fractional minute with no seconds is fine.
        assert_eq!(at("113°23.5′E, 23°30′N"), Some((113.391667, 23.5)));
    }

    #[test]
    fn what_is_not_a_pair_is_not_read() {
        assert_eq!(at("113 23 45"), None);
        assert_eq!(at("200, 30"), None);
        assert_eq!(at("113°23′11.5″S, 23°30′23.4″W"), None);
        assert_eq!(at(""), None);
        assert_eq!(at("广州"), None);
        assert_eq!(at("38SMB4414084706"), None);
    }

    #[test]
    fn bare_numbers_read_when_a_hemisphere_tells_them_apart() {
        // Three numbers and a hemisphere: degrees, minutes and seconds with no marks.
        assert_eq!(at("40 42 46 N, 74 0 21 W"), Some((-74.005833, 40.712778)));
        assert_eq!(at("113 23 11.5 E, 23 30 23.4 N"), Some((113.386528, 23.5065)));
        // A hemisphere before the numbers splits the axes for us.
        assert_eq!(at("N 40.7 W 74"), Some((-74.0, 40.7)));
        assert_eq!(at("40.7N 74.0W"), Some((-74.0, 40.7)));
        assert_eq!(at("40.7 N 74.0 W"), Some((-74.0, 40.7)));
    }

    #[test]
    fn minutes_written_with_a_tick() {
        assert_eq!(at("40°42.767' -74°0.35'"), Some((-74.005833, 40.712783)));
        assert_eq!(at("51.5074,-0.1278"), Some((-0.1278, 51.5074)));
    }

    #[test]
    fn an_input_method_writes_in_full_width() {
        assert_eq!(at("１１３°２３′１１.５″，２３°３０′２３.４″"), Some((113.386528, 23.5065)));
        assert_eq!(at("１１３．３８６５２７，２３．５０６５１１"), Some((113.386527, 23.506511)));
        assert_eq!(at("Ｎ２３．５，Ｅ１１３．３８"), Some((113.38, 23.5)));
    }

    #[test]
    fn a_named_pair_in_either_order() {
        assert_eq!(at("lng=113.23&lat=23.30"), Some((113.23, 23.3)));
        assert_eq!(at("lat=23.5&lng=113.38"), Some((113.38, 23.5)));
        assert_eq!(at("{\"longitude\":113.23,\"latitude\":23.30}"), Some((113.23, 23.3)));
        assert_eq!(at("{\"lat\":23.5,\"lng\":113.38}"), Some((113.38, 23.5)));
        assert_eq!(at("x=113.38;y=23.5"), Some((113.38, 23.5)));
        assert_eq!(at("https://example.org/?lng=113.23&lat=23.30&z=12"), Some((113.23, 23.3)));
        // `max` holds an `x`, but not as a key.
        assert_eq!(at("max=5 mean=6"), None);
    }

    #[test]
    fn two_numbers_that_both_fit_a_latitude_read_both_ways() {
        let found = parse("13°23′11.50″,23°30′23.44″");
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].at.lon, found[0].at.lat), (23.506511, 13.386528));
        assert_eq!((found[1].at.lon, found[1].at.lat), (13.386528, 23.506511));
        assert!(found.iter().all(|c| !c.recommended));
        assert_eq!(found[0].order, Order::LatLon);
        assert_eq!(found[1].order, Order::LonLat);
    }

    #[test]
    fn a_hemisphere_or_a_range_settles_it() {
        assert_eq!(at("30, 120"), Some((120.0, 30.0)));
        assert_eq!(at("113, 23"), Some((113.0, 23.0)));
        assert_eq!(all("113, 23").len(), 1);
        assert_eq!(at("113°23′11.5″E,23°30′23.4″S"), Some((113.386528, -23.5065)));
    }

    #[test]
    fn a_trailing_height_is_not_read_as_an_axis() {
        assert_eq!(at("113°23′11.5″E 23°30′23.4″N 45m"), Some((113.386528, 23.5065)));
        assert_eq!(at("113°23′11.5″E, 23°30′23.4″N (WGS84)"), Some((113.386528, 23.5065)));
    }

    /// The searches `search.rs` reads today must still read the same place: the replacement may
    /// only add writings, never move a place or turn a reading into a text.
    #[test]
    fn the_searches_the_box_reads_today_still_read() {
        let round = |v: f64| (v * 1e4).round() / 1e4;
        let expect = |t: &str, lat: f64, lon: f64| {
            let c = best(t).unwrap_or_else(|| panic!("{t}: nothing"));
            assert_eq!((round(c.at.lat), round(c.at.lon)), (round(lat), round(lon)), "{t}");
        };
        expect("40.7, -74.0", 40.7, -74.0);
        expect("40.7 -74.0", 40.7, -74.0);
        expect("-122.4, 37.8", 37.8, -122.4);
        expect("40.7N 74.0W", 40.7, -74.0);
        expect("74.0 W, 40.7 N", 40.7, -74.0);
        expect("N 40.7 W 74", 40.7, -74.0);
        expect("40°42'46\"N 74°0'21\"W", 40.7128, -74.0058);
        expect("40°42.767' -74°0.35'", 40.7128, -74.0058);
        expect("40 42 46 N, 74 0 21 W", 40.7128, -74.0058);
        expect("51.5074,-0.1278", 51.5074, -0.1278);
        for t in [
            "Paris",
            "New York",
            "95, 200",
            "40.7",
            "40.7N 74W 3E",
            "1 2 3",
            "40N 50S",
            "",
            "12-5",
            "40° 61' N 74 W",
            "Seattle 47 -122",
            "-40 N, 74 W",
            "40 N, -74 E",
            "-0 N, 74 W",
            "-40 S, 74 W",
        ] {
            assert_eq!(best(t), None, "{t}");
        }
    }
}
