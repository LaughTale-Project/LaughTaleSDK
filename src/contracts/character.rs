use crate::data::{CharacterInfo, characters, find_character};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use ts_embed_vm::{
    HostContract, HostContractKind, HostFunction, Schema, TsField, TsSchema, TsType, VmError,
};

#[derive(Debug)]
pub struct CharacterFindInput {
    pub id: String,
}

impl<'de> Deserialize<'de> for CharacterFindInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(CharacterFindInputVisitor)
    }
}

struct CharacterFindInputVisitor;

impl<'de> Visitor<'de> for CharacterFindInputVisitor {
    type Value = CharacterFindInput;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a character id string or an object with an id field")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(CharacterFindInput {
            id: value.to_string(),
        })
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(CharacterFindInput { id: value })
    }

    fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
    where
        A: de::MapAccess<'de>,
    {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ObjectInput {
            id: String,
        }

        let input = ObjectInput::deserialize(de::value::MapAccessDeserializer::new(map))?;
        Ok(CharacterFindInput { id: input.id })
    }
}

impl TsSchema for CharacterFindInput {
    fn schema_name() -> &'static str {
        "CharacterFindInput"
    }

    fn ts_type() -> TsType {
        TsType::Union(vec![
            TsType::String,
            TsType::Object(vec![TsField::required("id", TsType::String)]),
        ])
    }
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterFindOutput {
    pub character: Option<CharacterInfo>,
}

pub struct CharacterFind;

impl HostContract for CharacterFind {
    const NAME: &'static str = "character.find";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["character", "find"];

    fn schema() -> Schema {
        CharacterFindInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CharacterFind {
    type Input = CharacterFindInput;
    type Output = CharacterFindOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(CharacterFindOutput {
            character: find_character(&input.id),
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterListInput {
    #[serde(default)]
    pub playable_only: bool,
    #[serde(default)]
    pub with_movesets_only: bool,
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterListOutput {
    pub characters: Vec<CharacterInfo>,
}

pub struct CharacterList;

impl HostContract for CharacterList {
    const NAME: &'static str = "character.list";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["character", "list"];

    fn schema() -> Schema {
        CharacterListInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CharacterList {
    type Input = CharacterListInput;
    type Output = CharacterListOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let query = input.query.map(|value| value.trim().to_ascii_lowercase());
        let characters = characters()
            .into_iter()
            .filter(|character| !input.playable_only || character.playable_id.is_some())
            .filter(|character| !input.with_movesets_only || character.moveset.is_some())
            .filter(|character| {
                let Some(query) = query.as_deref() else {
                    return true;
                };
                character.id.contains(query)
                    || character.display_name.to_ascii_lowercase().contains(query)
                    || character
                        .aliases
                        .iter()
                        .any(|alias| alias.to_ascii_lowercase().contains(query))
            })
            .collect();
        Ok(CharacterListOutput { characters })
    }
}
