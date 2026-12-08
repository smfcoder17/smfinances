import type { ReactNode } from "react";

/** Écran vide de l'app de bureau : jamais de chiffres inventés à la place des tiens. */
export default function Empty({ title, children, action }: { title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <section className="panel empty">
      <h2>{title}</h2>
      <p className="muted">{children}</p>
      {action}
    </section>
  );
}
