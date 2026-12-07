// Suggestions de démonstration du « cerveau ». Dans l'app, elles viennent d'Ollama ou
// de Claude, qui ne reçoivent que le marchand caviardé et le montant.
export function suggestCategory(merchant: string, amount: number): string {
  const m = merchant.toLowerCase();
  if (amount > 0 && m.includes("loyer")) return "Revenus";
  if (m.includes("gym")) return "Loisirs";
  if (m.includes("librairie") || m.includes("plein air")) return "Loisirs";
  return amount > 0 ? "Revenus" : "Autres";
}
