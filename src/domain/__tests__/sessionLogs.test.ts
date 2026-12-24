import { describe, expect, test } from "vitest";
import {
  appendSessionLog,
  formatSessionLogTime,
  lastSessionLogSeq,
  sessionLogLevel,
  SESSION_LOG_LIMIT,
  type SessionLogLine,
} from "../chat/logs";

function line(id: string, overrides: Partial<SessionLogLine> = {}): SessionLogLine {
  return {
    id,
    type: "session.execution.started",
    level: "info",
    message: id,
    at: null,
    seq: null,
    ...overrides,
  };
}

describe("sessionLogLevel", () => {
  test("clasifica errores, avisos, depuración e información", () => {
    expect(sessionLogLevel("session.step.failed")).toBe("error");
    expect(sessionLogLevel("session.tool.failed")).toBe("error");
    expect(sessionLogLevel("session.execution.started", true)).toBe("error");
    expect(sessionLogLevel("session.retry.scheduled")).toBe("warn");
    expect(sessionLogLevel("session.execution.interrupted")).toBe("warn");
    expect(sessionLogLevel("log.synced")).toBe("debug");
    expect(sessionLogLevel("session.viewed")).toBe("debug");
    expect(sessionLogLevel("session.execution.started")).toBe("info");
    expect(sessionLogLevel("evento.desconocido")).toBe("info");
  });
});

describe("appendSessionLog", () => {
  test("conserva el orden y recorta por el principio al superar el tope", () => {
    let lines: SessionLogLine[] = [];
    for (let index = 0; index < SESSION_LOG_LIMIT + 2; index++) {
      lines = appendSessionLog(lines, line(`l${index}`));
    }
    expect(lines).toHaveLength(SESSION_LOG_LIMIT);
    expect(lines[0]?.id).toBe("l2");
    expect(lines[lines.length - 1]?.id).toBe(`l${SESSION_LOG_LIMIT + 1}`);
  });

  test("respeta un tope personalizado y un tope cero", () => {
    let lines: SessionLogLine[] = [];
    lines = appendSessionLog(lines, line("a"), 2);
    lines = appendSessionLog(lines, line("b"), 2);
    lines = appendSessionLog(lines, line("c"), 2);
    expect(lines.map((item) => item.id)).toEqual(["b", "c"]);
    expect(appendSessionLog(lines, line("d"), 0)).toEqual([]);
  });
});

describe("lastSessionLogSeq", () => {
  test("devuelve la última secuencia no nula", () => {
    expect(lastSessionLogSeq([])).toBeNull();
    expect(lastSessionLogSeq([line("a", { seq: 4 }), line("b"), line("c", { seq: 9 })])).toBe(9);
    expect(lastSessionLogSeq([line("a"), line("b")])).toBeNull();
  });
});

describe("formatSessionLogTime", () => {
  test("formatea una hora local y degrada sin tiempo válido", () => {
    const at = new Date(2026, 11, 24, 9, 5, 7).getTime();
    expect(formatSessionLogTime(at)).toBe("09:05:07");
    expect(formatSessionLogTime(null)).toBe("--:--:--");
    expect(formatSessionLogTime(Number.NaN)).toBe("--:--:--");
  });
});
