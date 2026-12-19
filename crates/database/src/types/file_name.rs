use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Database, Decode, Encode, Type, encode::IsNull, error::BoxDynError};
use thiserror::Error;

use crate::TryFromSql;

/// Why text is not a file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FileNameError {
    #[error("the file name is empty")]
    Empty,
    /// `.` or `..`, which name directories.
    #[error("the file name names a directory")]
    Directory,
    /// A character a file name may not hold: a slash, a backslash or a control character.
    #[error("the file name contains the character {0:?}")]
    InvalidCharacter(char),
}

/// The name a file is received and downloaded with, such as `ONDRA-SOCLE-M.3mf`: not empty, neither `.` nor `..`,
/// and without slash, backslash or control character. It keeps the text exactly, surrounding whitespace included.
#[derive(Debug, Display, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(try_from = "String"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileName(String);

impl FileName {
    pub fn new(text: &str) -> Result<Self, FileNameError> {
        Self::try_from_sql(text.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The lower-case suffix after the final dot, if present.
    pub fn extension(&self) -> Option<String> {
        let (_, extension) = self.as_str().rsplit_once('.')?;

        (!extension.is_empty()).then(|| extension.to_ascii_lowercase())
    }
}

impl<DB: Database> Type<DB> for FileName
where
    String: Type<DB>,
{
    fn type_info() -> DB::TypeInfo {
        String::type_info()
    }

    fn compatible(type_info: &DB::TypeInfo) -> bool {
        String::compatible(type_info)
    }
}

impl<'q, DB: Database> Encode<'q, DB> for FileName
where
    String: Encode<'q, DB>,
{
    fn encode_by_ref(&self, buffer: &mut DB::ArgumentBuffer) -> Result<IsNull, BoxDynError> {
        self.0.encode_by_ref(buffer)
    }
}

impl<'r, DB: Database> Decode<'r, DB> for FileName
where
    String: Decode<'r, DB>,
{
    fn decode(value: DB::ValueRef<'r>) -> Result<Self, BoxDynError> {
        Self::try_from_sql(String::decode(value)?).map_err(Into::into)
    }
}

impl TryFromSql for FileName {
    type Sql = String;
    type Error = FileNameError;

    fn try_from_sql(text: String) -> Result<Self, FileNameError> {
        if text.is_empty() {
            return Err(FileNameError::Empty);
        }

        if text == "." || text == ".." {
            return Err(FileNameError::Directory);
        }

        if let Some(character) = text
            .chars()
            .find(|&character| matches!(character, '/' | '\\') || character.is_control())
        {
            return Err(FileNameError::InvalidCharacter(character));
        }

        Ok(Self(text))
    }
}

impl TryFrom<String> for FileName {
    type Error = FileNameError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::try_from_sql(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_keep_their_text_and_reject_paths_and_control_characters() {
        assert_eq!(
            FileName::new(" Ondra socle M.3mf").unwrap().as_str(),
            " Ondra socle M.3mf"
        );
        assert_eq!(FileName::new(""), Err(FileNameError::Empty));
        assert_eq!(FileName::new(".."), Err(FileNameError::Directory));
        assert_eq!(FileName::new("../socle.3mf"), Err(FileNameError::InvalidCharacter('/')));
        assert_eq!(
            FileName::new("C:\\socle.3mf"),
            Err(FileNameError::InvalidCharacter('\\'))
        );
        assert_eq!(
            FileName::new("socle\r\n.3mf"),
            Err(FileNameError::InvalidCharacter('\r'))
        );
    }
}
