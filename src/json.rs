//! Table functions that read the records of a JSON API.

use std::marker::PhantomData;

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, Unit, Work, Worker};
use dbdcx::runtime::logging::Level;
use serde_json::{Value, json};

use crate::http::{self, Url, log};
use crate::value::{self, Column};

/// Rows per output, which must not exceed 16 MiB
const OUTPUT_ROWS: usize = 4 * 1024;

/// What a function asks for, and the columns of the records in the answer.
pub trait Source: 'static {
    const COLUMNS: &'static [Column];

    /// The URL for the arguments of a call.
    fn url(call: &Metadata) -> Result<Url, Error>;
}

pub struct Read<S>(PhantomData<S>);

impl<S: Source> Function for Read<S> {
    /// The columns are known, so planning needs no requests, and no arguments: SQL can compute them later, e.g.
    /// `now()` or an array.
    async fn describe_call(_: &Metadata, _: &HostContext) -> Result<Description, Error> {
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(S::COLUMNS))?
        })
    }

    async fn run(call: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = Work::new(read::<S>).constant_state(call.bytes());
        cx.yield_work(work.produces_output()).await?;
        Ok(())
    }
}

async fn read<S: Source>(call: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let url = S::url(&Metadata::parse(call.to_vec())?)?;
    let body = http::get(worker.host(), &url.0).await?;
    let records = records(&body)?;
    log(Level::Trace, "read", json!({"rows": records.len()}));
    for part in records.chunks(OUTPUT_ROWS) {
        worker.yield_rows(&value::rows(part, S::COLUMNS)?).await?;
        worker.progress(part.len() as u64);
    }
    Ok(Vec::new())
}

/// The records of an answer.
fn records(body: &[u8]) -> Result<Vec<Value>, Error> {
    let mut answer: Value = serde_json::from_slice(body).unwrap_or_default();
    match answer.get_mut("features").map(Value::take) {
        Some(Value::Array(records)) => Ok(records),
        _ => Err(Error::new(format!(
            "the source did not answer features: {}",
            http::excerpt(body)
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_are_a_list() {
        let count = |body: &str| records(body.as_bytes()).map(|records| records.len());
        assert_eq!(count(r#"{"features": [1, 2]}"#).unwrap(), 2);
        for body in ["<html>", "{}", r#"{"features": 1}"#] {
            assert_eq!(
                count(body).unwrap_err().0,
                format!("the source did not answer features: {body}")
            );
        }
    }
}
