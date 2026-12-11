import { describe, expect, test } from "vitest";
import {
  CODE_FONTS,
  DEFAULT_TYPOGRAPHY,
  TYPOGRAPHY_LIMITS,
  resolveTypography,
  typographyStyle,
} from "../theme/typography";

describe("tipografía", () => {
  test("sin preferencia o con JSON roto usa los valores por defecto", () => {
    expect(resolveTypography(null)).toEqual(DEFAULT_TYPOGRAPHY);
    expect(resolveTypography("{no es json")).toEqual(DEFAULT_TYPOGRAPHY);
    expect(resolveTypography(JSON.stringify({ uiFont: "no-existe" }))).toEqual(DEFAULT_TYPOGRAPHY);
  });

  test("limita escalas y tamaños y descarta valores inválidos", () => {
    const settings = resolveTypography(
      JSON.stringify({
        uiScale: 999,
        chatScale: 10,
        terminalSize: 200,
        codeSize: -4,
        uiWeight: "inventado",
        codeFont: 123,
      }),
    );

    expect(settings.uiScale).toBe(TYPOGRAPHY_LIMITS.uiScale.max);
    expect(settings.chatScale).toBe(TYPOGRAPHY_LIMITS.chatScale.min);
    expect(settings.terminalSize).toBe(TYPOGRAPHY_LIMITS.terminalSize.max);
    expect(settings.codeSize).toBe(TYPOGRAPHY_LIMITS.codeSize.min);
    expect(settings.uiWeight).toBe(DEFAULT_TYPOGRAPHY.uiWeight);
    expect(settings.codeFont).toBe(DEFAULT_TYPOGRAPHY.codeFont);
  });

  test("produce las custom properties que consume el CSS", () => {
    const style = typographyStyle({
      ...DEFAULT_TYPOGRAPHY,
      codeFont: CODE_FONTS[1].id,
      uiScale: 115,
      chatScale: 125,
      uiWeight: "intense",
      terminalSize: 18,
      codeSize: 14,
    });

    expect(style["--font-ui"]).toContain("Inter");
    expect(style["--font-code"]).toContain("Fira Code");
    expect(style["--ui-font-scale"]).toBe("1.15");
    expect(style["--chat-font-scale"]).toBe("1.25");
    expect(style["--ui-font-weight"]).toBe("500");
    expect(style["--terminal-font-size"]).toBe("18px");
    expect(style["--code-font-size"]).toBe("14px");
  });
});
