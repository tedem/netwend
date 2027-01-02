// How the window tells what didn't work.

import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Failure } from "../src/components/Failure";
import { whereToTell } from "../src/i18n";

const canceled = "Canceled; the proxy settings were not changed";

describe("a failure", () => {
  const shown = (message: string) => renderToStaticMarkup(createElement(Failure, { message }));

  it("is no error when the user closed the password dialog", () => {
    expect(shown(canceled)).toContain('role="status"');
    expect(shown(canceled)).not.toContain("text-bad");
    expect(shown("Windows didn't accept the change")).toContain('role="alert"');
  });

  it("of a start or stop stays on Connection until the next one", () => {
    const silent = "Your WireGuard server didn't answer: no answer in time";
    expect(whereToTell(silent, true)).toEqual({ stays: true, passes: false });
    // Another screen doesn't show it, so a message passes there too.
    expect(whereToTell(silent, false)).toEqual({ stays: true, passes: true });
    expect(whereToTell(canceled, true)).toEqual({ stays: false, passes: true });
  });
});
