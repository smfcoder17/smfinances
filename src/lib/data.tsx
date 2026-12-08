import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import * as mock from "../data/mock";
import type { Goal, Subscription } from "../data/mock";
import { desktop, inTauri, type Dashboard, type Profile } from "./api";

/** Données affichées : les tiennes dans l'app de bureau, des exemples inventés dans la démo web. */
export interface Data {
  demo: boolean;
  loaded: boolean;
  /** Vrai dès qu'au moins une transaction est dans le coffre (ou en démo). */
  hasData: boolean;
  months: string[];
  monthlySpending: number[];
  monthlyIncome: number[];
  categories: { name: string; amount: number; last: number; history: number[] }[];
  goals: Goal[];
  subs: Subscription[];
  reload: () => Promise<void>;
}

const MONTHS = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
const label = (ym: string) => MONTHS[Number(ym.slice(5, 7)) - 1] ?? ym;
const dollars = (c: number) => Math.round(c) / 100;

const DEMO: Omit<Data, "reload"> = {
  demo: true, loaded: true, hasData: true,
  months: mock.months, monthlySpending: mock.monthlySpending, monthlyIncome: mock.monthlyIncome,
  categories: mock.categories, goals: mock.goals, subs: mock.subscriptions,
};

const EMPTY: Omit<Data, "reload"> = {
  demo: false, loaded: false, hasData: false,
  months: [], monthlySpending: [], monthlyIncome: [], categories: [], goals: [], subs: [],
};

function fromDesktop(d: Dashboard, p: Profile | null): Omit<Data, "reload"> {
  const last6 = d.months.slice(-6);
  return {
    demo: false,
    loaded: true,
    hasData: d.transactions > 0,
    months: last6.map((m) => label(m.month)),
    monthlySpending: last6.map((m) => dollars(m.spending)),
    monthlyIncome: last6.map((m) => dollars(m.income)),
    categories: d.categories.map((c) => ({
      name: c.name,
      amount: dollars(c.amount),
      last: dollars(c.history.at(-2) ?? 0),
      history: c.history.map(dollars),
    })),
    goals: (p?.goals ?? []).map((g, i) => ({ id: `g${i}`, name: g.name, target: g.target, current: 0, deadline: g.deadline })),
    subs: d.recurring.map((r, i) => ({
      id: `r${i}`,
      name: r.merchant,
      amount: dollars(r.amount),
      cadence: r.cadence === "yearly" ? "annuel" : "mensuel",
      source: "transactions",
      account: "",
      lastUse: `dernier paiement le ${r.last_date}`,
      status: "review",
    })),
  };
}

const Ctx = createContext<Data>({ ...DEMO, reload: async () => {} });

export function DataProvider({ children }: { children: ReactNode }) {
  const [data, setData] = useState<Omit<Data, "reload">>(inTauri ? EMPTY : DEMO);
  const reload = useCallback(async () => {
    if (!inTauri) return;
    const [d, p] = await Promise.all([desktop.dashboard(), desktop.profile().catch(() => null)]);
    setData(fromDesktop(d, p));
  }, []);
  useEffect(() => { reload().catch(() => setData({ ...EMPTY, loaded: true })); }, [reload]);
  return <Ctx.Provider value={{ ...data, reload }}>{children}</Ctx.Provider>;
}

export const useData = () => useContext(Ctx);
