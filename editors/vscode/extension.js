// Starts the language server of the app's own `inertia-rsc` package, so that both always agree.
const { existsSync } = require('node:fs');
const { dirname, join } = require('node:path');
const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');
const { closingTag } = require('./closing.js');

const CLI = 'node_modules/inertia-rsc/js/dist/props/cli.js';
let client;

/** The package, in the folder of the file or one around it, inside the open folder. */
function findServer(file) {
  const root = vscode.workspace.getWorkspaceFolder(vscode.Uri.file(file)).uri.fsPath;
  for (let folder = dirname(file); folder.startsWith(root); folder = dirname(folder)) {
    if (existsSync(join(folder, CLI))) return { cwd: folder, script: join(folder, CLI) };
    if (folder === dirname(folder)) break;
  }
}

/** Where it is by the settings, else that of the Rust extension, else the one in the `PATH`. `false` is none. */
function rustAnalyzer() {
  const settings = vscode.workspace.getConfiguration('rsx');
  if (!settings.get('rustAnalyzer.enable')) return false;
  const rust = vscode.extensions.getExtension('rust-lang.rust-analyzer')?.extensionPath;
  const own = rust && join(rust, 'server', process.platform === 'win32' ? 'rust-analyzer.exe' : 'rust-analyzer');
  return settings.get('rustAnalyzer.path') || (own && existsSync(own) ? own : undefined);
}

async function start(document) {
  // Only of the folder that is open: that one is trusted, and a file from elsewhere is not.
  if (client || document.languageId !== 'rsx' || !vscode.workspace.getWorkspaceFolder(document.uri)) return;
  const server = findServer(document.fileName);
  if (!server) return;
  const files = ['**/*.rs', '**/*.rsx', '**/Cargo.toml', '**/client-props.json'].map((glob) => vscode.workspace.createFileSystemWatcher(glob));
  client = new LanguageClient(
    'inertia-rsc',
    'RSX',
    { command: 'node', args: [server.script, 'lsp'], options: { cwd: server.cwd } },
    {
      documentSelector: [{ scheme: 'file', language: 'rsx' }],
      synchronize: { fileEvents: files },
      initializationOptions: { build: vscode.workspace.getConfiguration('rsx').get('build'), rustAnalyzer: rustAnalyzer() },
    },
  );
  try {
    await client.start();
  } catch (error) {
    vscode.window.showErrorMessage(`RSX: the language server did not start: ${error.message}. It needs \`node\`.`);
  }
}

async function close({ document, contentChanges, reason }) {
  const editor = vscode.window.activeTextEditor;
  const [change] = contentChanges;
  if (document.languageId !== 'rsx' || editor?.document !== document || contentChanges.length !== 1 || change.text !== '>' || reason) return;
  const at = change.range.start.translate(0, 1);
  const tag = closingTag(document.getText(new vscode.Range(document.positionAt(0), at)), document.lineAt(at.line).text.slice(at.character));
  if (!tag) return;
  // The name is without `$`, so it needs no escape. The cursor stays in front of it.
  await editor.insertSnippet(new vscode.SnippetString(`$0${tag}`), at);
  editor.selection = new vscode.Selection(at, at);
}

exports.activate = async (context) => {
  context.subscriptions.push(vscode.workspace.onDidOpenTextDocument(start), vscode.workspace.onDidChangeTextDocument(close));
  for (const document of vscode.workspace.textDocuments) await start(document);
};
exports.deactivate = () => client?.stop();
