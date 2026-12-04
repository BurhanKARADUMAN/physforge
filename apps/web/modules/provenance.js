export function mountEmbeddedProvenance({ getProvenance, verifyAttribution }) {
  const prov = getProvenance();
  const expectedText = `Built by ${prov.author} · ${prov.project} v${prov.version} (${prov.license})`;
  const expectedFp = `WASM Verified · ${prov.fingerprint}`;

  let observer = null;

  const ensureFooter = () => {
    if (observer) observer.disconnect();
    try {
      let footer = document.getElementById("authorFooter");
      if (!footer) {
        footer = document.createElement("footer");
        footer.id = "authorFooter";
        footer.className = "app-footer";
        document.body.appendChild(footer);
      }

      let sig = document.getElementById("authorSignature");
      if (!sig) {
        sig = document.createElement("span");
        sig.id = "authorSignature";
        footer.appendChild(sig);
      }
      if (!verifyAttribution(sig.textContent || "")) {
        sig.textContent = expectedText;
      }

      let fp = document.getElementById("authorFingerprint");
      if (!fp) {
        fp = document.createElement("span");
        fp.id = "authorFingerprint";
        fp.className = "fp-tag";
        footer.appendChild(fp);
      }
      if (fp.textContent !== expectedFp) {
        fp.textContent = expectedFp;
      }
    } finally {
      if (observer) {
        observer.observe(document.body, { childList: true, subtree: true, characterData: true });
      }
    }
  };

  observer = new MutationObserver(() => ensureFooter());
  ensureFooter();
  return prov;
}