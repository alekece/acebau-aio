use acebau_api::Routes;
use rmcp_openapi::ResponseTransformer;
use serde_json::Value;

/// The API's OpenAPI document.
pub struct ApiDocument(Value);

impl ApiDocument {
    /// The document of every API operation using JSON bodies.
    pub fn new() -> serde_json::Result<Self> {
        let mut document = serde_json::to_value(Routes::default().openapi())?;

        // The generator prefers multipart when both upload formats are listed.
        if let Some(content) = document["paths"]["/api/files"]["post"]["requestBody"]["content"].as_object_mut() {
            content.remove("multipart/form-data");
        }

        Ok(Self(document))
    }

    /// The body of a failed request, with each schema it refers to inlined.
    pub fn error_body(&self) -> ErrorBodySchema {
        ErrorBodySchema(self.inline(&self.0["components"]["schemas"]["ErrorResponse"]))
    }

    /// `schema` with each component it refers to replaced by that component's schema, itself inlined.
    fn inline(&self, schema: &Value) -> Value {
        match schema {
            Value::Object(object) => match object.get("$ref").and_then(Value::as_str) {
                Some(reference) => {
                    let name = reference.trim_start_matches("#/components/schemas/");

                    self.inline(&self.0["components"]["schemas"][name])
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

impl From<ApiDocument> for Value {
    fn from(document: ApiDocument) -> Self {
        document.0
    }
}

/// Adds the API's error body to each tool's output schema, so that the answer of a failed request, a tool error
/// carrying that body, conforms to its tool's schema. Answers are left unchanged.
pub struct ErrorBodySchema(Value);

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
