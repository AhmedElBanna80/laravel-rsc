const assert = require('node:assert/strict');
const vscode = require('vscode');

const until = async (what, of) => {
  for (let tries = 0; tries < 150; tries++) {
    const found = await of();
    if (found) return found;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`not seen: ${what}`);
};

exports.run = async () => {
  const [uri] = await vscode.workspace.findFiles('resources/rsx/page.rsx');
  const document = await vscode.workspace.openTextDocument(uri);
  const editor = await vscode.window.showTextDocument(document);
  assert.equal(document.languageId, 'rsx');

  const [problem] = await until('the error', () => vscode.languages.getDiagnostics(uri).length > 0 && vscode.languages.getDiagnostics(uri));
  assert.equal(problem.message, '<Card> has no prop `x`');
  assert.equal(document.getText(problem.range), '<Card');

  const on = new vscode.Position(1, 7);
  const [to] = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', uri, on);
  assert.ok((to.targetUri ?? to.uri).path.endsWith('/components/Card.tsx'));
  const [hover] = await vscode.commands.executeCommand('vscode.executeHoverProvider', uri, on);
  assert.match(hover.contents[0].value, /title: string/);
  const { items } = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', uri, new vscode.Position(1, 10));
  assert.ok(items.some(({ label }) => (label.label ?? label) === 'title'));

  // Not the command `type`: that needs a window in front.
  const type = (text) => editor.edit((edit) => edit.insert(editor.selection.active, text));
  editor.selection = new vscode.Selection(2, 4, 2, 4);
  await type('<p');
  await type('>');
  await until('the closing tag', () => document.lineAt(2).text === '    <p></p>');
  await until('the cursor in it', () => editor.selection.active.character === 7).catch((error) => { throw new Error(`${error.message}: ${editor.selection.active.character}`); });
  console.log('The extension works.');
};
