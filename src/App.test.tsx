import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App scaffold", () => {
  it("renders the Glance heading and scaffold status", () => {
    render(<App />);

    expect(
      screen.getByRole("heading", { level: 1, name: "Glance" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("THIS APP CAPTURES THE SCREENSHOT"),
    ).toBeInTheDocument();
  });
});
