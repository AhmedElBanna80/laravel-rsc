use std::fs;
use std::path::PathBuf;

fn main() {
    // tests/cases.rs builds the folder `wrong`, which must not compile.
    println!("cargo:rerun-if-env-changed=PROP_CASES");
    let folder = std::env::var("PROP_CASES").unwrap_or("rsx".into());
    let components = match folder.as_str() {
        "unchecked" => with_typescript_errors(),
        _ => "resources/js/components".into(),
    };
    inertia_rsc_build::Compiler::new(format!("resources/{folder}"))
        .client_dir(components)
        .run_or_exit();
}

/// The same components, as `npx inertia-rsc props` describes them when TypeScript finds an error in each file.
fn with_typescript_errors() -> PathBuf {
    let copy = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("unchecked");
    let js = copy.join("resources/js");
    fs::create_dir_all(js.join("components")).unwrap();
    fs::copy("tsconfig.json", copy.join("tsconfig.json")).unwrap();
    fs::copy("resources/js/types.ts", js.join("types.ts")).unwrap();
    for file in fs::read_dir("resources/js/components").unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), js.join("components").join(file.file_name())).unwrap();
    }
    let props = fs::read_to_string("resources/js/client-props.json").unwrap();
    let mut props: serde_json::Value = serde_json::from_str(&props).unwrap();
    for component in props["components"].as_object_mut().unwrap().values_mut() {
        component["unchecked"] = "an error".into();
    }
    // The type of all props was not found, and that of one.
    props["components"]["Lamp"]["props"] = serde_json::json!([]);
    for prop in props["components"]["SortMenu"]["props"]
        .as_array_mut()
        .unwrap()
    {
        prop["type"] = serde_json::json!({ "kind": "json" });
    }
    fs::write(js.join("client-props.json"), props.to_string()).unwrap();
    js.join("components")
}
