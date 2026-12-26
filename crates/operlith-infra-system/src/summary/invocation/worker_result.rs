//! Strict, bounded result contract for the isolated Linux fixture.
//! Validated data is not a process identity or reclamation proof.
use super::{InvocationError, MAX_RESULT_BYTES};
use crate::{
    Availability,
    summary::{MemoryBytes, SummaryMetric, SystemSummary},
};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::{fmt, marker::PhantomData};

// Serde's derived struct visitor also accepts arrays. Require maps at
// every level, without a Value intermediate that would lose duplicate keys.
struct Object<T>(T);
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapOnly<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for MapOnly<T> {
            type Value = Object<T>;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }
            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        deserializer.deserialize_map(MapOnly(PhantomData))
    }
}

fn required_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}

fn strict_availability<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Availability, D::Error> {
    match String::deserialize(deserializer)?.as_str() {
        "Available" => Ok(Availability::Available),
        "WarmingUp" => Ok(Availability::WarmingUp),
        "Unavailable" => Ok(Availability::Unavailable),
        "Failed" => Ok(Availability::Failed),
        _ => Err(serde::de::Error::custom("unknown availability")),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMetric<T> {
    #[serde(deserialize_with = "strict_availability")]
    availability: Availability,
    // A missing field is not an explicit null.
    #[serde(
        deserialize_with = "required_nullable",
        bound(deserialize = "T: Deserialize<'de>")
    )]
    value: Option<T>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMemory {
    used: u64,
    total: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSummary {
    captured_unix_ms: u64,
    cpu_percent: Object<WireMetric<f64>>,
    memory_bytes: Object<WireMetric<Object<WireMemory>>>,
}

fn metric<T>(state: Availability, value: Option<T>) -> Result<SummaryMetric<T>, InvocationError> {
    if (state == Availability::Available) != value.is_some() {
        return Err(InvocationError::InvalidWorkerResult);
    }
    Ok(SummaryMetric {
        availability: state,
        value,
    })
}

pub(super) fn decode(bytes: &[u8]) -> Result<SystemSummary, InvocationError> {
    if bytes.len() > MAX_RESULT_BYTES {
        return Err(InvocationError::OutputLimit);
    }
    let Object(wire): Object<WireSummary> =
        serde_json::from_slice(bytes).map_err(|_| InvocationError::InvalidWorkerResult)?;
    if wire.captured_unix_ms == 0
        || wire
            .cpu_percent
            .0
            .value
            .is_some_and(|value| !value.is_finite() || !(0.0..=100.0).contains(&value))
    {
        return Err(InvocationError::InvalidWorkerResult);
    }
    let memory = wire.memory_bytes.0.value.map(|Object(m)| MemoryBytes {
        used: m.used,
        total: m.total,
    });
    if memory
        .as_ref()
        .is_some_and(|m| m.total == 0 || m.used > m.total)
    {
        return Err(InvocationError::InvalidWorkerResult);
    }
    Ok(SystemSummary {
        captured_unix_ms: Some(wire.captured_unix_ms),
        cpu_percent: metric(wire.cpu_percent.0.availability, wire.cpu_percent.0.value)?,
        memory_bytes: metric(wire.memory_bytes.0.availability, memory)?,
    })
}

#[cfg(test)]
mod tests;
