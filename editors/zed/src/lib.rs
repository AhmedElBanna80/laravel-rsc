//! Starts the language server of the app's own `inertia-rsc` package, so that both always agree.
use zed_extension_api::settings::LspSettings;
use zed_extension_api::{
    self as zed, serde_json::Value, Command, LanguageServerId, Result, Worktree,
};

struct Rsx;

impl zed::Extension for Rsx {
    fn new() -> Self {
        Rsx
    }

    fn language_server_command(
        &mut self,
        id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let own = LspSettings::for_worktree(id.as_ref(), worktree)?;
        let env = worktree.shell_env(); // The server runs cargo, rustfmt and rust-analyzer.
        if let Some((command, binary)) = own.binary.and_then(|own| Some((own.path.clone()?, own))) {
            let args = binary.arguments.unwrap_or_default();
            let env = env
                .into_iter()
                .chain(binary.env.into_iter().flatten())
                .collect();
            return Ok(Command { command, args, env });
        }
        let app = own.settings.as_ref().and_then(|own| own["app"].as_str());
        let app = app.map_or("", |app| app.trim_matches('/'));
        let app = if app.is_empty() {
            String::new()
        } else {
            format!("{app}/")
        };
        // Zed does not say what is in `node_modules`, because git ignores it.
        let package = worktree.read_text_file(&format!("{app}package.json"));
        if !package.is_ok_and(|package| package.contains("\"inertia-rsc\"")) {
            return Err(format!(
                "`{app}package.json` does not name `inertia-rsc`. Is your app in a folder of this project? Then tell \
                 where, in the settings: \"lsp\": {{ \"inertia-rsc\": {{ \"settings\": {{ \"app\": \"apps/web\" }} }} }}"
            ));
        }
        let script = format!(
            "{}/{app}node_modules/inertia-rsc/js/dist/props/cli.js",
            worktree.root_path()
        );
        Ok(Command {
            command: worktree
                .which("node")
                .map_or_else(zed::node_binary_path, Ok)?,
            args: vec![script, "lsp".to_owned()],
            env,
        })
    }

    /// `build` and `rustAnalyzer`, as the README of the library tells.
    fn language_server_initialization_options(
        &mut self,
        id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<Value>> {
        Ok(LspSettings::for_worktree(id.as_ref(), worktree)?.initialization_options)
    }
}

zed::register_extension!(Rsx);
