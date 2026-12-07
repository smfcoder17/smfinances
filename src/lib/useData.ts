import { useEffect, useState } from "react";
import { accounts as mockAccounts, type Account, type AccountKind } from "../data/mock";
import { desktop, inTauri, type Dashboard } from "./api";

/** Comptes réels (app de bureau) ou fictifs (démo web). Montants du cœur en cents. */
export function useAccounts(): { accounts: Account[]; dash: Dashboard | null; demo: boolean } {
  const [dash, setDash] = useState<Dashboard | null>(null);
  useEffect(() => {
    if (inTauri) desktop.dashboard().then(setDash).catch(() => setDash(null));
  }, []);
  if (!inTauri) return { accounts: mockAccounts, dash: null, demo: true };
  const updated = dash?.last_date ?? new Date().toISOString().slice(0, 10);
  const accounts: Account[] = (dash?.accounts ?? []).map((a) => ({
    id: a.id,
    name: a.name,
    institution: a.institution,
    kind: (a.kind === "loan" ? "mortgage" : a.kind) as AccountKind,
    balance: a.balance / 100,
    updated,
  }));
  return { accounts, dash, demo: false };
}
