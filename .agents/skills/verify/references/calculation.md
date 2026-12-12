# Exact calculations

Use pure unit tests with exact decimal inputs. For example, six months converts to half a year.
One month cannot be expressed exactly in decimal years and must return `InexactError`, as in
[metric.rs](../../../../crates/unit/src/metric.rs). A rounded result would hide lost precision.

For a property test, generate quantities within bounds where both conversions are exact and check the round trip.
Keep a known conversion to catch mutually inverse but incorrect factors. Save a minimized counterexample as a
regression case.
