import type { ComponentProps, ReactNode } from "react";
import { safeExternalUrl } from "../../domain/shared";

type ExternalLinkProps = Omit<ComponentProps<"a">, "href"> & {
  url: string | null | undefined;
  children: ReactNode;
};

/**
 * Enlace externo saneado: pinta `<a>` solo si `safeExternalUrl` acepta la URL
 * (http/https/mailto o ruta relativa). Si no, deja el contenido como texto sin
 * `href` para no exponer esquemas ejecutables (`javascript:`, `data:`…).
 */
export function ExternalLink({ url, children, ...props }: ExternalLinkProps) {
  const href = safeExternalUrl(url);
  if (!href) {
    return <span>{children}</span>;
  }
  return (
    <a href={href} {...props}>
      {children}
    </a>
  );
}
