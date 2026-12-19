(() => {
  const entries = [];
  const stringify = (value) => {
    if (value instanceof Error) return value.stack || value.message;
    if (typeof value === "string") return value;
    try {
      return JSON.stringify(value);
    } catch {
      return String(value);
    }
  };
  const record = (level, values) => {
    entries.push({
      time: new Date().toISOString(),
      level,
      message: values.map(stringify).join(" "),
    });
  };

  window.openconfUiNativeLogs = entries;
  addEventListener("error", (event) => record("error", [event.message]));
  addEventListener("unhandledrejection", (event) => record("error", [event.reason]));
  for (const level of ["warn", "error"]) {
    const original = console[level].bind(console);
    console[level] = (...values) => {
      record(level, values);
      original(...values);
    };
  }
})();
