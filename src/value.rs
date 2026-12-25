//! The types of columns, and rows as Arrow. A value that does not have the type of its column is NULL: sources mix texts
//! and numbers.

use std::borrow::Cow;
use std::sync::Arc;

use dbdcx::Error;
use dbdcx::arrow_array::builder::{Float64Builder, StringBuilder};
use dbdcx::arrow_array::{ArrayRef, RecordBatch};
use dbdcx::arrow_schema::{DataType, Field, Schema, SchemaRef};
use dbdcx::functions::Worker;

/// Rows per output, unless their texts reach `OUTPUT_BYTES` first.
const OUTPUT_ROWS: usize = 8 * 1024;
/// Bytes of text per output, which must not exceed 16 MiB.
const OUTPUT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Varchar,
    Double,
    Json,
}

/// The name and the type of a column.
pub type Column = (&'static str, Type);

/// A value as a source has it, as text; None for NULL.
pub type Cell<'a> = Option<Cow<'a, str>>;

pub fn schema(columns: &[Column]) -> Schema {
    let field = |(name, kind): &Column| {
        let data_type = match kind {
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

fn double(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

enum Builder {
    Text(StringBuilder),
    Double(Float64Builder),
}

/// Collects rows into outputs.
pub struct BatchBuilder {
    schema: SchemaRef,
    kinds: Vec<Type>,
    builders: Vec<Builder>,
    rows: usize,
    bytes: usize,
}

impl BatchBuilder {
    pub fn new(columns: &[Column]) -> Self {
        let kinds: Vec<_> = columns.iter().map(|(_, kind)| *kind).collect();
        Self {
            schema: Arc::new(schema(columns)),
            builders: builders(&kinds),
            kinds,
            rows: 0,
            bytes: 0,
        }
    }

    /// Adds a row with a value for every column.
    pub fn add<'a>(&mut self, cells: impl IntoIterator<Item = Cell<'a>>) {
        for (builder, cell) in self.builders.iter_mut().zip(cells) {
            let cell = cell.as_deref();
            match builder {
                Builder::Text(builder) => {
                    self.bytes += cell.map_or(0, str::len);
                    builder.append_option(cell);
                }
                Builder::Double(builder) => builder.append_option(cell.and_then(double)),
            }
        }
        self.rows += 1;
    }

    pub fn is_full(&self) -> bool {
        self.rows >= OUTPUT_ROWS || self.bytes >= OUTPUT_BYTES
    }

    /// Emits the rows since the last output, if there are any.
    pub async fn emit(&mut self, worker: &mut Worker) -> Result<(), Error> {
        if self.rows == 0 {
            return Ok(());
        }
        let output = self.finish()?;
        worker.emit_rows(&output).await?;
        worker.progress(output.num_rows() as u64);
        Ok(())
    }

    fn finish(&mut self) -> Result<RecordBatch, Error> {
        let builders = std::mem::replace(&mut self.builders, builders(&self.kinds));
        let finish = |builder| -> ArrayRef {
            match builder {
                Builder::Text(mut builder) => Arc::new(builder.finish()),
                Builder::Double(mut builder) => Arc::new(builder.finish()),
            }
        };
        (self.rows, self.bytes) = (0, 0);
        RecordBatch::try_new(self.schema.clone(), builders.into_iter().map(finish).collect())
            .map_err(|e| Error::new(e.to_string()))
    }
}

fn builders(kinds: &[Type]) -> Vec<Builder> {
    let builder = |kind: &Type| match kind {
        Type::Varchar => Builder::Text(StringBuilder::new()),
        Type::Json => Builder::Text(StringBuilder::new()),
        Type::Double => Builder::Double(Float64Builder::new()),
    };
    kinds.iter().map(builder).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_of_another_type_are_null() {
        let kinds = [Type::Varchar, Type::Double];
        let mut builder = BatchBuilder::new(&kinds.map(|kind| (Default::default(), kind)));
        builder.add(kinds.map(|_| Some("n/a".into())));
        let batch = builder.finish().unwrap();
        let nulls: usize = batch.columns().iter().map(|column| column.null_count()).sum();
        assert_eq!((batch.num_rows(), nulls), (1, kinds.len() - 1));
        assert_eq!(builder.rows, 0);
    }
}
