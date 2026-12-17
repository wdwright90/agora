//! Tests for SPEC-008 (`docs/components/simulation/specs/agent-definitions.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use agora_env::{
    AgentDefinition, AgentDefinitionError, Diet, DietError, KindId, KindRegistry, Metabolism,
    builtin, bundled,
};

fn metabolism(decay: f64, rate: f64) -> AgentDefinition {
    AgentDefinition {
        metabolism: Some(Metabolism { decay, rate }),
        diet: None,
    }
}

fn kinds() -> KindRegistry {
    builtin::registry()
}

fn berry() -> KindId {
    KindId::new(builtin::BERRY).unwrap()
}

/// A diet of berries at efficiency 1, named `berries`.
fn berries() -> Arc<Diet> {
    Arc::new(Diet {
        id: "berries".to_owned(),
        efficiency: BTreeMap::from([(berry(), 1.0)]),
    })
}

fn diets() -> BTreeMap<String, Arc<Diet>> {
    BTreeMap::from([("berries".to_owned(), berries())])
}

fn load(source: &str) -> Result<AgentDefinition, AgentDefinitionError> {
    AgentDefinition::from_toml(source, &diets())
}

fn with_diet(decay: f64, rate: f64) -> AgentDefinition {
    AgentDefinition {
        diet: Some(berries()),
        ..metabolism(decay, rate)
    }
}

#[test]
fn r01_an_agent_has_only_the_capabilities_its_file_lists() {
    let source = "[metabolism]\ndecay = 0.25\nrate = 2.0\n";
    assert_eq!(load(source).unwrap(), metabolism(0.25, 2.0));
    // An empty file is an agent with no capabilities.
    let bare = load("").unwrap();
    assert_eq!(bare, AgentDefinition::default());
    assert_eq!((bare.metabolism, bare.diet), (None, None));
}

#[test]
fn r01_a_definition_round_trips_through_its_file() {
    for definition in [
        AgentDefinition::default(),
        metabolism(0.005, 1.0),
        with_diet(0.005, 1.0),
    ] {
        assert_eq!(load(&definition.to_toml()).unwrap(), definition);
    }
}

/// The `(capability, field)` rows of SPEC-008's capability reference table.
fn documented_fields() -> BTreeSet<(String, String)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/components/simulation/specs/agent-definitions.md"
    );
    let spec = std::fs::read_to_string(path).expect("SPEC-008 is readable");
    spec.lines()
        .map(str::trim_start)
        .skip_while(|line| !line.starts_with("### Capability reference"))
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .skip(2)
        .map(|row| {
            let cells: Vec<String> = row
                .split('|')
                .map(|cell| cell.trim().trim_matches('`').to_owned())
                .collect();
            (cells[1].clone(), cells[2].clone())
        })
        .collect()
}

#[test]
fn r02_the_capability_reference_lists_every_supported_field() {
    // A struct literal names every capability, so adding one fails to compile here until it
    // is added, and the comparison then requires it to be documented.
    let every = AgentDefinition {
        metabolism: Some(Metabolism {
            decay: 0.0,
            rate: 0.0,
        }),
        diet: Some(berries()),
    };
    let file: toml::Table = toml::from_str(&every.to_toml()).unwrap();
    let supported: BTreeSet<(String, String)> = file
        .iter()
        .flat_map(|(capability, table)| {
            table
                .as_table()
                .expect("each capability is a table")
                .keys()
                .map(move |field| (capability.clone(), field.clone()))
        })
        .collect();
    assert_eq!(documented_fields(), supported);
}

#[test]
fn r03_unknown_capabilities_and_fields_name_the_supported_ones() {
    let unknown_capability = load("[sight]\nradius = 5\n").unwrap_err();
    let message = unknown_capability.to_string();
    assert!(matches!(unknown_capability, AgentDefinitionError::Toml(_)));
    assert!(
        message.contains("sight") && message.contains("metabolism") && message.contains("diet"),
        "{message}"
    );

    let unknown_field = load("[metabolism]\ndecy = 0.1\nrate = 1.0\n").unwrap_err();
    let message = unknown_field.to_string();
    assert!(
        message.contains("decy") && message.contains("decay") && message.contains("rate"),
        "{message}"
    );
}

#[test]
fn r03_missing_and_mistyped_fields_are_rejected() {
    for source in [
        "[metabolism]\ndecay = 0.1\n",
        "[metabolism]\nrate = 1.0\n",
        "[metabolism]\ndecay = \"slow\"\nrate = 1.0\n",
        "metabolism = 1\n",
        "[metabolism]\ndecay = 0.1\nrate = 1.0\n[diet]\n",
        "[metabolism]\ndecay = 0.1\nrate = 1.0\n[diet]\nid = 3\n",
        "[metabolism]\ndecay = 0.1\nrate = 1.0\n[diet]\nid = \"berries\"\nberry = 1.0\n",
        "diet = \"berries\"\n",
        "not toml at all [",
    ] {
        assert!(
            matches!(load(source), Err(AgentDefinitionError::Toml(_))),
            "{source:?}"
        );
    }
}

#[test]
fn r04_values_must_be_finite_and_at_least_zero() {
    let load =
        |decay: &str, rate: &str| load(&format!("[metabolism]\ndecay = {decay}\nrate = {rate}\n"));
    assert_eq!(load("0", "0").unwrap(), metabolism(0.0, 0.0));
    assert_eq!(load("0.0", "5.5").unwrap(), metabolism(0.0, 5.5));
    // TOML integers are accepted as numbers.
    assert_eq!(load("1", "2").unwrap(), metabolism(1.0, 2.0));
    for (decay, rate, field) in [
        ("-0.1", "1.0", "decay"),
        ("0.1", "-1", "rate"),
        ("nan", "1.0", "decay"),
        ("0.1", "inf", "rate"),
        ("-inf", "1.0", "decay"),
    ] {
        let error = load(decay, rate).unwrap_err();
        assert!(
            matches!(
                &error,
                AgentDefinitionError::OutOfRange { capability: "metabolism", field: f, .. } if *f == field
            ),
            "{decay}, {rate}: {error}"
        );
    }
    assert!(metabolism(-1.0, 1.0).check().is_err());
    assert!(metabolism(0.5, 1.0).check().is_ok());
}

#[test]
fn r05_the_forager_is_bundled_with_a_metabolism_and_a_diet() {
    let ids = |files: &[(&'static str, &str)]| files.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    assert_eq!(ids(bundled::AGENTS), ["forager"]);
    assert_eq!(ids(bundled::DIETS), ["berries"]);
    let agents = bundled::agents(&kinds()).unwrap();
    assert_eq!(agents, [("forager", with_diet(0.005, 1.0))]);
}

#[test]
fn r05_every_file_in_the_agents_and_diets_directories_is_bundled() {
    let files = |dir: &str| -> BTreeSet<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .inspect(|entry| assert!(entry.file_type().unwrap().is_file()))
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect()
    };
    let named = |files: &[(&str, &str)]| -> BTreeSet<String> {
        files.iter().map(|(id, _)| format!("{id}.toml")).collect()
    };
    let root = env!("CARGO_MANIFEST_DIR");
    assert_eq!(files(&format!("{root}/agents")), named(bundled::AGENTS));
    assert_eq!(files(&format!("{root}/diets")), named(bundled::DIETS));
}

#[test]
fn r05_a_bundled_failure_names_the_file() {
    // Without the berry kind, the berries diet fails to load.
    let without_berry: Vec<_> = kinds()
        .iter()
        .filter(|kind| kind.id != berry())
        .cloned()
        .collect();
    let error = bundled::agents(&KindRegistry::new(without_berry).unwrap()).unwrap_err();
    assert!(
        matches!(&error, bundled::BundledError::Diet { id: "berries", .. }),
        "{error}"
    );
    assert!(error.to_string().contains("berries"), "{error}");
}

#[test]
fn r06_a_diet_file_maps_item_kinds_to_efficiencies() {
    let diet = Diet::from_toml("picky", "berry = 0.5\n", &kinds()).unwrap();
    assert_eq!(diet.id, "picky");
    assert_eq!(diet.efficiency, BTreeMap::from([(berry(), 0.5)]));
    assert_eq!(diet.efficiency(&berry()), 0.5);
    // A kind the diet leaves out is inedible.
    assert_eq!(diet.efficiency(&KindId::new("stone").unwrap()), 0.0);
    // An empty diet eats nothing, and integers are numbers.
    assert!(
        Diet::from_toml("none", "", &kinds())
            .unwrap()
            .efficiency
            .is_empty()
    );
    let whole = Diet::from_toml("whole", "berry = 2\n", &kinds()).unwrap();
    assert_eq!(whole.efficiency(&berry()), 2.0);
}

#[test]
fn r06_diet_kinds_must_be_items_and_efficiencies_in_range() {
    let load = |source: &str| Diet::from_toml("diet", source, &kinds());
    assert!(
        matches!(load("stone = 1.0\n"), Err(DietError::UnknownKind(k)) if k.as_str() == "stone")
    );
    assert!(matches!(load("floor = 1.0\n"), Err(DietError::NotItem(k)) if k.as_str() == "floor"));
    assert!(matches!(load("agent = 1.0\n"), Err(DietError::NotItem(_))));
    assert!(matches!(
        load("\"\" = 1.0\n"),
        Err(DietError::EmptyKindId(_))
    ));
    for value in ["-0.5", "nan", "inf"] {
        assert!(
            matches!(
                load(&format!("berry = {value}\n")),
                Err(DietError::OutOfRange { .. })
            ),
            "{value}"
        );
    }
    for source in [
        "berry = \"lots\"\n",
        "[berry]\nefficiency = 1.0\n",
        "not toml [",
    ] {
        assert!(
            matches!(load(source), Err(DietError::Toml(_))),
            "{source:?}"
        );
    }
}

#[test]
fn r07_the_diet_capability_names_a_loaded_diet() {
    let source = "[metabolism]\ndecay = 0.1\nrate = 1.0\n[diet]\nid = \"berries\"\n";
    assert_eq!(load(source).unwrap(), with_diet(0.1, 1.0));
    for missing in ["grass", ""] {
        let source = format!("[metabolism]\ndecay = 0.1\nrate = 1.0\n[diet]\nid = \"{missing}\"\n");
        assert!(
            matches!(load(&source), Err(AgentDefinitionError::UnknownDiet(d)) if d == missing),
            "{missing:?}"
        );
    }
}

#[test]
fn r07_a_diet_needs_a_metabolism() {
    assert!(matches!(
        load("[diet]\nid = \"berries\"\n"),
        Err(AgentDefinitionError::DietWithoutMetabolism)
    ));
    let no_metabolism = AgentDefinition {
        metabolism: None,
        diet: Some(berries()),
    };
    assert!(matches!(
        no_metabolism.check(),
        Err(AgentDefinitionError::DietWithoutMetabolism)
    ));
}
