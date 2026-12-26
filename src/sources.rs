//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::arrow_array::Array;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::TimestampMicrosecondType;
use dbdcx::functions::Metadata;

use crate::http::Url;
use crate::json::Source;
use crate::value::{Column, Type};

/// A time in ISO 8601; None if it is NULL.
fn time(call: &Metadata, position: usize) -> Result<Option<String>, Error> {
    let argument = call.constant_argument(position)?;
    if argument.is_null(0) {
        return Ok(None);
    }
    let time = argument.as_primitive::<TimestampMicrosecondType>().value_as_datetime(0);
    Ok(Some(format!("{:?}Z", time.ok_or("the time is out of range")?)))
}

/// USGS earthquake catalog
pub struct Earthquakes;

impl Source for Earthquakes {
    const COLUMNS: &'static [Column] = &[
        ("id", Type::Varchar),
        ("mag", Type::Double),
        ("magType", Type::Varchar),
        ("place", Type::Varchar),
        ("time", Type::Timestamp),
        ("updated", Type::Timestamp),
        ("tsunami", Type::BigInt),
        ("sig", Type::BigInt),
        ("url", Type::Varchar),
        ("geometry", Type::Geometry),
    ];

    fn url(call: &Metadata) -> Result<Url, Error> {
        Ok(Url::new("https://earthquake.usgs.gov/fdsnws/event/1/query")
            .with("format", "geojson")
            .with("orderby", "time")
            .with("starttime", time(call, 0)?.ok_or("starttime must not be NULL")?)
            .with_optional("endtime", time(call, 1)?)
            .with_optional("minmagnitude", call.optional_float_argument(2)?)
            .with_optional("maxmagnitude", call.optional_float_argument(3)?)
            .with_optional("minlatitude", call.optional_float_argument(4)?)
            .with_optional("maxlatitude", call.optional_float_argument(5)?)
            .with_optional("minlongitude", call.optional_float_argument(6)?)
            .with_optional("maxlongitude", call.optional_float_argument(7)?)
            .with("limit", call.optional_integer_argument(8)?.unwrap_or(20_000)))
    }
}
