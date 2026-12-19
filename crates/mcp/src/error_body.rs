use rmcp_openapi::ResponseTransformer;
use serde_json::Value;

/// The schemas of an OpenAPI document's components.
struct Components<'a>(&'a Value);

impl Components<'_> {
    /// `schema` with each component it refers to replaced by that component's schema, itself inlined.
    fn inline(&self, schema: &Value) -> Value {
        match schema {
            Value::Object(object) => match object.get("$ref").and_then(Value::as_str) {
                Some(reference) => {
                    let name = reference.trim_start_matches("#/components/schemas/");

                    self.inline(&self.0[name])
                }
                None => object
                    .iter()
                    .map(|(key, value)| (key.clone(), self.inline(value)))
                    .collect(),
            },
            Value::Array(items) => items.iter().map(|item| self.inline(item)).collect(),
            _ => schema.clone(),
        }
    }
}

/// Adds the API's error body to each tool's output schema, so that the answer of a failed request, a tool error
/// carrying that body, conforms to its tool's schema. Answers are left unchanged.
pub struct ErrorBodySchema(Value);

impl ErrorBodySchema {
    /// The error body described by the `ErrorResponse` schema of the `openapi` document.
    pub fn new(openapi: &Value) -> Self {
        let components = Components(&openapi["components"]["schemas"]);

        Self(components.inline(&components.0["ErrorResponse"]))
    }
}

impl ResponseTransformer for ErrorBodySchema {
    fn transform_response(&self, response: Value) -> Value {
        response
    }

    fn transform_schema(&self, mut schema: Value) -> Value {
        let variants = schema
            .pointer_mut("/properties/body")
            .and_then(Value::as_object_mut)
            .and_then(|body| body.remove("oneOf").map(|variants| (body, variants)));

        // `anyOf`: an error body may also match a success body whose properties are all optional.
        if let Some((body, Value::Array(mut variants))) = variants {
            variants.push(self.0.clone());
            body.insert("anyOf".to_owned(), Value::Array(variants));
        }

        schema
    }
}
