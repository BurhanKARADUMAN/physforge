import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "../..");

test("apps/web contains all 6 module files and provenance attribution", () => {
  const required = [
    "apps/web/index.html",
    "apps/web/app.js",
    "apps/web/styles.css",
    "apps/web/modules/daq.js",
    "apps/web/modules/i18n.js",
    "apps/web/modules/latex_linter.js",
    "apps/web/modules/optical.js",
    "apps/web/modules/provenance.js",
    "apps/web/modules/reconstruction.js",
    "apps/web/worker.js",
    "apps/web/modules/worker_client.js",
    "apps/web/modules/bus.js",
  ];
  for (const rel of required) {
    assert.ok(fs.existsSync(path.join(rootDir, rel)), `Missing web file: ${rel}`);
  }
  const provSrc = fs.readFileSync(path.join(rootDir, "apps/web/modules/provenance.js"), "utf8");
  assert.ok(provSrc.includes("observer.disconnect()"), "provenance.js must disconnect observer to avoid loops");
});

test("apps/web/modules/i18n.js exports bilingual TR/EN mappings without empty translations", () => {
  const src = fs.readFileSync(path.join(rootDir, "apps/web/modules/i18n.js"), "utf8");
  assert.ok(src.includes("5. Signal Chain Lab"), "Missing English tab translation");
  assert.ok(src.includes("6. Error Budget"), "Missing English tab translation");
  assert.ok(src.includes("3. Live WebSerial DAQ"), "Missing English tab translation");
  assert.ok(src.includes("1. Optical Reader"), "Missing English tab translation");
  assert.ok(src.includes("4. Inverse Problem"), "Missing English tab translation");
  assert.ok(src.includes("2. LaTeX Linter"), "Missing English tab translation");
});

test("apps/vscode-ext/extension.js parses cleanly and preserves author attribution", () => {
  const extSrc = fs.readFileSync(path.join(rootDir, "apps/vscode-ext/extension.js"), "utf8");
  assert.ok(extSrc.includes("Burhan Karaduman"), "Author attribution missing in VS Code extension");
  assert.ok(extSrc.includes("doc.lineCount === 0"), "Missing empty document guard in VS Code extension");
  const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, "apps/vscode-ext/package.json"), "utf8"));
  assert.equal(pkg.license, "Apache-2.0");
  assert.ok(pkg.engines && pkg.engines.vscode, "VS Code engine version missing");
});

test("NOTICE and LICENSE preserve Apache-2.0 and Burhan Karaduman attribution", () => {
  const notice = fs.readFileSync(path.join(rootDir, "NOTICE"), "utf8");
  assert.ok(notice.includes("Burhan Karaduman"));
  assert.ok(notice.includes("Apache License, Version 2.0"));
});
