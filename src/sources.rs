//! The functions: what they ask the source for, and their columns.

use dbdcx::Error;
use dbdcx::arrow_array::Array;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::TimestampMicrosecondType;
use dbdcx::functions::Metadata;

use crate::http::{Url, percent_encode};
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

/// German waterway gauges and their current readings
pub struct Stations;

impl Source for Stations {
    const COLUMNS: &'static [Column] = &[
        ("uuid", Type::Varchar),
        ("number", Type::Varchar),
        ("shortname", Type::Varchar),
        ("longname", Type::Varchar),
        ("km", Type::Double),
        ("agency", Type::Varchar),
        ("longitude", Type::Double),
        ("latitude", Type::Double),
        ("water", Type::Json),
        ("timeseries", Type::Json),
    ];

    fn url(_: &Metadata) -> Result<Url, Error> {
        Ok(
            Url::new("https://www.pegelonline.wsv.de/webservices/rest-api/v2/stations.json")
                .with("includeTimeseries", "true")
                .with("includeCurrentMeasurement", "true"),
        )
    }
}

/// German waterway gauge readings, last 31 days
pub struct Measurements;

impl Source for Measurements {
    const COLUMNS: &'static [Column] = &[("timestamp", Type::Timestamp), ("value", Type::Double)];

    fn url(call: &Metadata) -> Result<Url, Error> {
        let station = percent_encode(&call.string_argument(0)?);
        let timeseries = percent_encode(&call.optional_string_argument(1)?.unwrap_or_else(|| "W".into()));
        Ok(Url::new(format!(
            "https://www.pegelonline.wsv.de/webservices/rest-api/v2/stations/{station}/{timeseries}/measurements.json"
        ))
        .with("start", time(call, 2)?.unwrap_or_else(|| "P31D".into()))
        .with_optional("end", time(call, 3)?))
    }
}
