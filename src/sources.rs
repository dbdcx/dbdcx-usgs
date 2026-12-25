//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::functions::Metadata;

use crate::http::Url;
use crate::json::Source;
use crate::value::{Column, Type};

/// USGS earthquake catalog
pub struct Earthquakes;

impl Source for Earthquakes {
    const COLUMNS: &'static [Column] = &[
        ("id", Type::Varchar),
        ("mag", Type::Double),
        ("magType", Type::Varchar),
        ("place", Type::Varchar),
        ("time", Type::BigInt),
        ("updated", Type::BigInt),
        ("tsunami", Type::BigInt),
        ("sig", Type::BigInt),
        ("url", Type::Varchar),
        ("geometry", Type::Geometry),
    ];
    const RECORDS: &'static [&'static str] = &["features"];

    fn url(call: &Metadata) -> Result<Url, Error> {
        Ok(Url::new("https://earthquake.usgs.gov/fdsnws/event/1/query")
            .with("format", "geojson")
            .with("orderby", "time")
            .with("starttime", call.string_argument(0)?)
            .with_optional("endtime", call.optional_string_argument(1)?)
            .with_optional("minmagnitude", call.optional_float_argument(2)?)
            .with_optional("maxmagnitude", call.optional_float_argument(3)?)
            .with_optional("minlatitude", call.optional_float_argument(4)?)
            .with_optional("maxlatitude", call.optional_float_argument(5)?)
            .with_optional("minlongitude", call.optional_float_argument(6)?)
            .with_optional("maxlongitude", call.optional_float_argument(7)?)
            .with("limit", call.optional_integer_argument(8)?.unwrap_or(20_000)))
    }
}
