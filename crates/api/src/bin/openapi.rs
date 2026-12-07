//! Prints the API's OpenAPI document.

use acebau_api::Api;

fn main() -> serde_json::Result<()> {
    println!("{}", Api::openapi().to_pretty_json()?);

    Ok(())
}
