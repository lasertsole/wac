//! Declarative plugin tree, mirrors dsh's cordis.yml/cordis.patch.yml:
//!   - insert: define plugins with id/name/wasm/inject/isolate/config
//!   - group:  isolate a set of services for a plugin subset
//!   - disable/enable: hot toggle without restart

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use wac_core::error::{Result, WacError};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Manifest {
    #[serde(default)]
    pub insert: Vec<PluginEntry>,
    #[serde(default)]
    pub group: Vec<GroupEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginEntry {
    pub id: String,
    pub name: String,
    /// Path to the .wasm/.wat component. Empty for pure service providers.
    #[serde(default)]
    pub wasm: String,
    #[serde(default)]
    pub inject: Vec<String>,
    #[serde(default)]
    pub isolate: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub config: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroupEntry {
    pub id: String,
    /// Service names isolated to this group (dsh's `isolate:` block).
    pub isolate: Vec<String>,
    pub plugins: Vec<PluginEntry>,
}

impl Manifest {
    pub fn from_yaml_str(s: &str) -> Result<Self> {
        serde_yaml::from_str(s).map_err(|e| WacError::Config(e.to_string()))
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let s = std::fs::read_to_string(path)
            .map_err(|e| WacError::Config(format!("{}: {e}", path.display())))?;
        Self::from_yaml_str(&s)
    }

    /// Flatten groups into entries, tagging each with its isolate id.
    /// This is the equivalent of dsh expanding `cordis:group` nodes.
    pub fn flatten(&self) -> Vec<PluginEntry> {
        let mut out: Vec<PluginEntry> = self
            .insert
            .iter()
            .filter(|e| !e.disabled)
            .cloned()
            .collect();
        for group in &self.group {
            for source in &group.plugins {
                if source.disabled {
                    continue;
                }
                let mut entry = source.clone();
                entry.isolate = group.id.clone();
                out.push(entry);
            }
        }
        out
    }

    pub fn find(&self, id: &str) -> Option<&PluginEntry> {
        self.insert.iter().find(|e| e.id == id).or_else(|| {
            self.group
                .iter()
                .flat_map(|g| g.plugins.iter())
                .find(|e| e.id == id)
        })
    }

    /// Patch an entry's config by id (dsh's `cordis.patch.yml` semantics).
    pub fn apply_patch(&mut self, patch: &Manifest) -> Result<()> {
        let configs: HashMap<String, serde_json::Value> = patch
            .insert
            .iter()
            .map(|e| (e.id.clone(), e.config.clone()))
            .collect();
        for entry in self
            .insert
            .iter_mut()
            .chain(self.group.iter_mut().flat_map(|g| g.plugins.iter_mut()))
        {
            if let Some(new_config) = configs.get(&entry.id) {
                merge_json(&mut entry.config, new_config);
            }
        }
        Ok(())
    }
}

fn merge_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if let (Some(b), Some(p)) = (base.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            merge_json(b.entry(k.clone()).or_insert(v.clone()), v);
        }
    } else {
        *base = patch.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dsh_style_manifest() {
        let yaml = r#"
insert:
  - id: provider
    name: '@acme/provider'
    wasm: provider.wasm
  - id: consumer
    name: '@acme/consumer'
    wasm: consumer.wasm
    inject: [tools]
    disabled: true
    config:
      timeout: 30000
group:
  - id: shell
    isolate: [executor]
    plugins:
      - id: bash
        name: '@acme/bash'
        wasm: bash.wasm
"#;
        let m = Manifest::from_yaml_str(yaml).unwrap();
        let flat = m.flatten();
        assert_eq!(flat.len(), 2); // consumer disabled
        assert_eq!(flat[1].isolate, "shell");
        assert_eq!(m.find("consumer").unwrap().config["timeout"], 30000);
    }

    #[test]
    fn patch_merges_config_without_overwriting_siblings() {
        let yaml = "insert:\n  - id: a\n    name: a\n    config:\n      x: 1\n      y: 2\n";
        let mut m = Manifest::from_yaml_str(yaml).unwrap();
        let patch =
            Manifest::from_yaml_str("insert:\n  - id: a\n    name: a\n    config:\n      x: 9\n")
                .unwrap();
        m.apply_patch(&patch).unwrap();
        assert_eq!(m.insert[0].config["x"], 9);
        assert_eq!(m.insert[0].config["y"], 2);
    }
}
