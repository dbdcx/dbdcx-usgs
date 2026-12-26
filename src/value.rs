//! The types of columns, and JSON records as Arrow.

use std::sync::Arc;

use dbdcx::Error;
use dbdcx::arrow_array::{ArrayRef, Float64Array, Int64Array, RecordBatch, StringArray, TimestampMicrosecondArray};
use dbdcx::arrow_schema::{DataType, Field, Schema, TimeUnit};
use serde_json::Value;

use crate::geometry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Varchar,
    BigInt,
    Double,
    /// From milliseconds since 1970
    Timestamp,
    /// WKT, which SQL casts to a geography
    Geometry,
}

/// The name and the type of a column.
pub type Column = (&'static str, Type);

pub fn schema(columns: &[Column]) -> Schema {
    let field = |(name, kind): &Column| {
        let data_type = match kind {
            Type::Timestamp => DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into())),
            Type::Varchar => DataType::Utf8,
            Type::BigInt => DataType::Int64,
            Type::Double => DataType::Float64,
            Type::Geometry => DataType::Utf8,
        };
        Field::new(name.to_string(), data_type, true)
    };
    Schema::new(columns.iter().map(field).collect::<Vec<_>>())
}

/// Records as rows. A value that does not have the type of its column is NULL.
/// Most values are in the object `properties`.
pub fn rows(records: &[Value], columns: &[Column]) -> Result<RecordBatch, Error> {
    let column = |(name, kind): &Column| -> ArrayRef {
        let values = records
            .iter()
            .map(|record| record["properties"].get(*name).or_else(|| record.get(*name)));
        match kind {
            Type::Timestamp => Arc::new(
                TimestampMicrosecondArray::from_iter(values.map(|value| value?.as_i64()?.checked_mul(1000)))
                    .with_timezone("UTC"),
            ),
            Type::Varchar => Arc::new(StringArray::from_iter(values.map(|value| value?.as_str()))),
            Type::BigInt => Arc::new(Int64Array::from_iter(values.map(|value| value?.as_i64()))),
            Type::Double => Arc::new(Float64Array::from_iter(values.map(|value| value?.as_f64()))),
            Type::Geometry => Arc::new(StringArray::from_iter(
                records.iter().map(|record| geometry::from_geojson(&record["geometry"])),
            )),
        }
    };
    RecordBatch::try_new(Arc::new(schema(columns)), columns.iter().map(column).collect())
        .map_err(|e| Error::new(e.to_string()))
}

#[cfg(test)]
mod tests {
    use dbdcx::arrow_array::Array;
    use serde_json::json;

    use super::*;

    #[test]
    fn values_have_the_type_of_their_column_or_are_null() {
        let columns = [
            ("timestamp", Type::Timestamp),
            ("varchar", Type::Varchar),
            ("bigint", Type::BigInt),
            ("double", Type::Double),
            ("geometry", Type::Geometry),
        ];
        let records = [
            json!({
                "properties": {"bigint": 9007199254740993_i64},
                "timestamp": 0, "varchar": "a",
                "double": 1.5,
                "geometry": {"type": "Point", "coordinates": [1, 2]}
            }),
            json!({"timestamp": "n/a", "varchar": [], "bigint": "n/a", "double": "n/a", "geometry": "n/a"}),
            json!({}),
        ];
        let rows = rows(&records, &columns).unwrap();
        for column in rows.columns() {
            let nulls: Vec<_> = (0..3).map(|row| column.is_null(row)).collect();
            assert_eq!(nulls, [false, true, true], "{}", column.data_type());
        }
    }
}
