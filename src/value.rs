//! The types of columns, and JSON records as Arrow.

use std::sync::Arc;

use dbdcx::Error;
use dbdcx::arrow_array::types::{ArrowTimestampType, TimestampMicrosecondType};
use dbdcx::arrow_array::{ArrayRef, Float64Array, RecordBatch, StringArray, TimestampMicrosecondArray};
use dbdcx::arrow_schema::{DataType, Field, Schema, TimeUnit};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Varchar,
    Double,
    Json,
    /// From ISO 8601, UTC without an offset
    Timestamp,
}

/// The name and the type of a column.
pub type Column = (&'static str, Type);

pub fn schema(columns: &[Column]) -> Schema {
    let field = |(name, kind): &Column| {
        let data_type = match kind {
            Type::Timestamp => DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into())),
            Type::Varchar => DataType::Utf8,
            Type::Double => DataType::Float64,
            Type::Json => {
                let json = [("dbdcx:type".to_owned(), "JSON".to_owned())];
                return Field::new(name.to_string(), DataType::Utf8, true).with_metadata(json);
            }
        };
        Field::new(name.to_string(), data_type, true)
    };
    Schema::new(columns.iter().map(field).collect::<Vec<_>>())
}

/// The microseconds since 1970 of an ISO 8601 time. Without an offset it is UTC.
fn timestamp(text: &str) -> Option<i64> {
    let (date, time) = text.split_at_checked(10)?;
    let (time, offset) = time.split_at(time.find(['Z', '+', '-']).unwrap_or(time.len()));
    let time = format!("{date}T{}", time.get(1..)?).parse().ok()?;
    let minutes = match offset.split_at_checked(1) {
        None | Some(("Z", "")) => 0,
        Some((sign, offset)) => {
            let (hours, minutes) = offset.split_once(':')?;
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if sign == "-" { -minutes } else { minutes }
        }
    };
    Some(TimestampMicrosecondType::from_naive_datetime(time, None)? - minutes * 60_000_000)
}

/// Records as rows. A value that does not have the type of its column is NULL.
pub fn rows(records: &[Value], columns: &[Column]) -> Result<RecordBatch, Error> {
    let column = |(name, kind): &Column| -> ArrayRef {
        let values = records.iter().map(|record| record.get(*name));
        match kind {
            Type::Timestamp => Arc::new(
                TimestampMicrosecondArray::from_iter(values.map(|value| timestamp(value?.as_str()?)))
                    .with_timezone("UTC"),
            ),
            Type::Varchar => Arc::new(StringArray::from_iter(values.map(|value| value?.as_str()))),
            Type::Double => Arc::new(Float64Array::from_iter(values.map(|value| value?.as_f64()))),
            Type::Json => Arc::new(StringArray::from_iter(
                values.map(|value| value.filter(|value| !value.is_null()).map(Value::to_string)),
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
    fn timestamps_are_microseconds_since_1970() {
        for (text, seconds) in [
            ("1970-01-01T01:00:00Z", Some(3_600.0)),
            ("1970-01-01T01:00:00", Some(3_600.0)),
            ("1970-01-01T01:00:00+01:00", Some(0.0)),
            ("1970-01-01 00:00:01.25-01:30", Some(5_401.25)),
            ("1970-01-01T25:00:00Z", None),
            ("1970-01-01T01:00:00+x", None),
            ("1970-01-01", None),
            (" ", None),
        ] {
            assert_eq!(timestamp(text), seconds.map(|s: f64| (s * 1e6) as i64), "{text}");
        }
    }

    #[test]
    fn values_have_the_type_of_their_column_or_are_null() {
        let columns = [
            ("timestamp", Type::Timestamp),
            ("varchar", Type::Varchar),
            ("double", Type::Double),
            ("json", Type::Json),
        ];
        let records = [
            json!({"timestamp": "1970-01-01T00:00:00Z", "varchar": "a", "double": 1.5, "json": {"b": [1, null]}}),
            json!({"timestamp": "n/a", "varchar": [], "double": "n/a", "json": null}),
            json!({}),
        ];
        let rows = rows(&records, &columns).unwrap();
        for column in rows.columns() {
            let nulls: Vec<_> = (0..3).map(|row| column.is_null(row)).collect();
            assert_eq!(nulls, [false, true, true], "{}", column.data_type());
        }
    }
}
