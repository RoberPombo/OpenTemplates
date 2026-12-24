import { describe, expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import { ExternalLink } from "../ExternalLink";

describe("ExternalLink", () => {
  test("pinta un enlace http(s) válido con target y rel", () => {
    render(
      <ExternalLink url="https://example.com/docs" target="_blank" rel="noreferrer">
        Documentación
      </ExternalLink>,
    );
    const link = screen.getByRole("link", { name: "Documentación" });
    expect(link).toHaveAttribute("href", "https://example.com/docs");
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noreferrer");
  });

  test("un javascript: se pinta como texto sin href ni enlace", () => {
    render(<ExternalLink url="javascript:alert(1)">Peligro</ExternalLink>);
    expect(screen.queryByRole("link")).not.toBeInTheDocument();
    expect(screen.getByText("Peligro")).toBeInTheDocument();
    expect(screen.getByText("Peligro")).not.toHaveAttribute("href");
  });

  test("acepta rutas relativas y mailto; rechaza data y esquemas desconocidos", () => {
    const { rerender } = render(<ExternalLink url="mailto:hola@example.com">Correo</ExternalLink>);
    expect(screen.getByRole("link", { name: "Correo" })).toHaveAttribute(
      "href",
      "mailto:hola@example.com",
    );
    rerender(<ExternalLink url="data:text/html,<script>1</script>">Dato</ExternalLink>);
    expect(screen.queryByRole("link")).not.toBeInTheDocument();
    rerender(<ExternalLink url="/docs/guia">Guía</ExternalLink>);
    expect(screen.getByRole("link", { name: "Guía" })).toHaveAttribute("href", "/docs/guia");
  });
});
