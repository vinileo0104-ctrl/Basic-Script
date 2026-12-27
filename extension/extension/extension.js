// Colore os apelidos criados com o CKS: define original = "apelido"
const vscode = require('vscode');
const legend = new vscode.SemanticTokensLegend(['keyword', 'function']);
const KEYWORDS = ['let', 'var', 'fn', 'if', 'else', 'or', 'and' , 'while', 'start', 'end', 'return', 'true', 'false', 'nil', 'import'];

function provideDocumentSemanticTokens(doc) {
  const text = doc.getText();
  const aliases = new Map();
  for (const m of text.matchAll(/^\s*define\s+([\p{L}_][\p{L}\p{N}_]*)\s*=\s*"([\p{L}_][\p{L}\p{N}_]*)"/gmu)) {
    aliases.set(m[2], KEYWORDS.includes(m[1]) ? 0 : 1);
  }
  const builder = new vscode.SemanticTokensBuilder(legend);
  for (let line = 0; line < doc.lineCount; line++) {
    // strings e comentários são consumidos para não serem coloridos
    for (const m of doc.lineAt(line).text.matchAll(/"(?:\\.|[^"\\])*"?|\/\/.*|[\p{L}_][\p{L}\p{N}_]*/gu)) {
      if (aliases.has(m[0])) builder.push(line, m.index, m[0].length, aliases.get(m[0]), 0);
    }
  }
  return builder.build();
}

exports.activate = (context) => {
  context.subscriptions.push(vscode.languages.registerDocumentSemanticTokensProvider(
    { language: 'basicscript' }, { provideDocumentSemanticTokens }, legend));
};
