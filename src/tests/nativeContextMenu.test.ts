// @vitest-environment jsdom
import { describe, expect, test } from "vitest";
import { disableNativeContextMenu } from "../presentation/nativeContextMenu";

function contextMenuEvent() {
  return new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
}

describe("disableNativeContextMenu", () => {
  test("anula el menú nativo del webview y se puede desenganchar", () => {
    const cleanup = disableNativeContextMenu(document);

    const inside = contextMenuEvent();
    document.body.dispatchEvent(inside);
    expect(inside.defaultPrevented).toBe(true);

    cleanup();

    const outside = contextMenuEvent();
    document.body.dispatchEvent(outside);
    expect(outside.defaultPrevented).toBe(false);
  });
});
