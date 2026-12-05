//! A projection definition form's model: the Global Mapper way of naming a projection and
//! filling in its parameters, turned into the PROJ string RustGIS reads.
//!
//! The form never invents a projection: every method here is one `terrio-crs` computes natively
//! (see `crates/map/src/projection.rs`, `Projector::new`), and every parameter is one PROJ's own
//! `+proj=` form takes. What the form adds is the step PROJ makes you type: `+lon_0=` is a number
//! in a box, not a key in a string.
//!
//! Where this sits:
//! * `Crs::parse` (data, `crates/data/src/raster/crs.rs:529`) already takes a `+proj=` string, so
//!   nothing is needed for layers.
//! * The map (`Projection::from_code`, `crates/map/src/projection.rs:70`) refuses one today
//!   (`projection.rs:229`); the guide's step 1 lifts that for a built string.
//!
//! Drop this file in as `crates/map/src/proj_form.rs` and add `pub mod proj_form;` to
//! `crates/map/src/lib.rs`.

use std::fmt::Write as _;

/// A projection method the form offers, with the parameters it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Gauss-Krüger / Transverse Mercator (`+proj=tmerc`): the Chinese GK, `k = 1`.
    GaussKruger,
    /// Universal Transverse Mercator (`+proj=utm`): `k = 0.9996`, zone numbered.
    Utm,
    LambertConformal,
    Albers,
    Mercator,
    /// Plate Carrée (`+proj=eqc`), for a quick world frame.
    EquidistantCylindrical,
}

/// One parameter a method takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    Lon0,
    Lat0,
    K0,
    X0,
    Y0,
    Zone,
    Lat1,
    Lat2,
    LatTs,
}

/// What the datum box offers: the ellipsoid, and the shift to WGS 84 where one is standard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datum {
    /// CGCS2000: GRS 80, no shift to WGS 84 in EPSG.
    Cgcs2000,
    Wgs84,
    /// Pulkovo 1942 / SK-42, the ellipsoid Russian GK zones use.
    Krassowsky1940,
    Bessel1841,
    Clarke1866,
    International1924,
    /// An ellipsoid the user gives, `+a` and `+b`.
    Custom,
}

impl Datum {
    pub fn label(self) -> &'static str {
        match self {
            Datum::Cgcs2000 => "CGCS2000 (GRS 80)",
            Datum::Wgs84 => "WGS 84",
            Datum::Krassowsky1940 => "Krassowsky 1940 (SK-42)",
            Datum::Bessel1841 => "Bessel 1841",
            Datum::Clarke1866 => "Clarke 1866",
            Datum::International1924 => "International 1924 (Hayford)",
            Datum::Custom => "Custom ellipsoid",
        }
    }

    /// The PROJ key naming the ellipsoid: what goes in place of `+ellps=`.
    fn key(self) -> &'static str {
        match self {
            Datum::Cgcs2000 => "GRS80",
            Datum::Wgs84 => "WGS84",
            Datum::Krassowsky1940 => "krass",
            Datum::Bessel1841 => "bessel",
            Datum::Clarke1866 => "clrk66",
            Datum::International1924 => "intl",
            Datum::Custom => "",
        }
    }

    /// The datum's own PROJ name, when PROJ has one: `+datum=` also sets the shift.
    fn datum_name(self) -> Option<&'static str> {
        match self {
            Datum::Wgs84 => Some("WGS84"),
            _ => None,
        }
    }
}

/// A linear unit of the coordinates a map is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    Metre,
    Foot,
    UsSurveyFoot,
}

impl Units {
    pub fn label(self) -> &'static str {
        match self {
            Units::Metre => "metre",
            Units::Foot => "foot",
            Units::UsSurveyFoot => "us-ft",
        }
    }
}

/// The form's state, one of these per open dialog.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjForm {
    pub method: Method,
    pub datum: Datum,
    /// The ellipsoid's semi-major and semi-minor axes, for [`Datum::Custom`].
    pub a: f64,
    pub b: f64,
    pub lon0: f64,
    pub lat0: f64,
    pub k0: f64,
    pub x0: f64,
    pub y0: f64,
    /// UTM's zone, 1–60.
    pub zone: u8,
    pub south: bool,
    /// Whether a GK easting carries the zone number in front of its 500 000 m.
    pub zone_prefixed: bool,
    /// Which zone grid that number counts in, 3 or 6 degrees. EPSG lists both for a meridian like
    /// 105°E (4544 in 3-degree zones, 4507 in 6-degree), so the form has to say which is meant.
    pub zone_width: u8,
    pub lat1: f64,
    pub lat2: f64,
    pub units: Units,
    /// The name the saved system shows in the box.
    pub name: String,
}

impl Default for ProjForm {
    fn default() -> Self {
        // The CGCS2000 / 3-degree Gauss-Kruger CM 105E (EPSG:4544) as a starting point: China's
        // most used projection, and the one a Chinese user edits the meridian of.
        Self {
            method: Method::GaussKruger,
            datum: Datum::Cgcs2000,
            a: 6_378_137.0,
            b: 6_356_752.314_140_3,
            lon0: 105.0,
            lat0: 0.0,
            k0: 1.0,
            x0: 500_000.0,
            y0: 0.0,
            zone: 35,
            south: false,
            zone_prefixed: false,
            zone_width: 3,
            lat1: 25.0,
            lat2: 47.0,
            units: Units::Metre,
            name: "CGCS2000 / 3-degree Gauss-Kruger CM 105E".into(),
        }
    }
}

impl ProjForm {
    /// The parameters `method` takes, in the order the dialog shows them.
    pub fn params(method: Method) -> &'static [Param] {
        match method {
            Method::GaussKruger => &[Param::Lon0, Param::Lat0, Param::K0, Param::X0, Param::Y0],
            Method::Utm => &[Param::Zone],
            Method::LambertConformal => &[Param::Lon0, Param::Lat0, Param::K0, Param::Lat1, Param::Lat2, Param::X0, Param::Y0],
            Method::Albers => &[Param::Lon0, Param::Lat0, Param::Lat1, Param::Lat2, Param::X0, Param::Y0],
            Method::Mercator => &[Param::Lon0, Param::Lat0, Param::K0, Param::X0, Param::Y0],
            Method::EquidistantCylindrical => &[Param::Lon0, Param::LatTs],
        }
    }

    /// A label and unit for a parameter, for the dialog's rows.
    pub fn label(p: Param) -> (&'static str, &'static str) {
        match p {
            Param::Lon0 => ("Central meridian", "°"),
            Param::Lat0 => ("Latitude of origin", "°"),
            Param::K0 => ("Scale factor", ""),
            Param::X0 => ("False easting", "m"),
            Param::Y0 => ("False northing", "m"),
            Param::Zone => ("UTM zone", ""),
            Param::Lat1 => ("Standard parallel 1", "°"),
            Param::Lat2 => ("Standard parallel 2", "°"),
            Param::LatTs => ("Latitude of true scale", "°"),
        }
    }

    /// The field of a parameter, so the dialog's rows and the model can't drift apart.
    pub fn field(&mut self, p: Param) -> &mut f64 {
        match p {
            Param::Lon0 => &mut self.lon0,
            Param::Lat0 => &mut self.lat0,
            Param::K0 => &mut self.k0,
            Param::X0 => &mut self.x0,
            Param::Y0 => &mut self.y0,
            Param::Lat1 => &mut self.lat1,
            Param::Lat2 => &mut self.lat2,
            Param::LatTs => &mut self.lat0,
            Param::Zone => &mut self.lon0, // never read: the zone is a u8, shown apart
        }
    }

    /// What the form's values leave wrong, each a sentence the dialog shows under the fields.
    /// Empty when the definition can be built.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let finite = |v: f64| v.is_finite();
        if !(finite(self.lon0) && (-180.0..=180.0).contains(&self.lon0)) {
            out.push("central meridian is a longitude between -180 and 180".into());
        }
        if !(finite(self.lat0) && (-90.0..=90.0).contains(&self.lat0)) {
            out.push("latitude of origin is between -90 and 90".into());
        }
        match self.method {
            Method::GaussKruger | Method::Mercator | Method::LambertConformal if !(finite(self.k0) && self.k0 > 0.0 && self.k0 <= 10.0) => {
                out.push("scale factor is a number over 0 and at most 10".into());
            }
            _ => {}
        }
        if matches!(self.method, Method::GaussKruger | Method::LambertConformal | Method::Albers | Method::Mercator)
            && !(finite(self.x0) && finite(self.y0))
        {
            out.push("false easting and northing are numbers of metres".into());
        }
        if self.method == Method::Utm && !(1..=60).contains(&self.zone) {
            out.push("a UTM zone is 1 to 60".into());
        }
        if matches!(self.method, Method::LambertConformal | Method::Albers) {
            if !(finite(self.lat1) && finite(self.lat2) && (-89.0..=89.0).contains(&self.lat1) && (-89.0..=89.0).contains(&self.lat2)) {
                out.push("standard parallels are latitudes between -89 and 89".into());
            } else if (self.lat1 + self.lat2).abs() < 1.0 {
                // The same rule the map refuses (`projection.rs:355`): a cone on the equator.
                out.push("standard parallels average within 0.5° of the equator, which makes no cone".into());
            }
        }
        if self.datum == Datum::Custom && !(self.a.is_finite() && self.a > 0.0 && self.b.is_finite() && self.b > 0.0 && self.b <= self.a) {
            out.push("a semi-major axis over 0, and a semi-minor axis between 0 and it".into());
        }
        if self.name.trim().is_empty() {
            out.push("the system needs a name".into());
        }
        out
    }

    /// The PROJ string this form defines, as `Crs::parse` reads it: `+proj=tmerc +lat_0=0 …`.
    /// Right or wrong, this is what the form would save; [`Self::problems`] says whether to.
    pub fn definition(&self) -> String {
        let mut d = match self.method {
            Method::GaussKruger => "+proj=tmerc",
            Method::Utm => "+proj=utm",
            Method::LambertConformal => "+proj=lcc",
            Method::Albers => "+proj=aea",
            Method::Mercator => "+proj=merc",
            Method::EquidistantCylindrical => "+proj=eqc",
        }
        .to_string();
        let num = |v: f64| {
            // A tenth of a millimetre is finer than any projection needs, and keeps 105 from
            // being written 105.00000000000001.
            let s = format!("{v:.10}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        let push = |d: &mut String, k: &str, v: f64| {
            let _ = write!(d, " +{k}={}", num(v));
        };
        match self.method {
            Method::GaussKruger => {
                push(&mut d, "lat_0", self.lat0);
                push(&mut d, "lon_0", self.lon0);
                push(&mut d, "k", self.k0);
                let x0 = if self.zone_prefixed {
                    // The zone in front of the 500 000 m, as the EPSG zone systems write it.
                    500_000.0 + f64::from(self.zone_of(self.lon0)) * 1_000_000.0
                } else {
                    self.x0
                };
                push(&mut d, "x_0", x0);
                push(&mut d, "y_0", self.y0);
            }
            Method::Utm => {
                let _ = write!(d, " +zone={}", self.zone);
                if self.south {
                    d.push_str(" +south");
                }
            }
            Method::LambertConformal => {
                push(&mut d, "lat_0", self.lat0);
                push(&mut d, "lon_0", self.lon0);
                push(&mut d, "k_0", self.k0);
                push(&mut d, "lat_1", self.lat1);
                push(&mut d, "lat_2", self.lat2);
                push(&mut d, "x_0", self.x0);
                push(&mut d, "y_0", self.y0);
            }
            Method::Albers => {
                push(&mut d, "lat_0", self.lat0);
                push(&mut d, "lon_0", self.lon0);
                push(&mut d, "lat_1", self.lat1);
                push(&mut d, "lat_2", self.lat2);
                push(&mut d, "x_0", self.x0);
                push(&mut d, "y_0", self.y0);
            }
            Method::Mercator => {
                push(&mut d, "lat_0", self.lat0);
                push(&mut d, "lon_0", self.lon0);
                push(&mut d, "k", self.k0);
                push(&mut d, "x_0", self.x0);
                push(&mut d, "y_0", self.y0);
            }
            Method::EquidistantCylindrical => {
                push(&mut d, "lat_ts", self.lat0);
                push(&mut d, "lon_0", self.lon0);
            }
        }
        match self.datum.datum_name() {
            Some(name) => {
                let _ = write!(d, " +datum={name}");
            }
            None if self.datum == Datum::Custom => {
                push(&mut d, "a", self.a);
                push(&mut d, "b", self.b);
            }
            None => {
                let _ = write!(d, " +ellps={}", self.datum.key());
            }
        }
        match self.units {
            Units::Metre => d.push_str(" +units=m"),
            Units::Foot => d.push_str(" +units=ft"),
            Units::UsSurveyFoot => d.push_str(" +units=us-ft"),
        }
        d.push_str(" +no_defs");
        d
    }

    /// The EPSG code this form's values are exactly, when EPSG lists one: what lets the dialog say
    /// "this is EPSG:4544" instead of quietly saving a duplicate.
    ///
    /// The CGCS2000 Gauss-Krüger families and UTM on WGS 84 are checked; a match is a code the
    /// user could have searched for instead of typing. Beijing 1954 and Xian 1980 are in the same
    /// catalog under the same four families, and are a branch each away.
    pub fn epsg(&self) -> Option<u32> {
        match (self.method, self.datum, self.units) {
            (Method::GaussKruger, Datum::Cgcs2000, Units::Metre)
                if self.lat0 == 0.0 && self.k0 == 1.0 && self.y0 == 0.0 && (75.0..=135.0).contains(&self.lon0) =>
            {
                // The zone number, and the meridian the grid gives it: a meridian off the grid
                // (105.5 in 3-degree zones) is no zone system at all.
                let zone = self.zone_of(self.lon0);
                let grid_lon = if self.zone_width == 3 { f64::from(zone) * 3.0 } else { f64::from(zone) * 6.0 - 3.0 };
                if (grid_lon - self.lon0).abs() > 1e-9 {
                    return None;
                }
                let base: u32 = match (self.zone_width, self.zone_prefixed) {
                    (3, true) => 4513,  // zone 25 = 4513 … zone 45 = 4533
                    (3, false) => 4534, // CM 75E = 4534 … CM 135E = 4554
                    (_, true) => 4491,  // zone 13 = 4491 … zone 23 = 4501
                    (_, false) => 4502, // CM 75E = 4502 … CM 135E = 4512
                };
                let first_zone = if self.zone_width == 3 { 25 } else { 13 };
                let want = if self.zone_prefixed { 500_000.0 + f64::from(zone) * 1_000_000.0 } else { 500_000.0 };
                if zone < first_zone || (self.x0 - want).abs() > 1e-6 {
                    return None;
                }
                Some(base + zone - first_zone)
            }
            (Method::Utm, Datum::Wgs84, Units::Metre) => Some(if self.south { 32700 } else { 32600 } + u32::from(self.zone)),
            _ => None,
        }
    }

    /// The zone `lon` falls in, in this form's zone grid: what the prefixed easting and the
    /// dialog's helper text both count from.
    pub fn zone_of(&self, lon: f64) -> u32 {
        if self.zone_width == 3 {
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rounded and clamped to 1..=120 first")]
            let z = (lon / 3.0).round().clamp(1.0, 120.0) as u32;
            z
        } else {
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rounded and clamped to 1..=60 first")]
            let z = ((lon + 3.0) / 6.0).round().clamp(1.0, 60.0) as u32;
            z
        }
    }

    /// The zone a Gauss-Krüger meridian belongs to, 3° or 6°, for the dialog's helper text.
    pub fn zones(&self) -> (u32, u32) {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rounded and clamped to 1..=120 first")]
        let three = (self.lon0 / 3.0).round().clamp(1.0, 120.0) as u32;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rounded and clamped to 1..=60 first")]
        let six = ((self.lon0 + 3.0) / 6.0).round().clamp(1.0, 60.0) as u32;
        (three, six)
    }

    /// The form a definition stands for, so a system already in the catalog opens for editing:
    /// pick EPSG:4544, change the meridian, save. `None` for a definition whose method this form
    /// has no fields for (a `+proj=sinu`, say), rather than a form that would quietly rewrite it.
    ///
    /// The caller names it: an EPSG code's own name, or a name typed in the dialog.
    pub fn from_definition(def: &str) -> Option<Self> {
        let param = |k: &str| def.split_whitespace().find_map(|t| t.strip_prefix(&format!("+{k}=")));
        let num = |k: &str| param(k).and_then(|v| v.parse::<f64>().ok().filter(|v| v.is_finite()));
        let mut f = ProjForm { name: String::new(), ..ProjForm::default() };
        f.method = match param("proj")? {
            "tmerc" | "etmerc" => Method::GaussKruger,
            "utm" => Method::Utm,
            "lcc" => Method::LambertConformal,
            "aea" => Method::Albers,
            "merc" => Method::Mercator,
            "eqc" => Method::EquidistantCylindrical,
            _ => return None,
        };
        f.datum = match param("ellps").or_else(|| param("datum")) {
            Some("GRS80") => Datum::Cgcs2000,
            Some("WGS84") => Datum::Wgs84,
            Some("krass") => Datum::Krassowsky1940,
            Some("bessel") => Datum::Bessel1841,
            Some("clrk66") => Datum::Clarke1866,
            Some("intl") => Datum::International1924,
            Some(_) => Datum::Custom,
            None => Datum::Custom,
        };
        if f.datum == Datum::Custom {
            f.a = num("a").unwrap_or(6_378_137.0);
            f.b = num("b").unwrap_or(6_356_752.314_140_3);
        }
        f.lon0 = num("lon_0").unwrap_or(0.0);
        f.lat0 = num("lat_0").unwrap_or(0.0);
        f.k0 = num("k").or_else(|| num("k_0")).unwrap_or(1.0);
        f.x0 = num("x_0").unwrap_or(0.0);
        f.y0 = num("y_0").unwrap_or(0.0);
        if f.method == Method::Utm {
            f.zone = param("zone")?.parse().ok()?;
            f.south = def.split_whitespace().any(|t| t == "+south");
            // The zone is the meridian: what the dialog's helper text counts from.
            f.lon0 = f64::from(f.zone) * 6.0 - 183.0;
            // UTM's false easting is implicit in the definition; the form keeps the field.
            f.x0 = 500_000.0;
        }
        // A zone-numbered easting, `500000 + zone × 1e6`, becomes the checkbox and a plain 500000,
        // so the two fields can't disagree after an edit.
        if f.method == Method::GaussKruger && f.x0 > 1_000_000.0 {
            let zone = ((f.x0 - 500_000.0) / 1_000_000.0).round();
            if zone >= 1.0 && (f.x0 - (500_000.0 + zone * 1_000_000.0)).abs() < 1e-6 {
                f.zone_prefixed = true;
                f.x0 = 500_000.0;
                // 105°E is zone 35 in 3-degree zones and zone 18 in 6-degree: the number says which.
                #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "rounded to a whole zone first")]
                let z = zone as u32;
                let is3 = f.zone_of(f.lon0) == z && z * 3 <= 360 && (f.lon0 / 3.0 - f64::from(z)).abs() < 1e-9;
                f.zone_width = if is3 { 3 } else { 6 };
            }
        }
        f.lat1 = num("lat_1").unwrap_or(25.0);
        f.lat2 = num("lat_2").unwrap_or(47.0);
        f.units = match param("units") {
            Some("ft") => Units::Foot,
            Some("us-ft") => Units::UsSurveyFoot,
            _ => Units::Metre,
        };
        Some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_epsg_4544() {
        let f = ProjForm::default();
        assert_eq!(f.epsg(), Some(4544));
        assert_eq!(f.definition(), "+proj=tmerc +lat_0=0 +lon_0=105 +k=1 +x_0=500000 +y_0=0 +ellps=GRS80 +units=m +no_defs");
        assert!(f.problems().is_empty());
    }

    /// The whole point of the form: change the meridian, keep everything else.
    #[test]
    fn another_meridian_is_a_definition_without_a_code() {
        let f = ProjForm { lon0: -75.0, ..ProjForm::default() };
        assert!(f.definition().contains("+lon_0=-75"));
        assert_eq!(f.epsg(), None, "EPSG holds no CGCS2000 zone at 75°W");
        assert!(f.problems().is_empty());
    }

    #[test]
    fn the_catalogued_families_are_recognised() {
        let six = ProjForm { lon0: 105.0, x0: 500_000.0, ..ProjForm::default() };
        assert_eq!(six.epsg(), Some(4544), "3-degree first");
        let six_only = ProjForm { lon0: 99.0, ..ProjForm::default() };
        assert_eq!(six_only.epsg(), Some(4542), "3-degree 99E");
        let zone = ProjForm { lon0: 105.0, zone_prefixed: true, x0: 35_500_000.0, ..ProjForm::default() };
        assert_eq!(zone.epsg(), Some(4523), "3-degree zone 35");
        let zone6 = ProjForm { lon0: 105.0, zone_width: 6, zone_prefixed: true, x0: 18_500_000.0, ..ProjForm::default() };
        assert_eq!(zone6.epsg(), Some(4496), "6-degree zone 18: the same meridian, another code");
        let utm = ProjForm { method: Method::Utm, datum: Datum::Wgs84, zone: 48, ..ProjForm::default() };
        assert_eq!(utm.epsg(), Some(32648));
        assert!(utm.definition().contains("+zone=48"));
    }

    #[test]
    fn a_cone_on_the_equator_is_refused() {
        let f = ProjForm { method: Method::LambertConformal, lat1: -0.2, lat2: 0.2, ..ProjForm::default() };
        assert!(f.problems().iter().any(|p| p.contains("no cone")));
    }

    /// Editing a catalogued system: the definition reads back into the same form.
    #[test]
    fn a_definition_reads_back() {
        let named = |f: ProjForm| ProjForm { name: String::new(), ..f };
        for f in [
            named(ProjForm::default()),
            named(ProjForm { lon0: 99.0, ..ProjForm::default() }),
            named(ProjForm { lon0: 105.0, zone_prefixed: true, ..ProjForm::default() }),
            named(ProjForm { lon0: 105.0, zone_width: 6, zone_prefixed: true, ..ProjForm::default() }),
            named(ProjForm { method: Method::Utm, datum: Datum::Wgs84, zone: 48, lon0: 105.0, ..ProjForm::default() }),
        ] {
            let back = ProjForm::from_definition(&f.definition()).expect("a method the form has");
            assert_eq!(back, f, "{}", f.definition());
        }
        assert!(ProjForm::from_definition("+proj=sinu +lon_0=0").is_none());
    }
}
//（注：内容由AI生成）
