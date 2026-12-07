const cad = new Intl.NumberFormat("fr-CA", { style: "currency", currency: "CAD" });
const cad0 = new Intl.NumberFormat("fr-CA", { style: "currency", currency: "CAD", maximumFractionDigits: 0 });

export const money = (n: number) => cad.format(n);
export const money0 = (n: number) => cad0.format(n);
export const pct = (n: number) => `${n > 0 ? "+" : ""}${Math.round(n * 100)} %`;
