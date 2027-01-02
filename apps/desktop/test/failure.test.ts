// How the window tells what didn't work.

import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Failure } from "../src/components/Failure";

const canceled = "Canceled; the proxy settings were not changed";

describe("a failure", () => {
  const shown = (message: string) => renderToStaticMarkup(createElement(Failure, { message }));

  it("is no error when the user closed the password dialog", () => {
    expect(shown(canceled)).toContain('role="status"');
    expect(shown(canceled)).not.toContain("text-bad");
    expect(shown("Windows didn't accept the change")).toContain('role="alert"');
  });
});
