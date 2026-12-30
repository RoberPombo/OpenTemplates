/*
 * Runtime del proxy del preview.
 *
 * Las URLs absolutas del HTML y del CSS se reescriben en Rust. Este script
 * cubre lo que se construye en tiempo de ejecución (`fetch` y XHR) para que
 * siga pasando por el prefijo con token del proxy.
 *
 * No toca WebSocket/HMR: el proxy de la fase 1 no los reenvía.
 */
(() => {
  const current = document.currentScript;
  if (!current) return;
  let prefix = "";
  try {
    prefix = new URL(current.src, location.href).searchParams.get("prefix") || "";
  } catch {
    return;
  }
  if (!prefix || !prefix.startsWith("/")) return;

  const rewrite = (input) => {
    try {
      const url = new URL(input, location.href);
      if (url.origin !== location.origin) return input;
      if (url.pathname.startsWith(prefix)) return input;
      if (!url.pathname.startsWith("/")) return input;
      url.pathname = prefix + url.pathname;
      return url.pathname + url.search + url.hash;
    } catch {
      return input;
    }
  };

  const originalFetch = window.fetch;
  if (typeof originalFetch === "function") {
    window.fetch = function (input, init) {
      let next = input;
      if (typeof input === "string") {
        next = rewrite(input);
      } else if (input instanceof Request) {
        const url = rewrite(input.url);
        if (url !== input.url) next = new Request(url, input);
      }
      return originalFetch.call(this, next, init);
    };
  }

  const originalOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    const next = typeof url === "string" ? rewrite(url) : url;
    return originalOpen.call(this, method, next, ...rest);
  };
})();
