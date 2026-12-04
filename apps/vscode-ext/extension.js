// PhysForge Physics LaTeX Linter — VS Code Extension
// Copyright 2026 Burhan Karaduman (Apache-2.0)

const vscode = require("vscode");
const wasm = require("./wasm/phys_wasm_bridge.js");

function runLint(doc, collection) {
  if (!doc || (doc.languageId !== "latex" && !doc.fileName.endsWith(".tex"))) {
    return;
  }
  if (doc.lineCount === 0) {
    collection.set(doc.uri, []);
    return;
  }

  try {
    const cfg = vscode.workspace.getConfiguration("physforge");
    const customMap = cfg.get("customDimensions") || {};
    const custom_dims = Object.entries(customMap).map(([symbol, unit]) => ({
      symbol,
      unit: String(unit),
    }));

    const prov = wasm.get_provenance();
    const report = wasm.lint_latex_document({
      source: doc.getText(),
      custom_dims,
    });

    const diagnostics = [];
    for (const d of report.diagnostics || []) {
      if (d.status === "ok") continue;
      const lineIdx = Math.max(0, Math.min((d.line_number || 1) - 1, doc.lineCount - 1));
      const lineText = doc.lineAt(lineIdx).text;
      const range = new vscode.Range(lineIdx, 0, lineIdx, Math.max(1, lineText.length));
      const severity =
        d.status === "error"
          ? vscode.DiagnosticSeverity.Error
          : vscode.DiagnosticSeverity.Warning;

      const diag = new vscode.Diagnostic(range, d.message, severity);
      diag.source = `PhysForge (${prov.author})`;
      diagnostics.push(diag);
    }

    collection.set(doc.uri, diagnostics);
  } catch (err) {
    console.error("[PhysForge] Linter execution error:", err);
  }
}

function activate(context) {
  const collection = vscode.languages.createDiagnosticCollection("physforge");
  context.subscriptions.push(collection);

  const cmd = vscode.commands.registerCommand("physforge.lintActiveDocument", () => {
    if (vscode.window.activeTextEditor) {
      runLint(vscode.window.activeTextEditor.document, collection);
    }
  });
  context.subscriptions.push(cmd);

  if (vscode.window.activeTextEditor) {
    runLint(vscode.window.activeTextEditor.document, collection);
  }

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((doc) => runLint(doc, collection)),
    vscode.workspace.onDidChangeTextDocument((e) => runLint(e.document, collection)),
    vscode.workspace.onDidSaveTextDocument((doc) => runLint(doc, collection)),
    vscode.workspace.onDidCloseTextDocument((doc) => collection.delete(doc.uri))
  );
}

function deactivate() {}

module.exports = { activate, deactivate, runLint };
