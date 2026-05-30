//! `cargo xtask caps <board.toml>` — map a board capability profile to the
//! Cargo feature set, rejecting invalid combinations (SYS-SPEC §6.1, §6.2;
//! foundation tasks 14.1/14.2).

use toml::Value;

/// Derive the ordered, de-duplicated Cargo feature set from a `board.toml`
/// string, or an error describing an invalid capability combination.
pub fn derive_features(toml_str: &str) -> Result<Vec<String>, String> {
    let root: Value = toml_str.parse::<Value>().map_err(|e| format!("parse board.toml: {e}"))?;
    let caps = root.get("caps").and_then(Value::as_table).ok_or("missing [caps] table")?;

    let get_str = |k: &str| caps.get(k).and_then(Value::as_str);
    let get_bool = |k: &str| caps.get(k).and_then(Value::as_bool).unwrap_or(false);

    let value_repr = get_str("value_repr").unwrap_or("tagged");
    let jit = get_str("jit").unwrap_or("none");
    let tier = get_str("tier").unwrap_or("core");
    let exec_region = get_str("exec_region").unwrap_or("none");

    // --- validation (14.2): reject invalid combinations ---
    if jit != "none" && exec_region == "none" {
        return Err(format!("jit = \"{jit}\" requires an exec_region, but it is \"none\""));
    }
    if !matches!(value_repr, "tagged" | "nanbox") {
        return Err(format!("unknown value_repr \"{value_repr}\" (expected tagged|nanbox)"));
    }
    if !matches!(jit, "none" | "baseline" | "optimizing") {
        return Err(format!("unknown jit \"{jit}\" (expected none|baseline|optimizing)"));
    }
    if !matches!(tier, "core" | "extended") {
        return Err(format!("unknown tier \"{tier}\" (expected core|extended)"));
    }

    // --- mapping (14.1): capability → feature ---
    let mut features = Vec::new();
    features.push(format!("repr-{value_repr}"));
    if jit != "none" {
        features.push("jit".to_string());
        features.push(format!("jit-{jit}"));
    }
    features.push(format!("tier-{tier}"));
    if get_bool("fpu") {
        features.push("fpu".to_string());
    }
    if get_bool("resident_compiler") {
        features.push("resident-compiler".to_string());
    }
    if get_bool("dynamic_import") {
        features.push("dynamic-import".to_string());
    }
    Ok(features)
}

/// CLI entry: print the feature set for a board.toml path.
pub fn run(args: &[String]) -> bool {
    let Some(path) = args.first() else {
        eprintln!("usage: cargo xtask caps <board.toml>");
        return false;
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("read {path}: {e}");
            return false;
        }
    };
    match derive_features(&text) {
        Ok(features) => {
            println!("features = [{}]", features.join(", "));
            true
        }
        Err(e) => {
            eprintln!("invalid capability profile: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::derive_features;

    #[test]
    fn class_a_profile_maps_to_features() {
        let toml = r#"
            [caps]
            value_repr = "tagged"
            jit = "none"
            tier = "core"
            fpu = false
            exec_region = "none"
            resident_compiler = true
        "#;
        let f = derive_features(toml).unwrap();
        assert!(f.contains(&"repr-tagged".to_string()));
        assert!(f.contains(&"tier-core".to_string()));
        assert!(f.contains(&"resident-compiler".to_string()));
        assert!(!f.iter().any(|x| x == "jit"));
    }

    #[test]
    fn class_b_profile_enables_jit() {
        let toml = r#"
            [caps]
            value_repr = "nanbox"
            jit = "baseline"
            tier = "extended"
            fpu = true
            exec_region = "sram"
        "#;
        let f = derive_features(toml).unwrap();
        assert!(f.contains(&"repr-nanbox".to_string()));
        assert!(f.contains(&"jit".to_string()));
        assert!(f.contains(&"jit-baseline".to_string()));
        assert!(f.contains(&"fpu".to_string()));
    }

    #[test]
    fn jit_without_exec_region_is_rejected() {
        let toml = r#"
            [caps]
            jit = "baseline"
            exec_region = "none"
        "#;
        assert!(derive_features(toml).is_err());
    }

    #[test]
    fn unknown_repr_is_rejected() {
        let toml = "[caps]\nvalue_repr = \"weird\"\n";
        assert!(derive_features(toml).is_err());
    }
}
