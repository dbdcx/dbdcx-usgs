//! Table functions that read the records of a JSON API.

use std::collections::HashMap;
use std::marker::PhantomData;

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, TableWork, Unit, Worker};
use dbdcx::runtime::logging::Level;
use serde_json::json;
use serde_json::value::RawValue;

use crate::geometry;
use crate::http::{self, Url, log};
use crate::value::{self, BatchBuilder, Cell, Column, Type};

/// What a function asks for, and the columns of the records in the answer.
pub trait Source: 'static {
    const COLUMNS: &'static [Column];
    /// The path of the records in the answer
    const RECORDS: &'static [&'static str];

    /// The URL for the arguments of a call. Planning checks them with it.
    fn url(call: &Metadata) -> Result<Url, Error>;
}

pub struct Read<S>(PhantomData<S>);

impl<S: Source> Function for Read<S> {
    /// The columns are known, so planning needs no requests.
    async fn describe_call(call: &Metadata, _: &HostContext) -> Result<Description, Error> {
        S::url(call)?;
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(S::COLUMNS))?
        })
    }

    async fn run(call: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = TableWork::new(read::<S>).constant_state(call.bytes());
        cx.yield_work(work.produces_output()).await?;
        Ok(())
    }
}

async fn read<S: Source>(call: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let url = S::url(&Metadata::parse(call.to_vec())?)?;
    let body = http::get(worker.host(), &url.0).await?;
    let records = records(&body, S::RECORDS)?;
    log(Level::Trace, "read", json!({"rows": records.len()}));
    emit(records, S::COLUMNS, &mut BatchBuilder::new(S::COLUMNS), worker).await?;
    Ok(Vec::new())
}

/// Emits the rows of records. They are parsed one by one, so only their text is in memory.
async fn emit(
    records: Vec<&RawValue>,
    columns: &[Column],
    batch: &mut BatchBuilder,
    worker: &mut Worker,
) -> Result<(), Error> {
    for record in records {
        batch.add(cells(record, columns));
        if batch.is_full() {
            batch.emit(worker).await?;
        }
    }
    batch.emit(worker).await
}

type Object<'a> = HashMap<String, &'a RawValue>;

/// The object of a JSON text; an empty one if it is something else.
fn object(json: &RawValue) -> Object<'_> {
    serde_json::from_str(json.get()).unwrap_or_default()
}

/// The texts of the records at the path in an answer. Null means that nothing was found.
fn records<'a>(body: &'a [u8], path: &[&str]) -> Result<Vec<&'a RawValue>, Error> {
    let error = |problem: String| Error::new(format!("{problem}: {}", http::excerpt(body)));
    let mut value: &RawValue =
        serde_json::from_slice(body).map_err(|_| error("the source did not answer JSON".into()))?;
    for key in path {
        let next = object(value).get(*key).copied();
        value = next.ok_or_else(|| error(format!("the answer of the source has no {key}")))?;
    }
    let records: Option<_> =
        serde_json::from_str(value.get()).map_err(|_| error("the source did not answer a list".into()))?;
    Ok(records.unwrap_or_default())
}

/// The values of a record, in the order of the columns. Most are in the object `properties`.
fn cells<'a>(record: &'a RawValue, columns: &[Column]) -> Vec<Cell<'a>> {
    let members = object(record);
    let nested = members.get("properties").map(|value| object(value)).unwrap_or_default();
    let value = |(name, kind): &Column| {
        let value = nested.get(*name).or_else(|| members.get(*name))?.get();
        match kind {
            _ if value == "null" => None,
            Type::Geometry => geometry::from_geojson(value).map(Into::into),
            _ if value.starts_with('"') => serde_json::from_str::<String>(value).ok().map(Into::into),
            // Numbers, booleans and, for a text, the JSON of anything else
            _ => Some(value.into()),
        }
    };
    columns.iter().map(value).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_are_a_list_or_null() {
        let count = |body: &str| records(body.as_bytes(), &["a", "b"]).map(|records| records.len());
        assert_eq!(count(r#"{"a": {"b": [1, 2]}}"#).unwrap(), 2);
        assert_eq!(count(r#"{"a": {"b": null}}"#).unwrap(), 0);
        let error = |body: &str| count(body).unwrap_err().0;
        assert_eq!(error(r#"{"a": 1}"#), r#"the answer of the source has no b: {"a": 1}"#);
        assert_eq!(error("<html>"), "the source did not answer JSON: <html>");
    }

    #[test]
    fn values_are_texts() {
        let json = r#"{"a": "\u00e4 \"b\"", "b": 1.50, "c": null, "d": [1,  2]}"#;
        let record: &RawValue = serde_json::from_str(json).unwrap();
        let columns = ["a", "b", "c", "d", "e"].map(|name| (name, Type::Varchar));
        let expected = [Some("ä \"b\""), Some("1.50"), None, Some("[1,  2]"), None];
        let cells = cells(record, &columns);
        assert_eq!(cells.iter().map(|cell| cell.as_deref()).collect::<Vec<_>>(), expected);
    }
}
