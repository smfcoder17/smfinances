// Données fictives pour le prototype. Aucune donnée réelle.

export type AccountKind = "chequing" | "savings" | "credit_card" | "mortgage" | "investment";

export interface Account {
  id: string;
  name: string;
  institution: string;
  kind: AccountKind;
  balance: number;
  updated: string;
}

export const accounts: Account[] = [
  { id: "dj-cheq", name: "Compte courant", institution: "Banque Nord", kind: "chequing", balance: 4812.35, updated: "2026-11-01" },
  { id: "dj-sav", name: "Épargne", institution: "Banque Nord", kind: "savings", balance: 6250, updated: "2026-11-01" },
  { id: "rbc-cheq", name: "Compte courant", institution: "Banque Ouest", kind: "chequing", balance: 1140.22, updated: "2026-11-02" },
  { id: "dj-visa", name: "Visa", institution: "Banque Nord", kind: "credit_card", balance: 1284.1, updated: "2026-11-01" },
  { id: "rbc-mc", name: "Mastercard", institution: "Banque Ouest", kind: "credit_card", balance: 312.45, updated: "2026-11-02" },
  { id: "rbc-hyp", name: "Prêt hypothécaire", institution: "Banque Ouest", kind: "mortgage", balance: 214500, updated: "2026-11-02" },
  { id: "celi", name: "CELI", institution: "Banque Nord", kind: "investment", balance: 9880, updated: "2026-10-31" },
  { id: "reer", name: "REER collectif", institution: "Assureur Sud", kind: "investment", balance: 14300, updated: "2026-09-30" },
];

export const kindLabel: Record<AccountKind, string> = {
  chequing: "Comptes courants",
  savings: "Épargne",
  credit_card: "Cartes de crédit",
  mortgage: "Prêts et hypothèque",
  investment: "Placements",
};

export const isLiability = (k: AccountKind) => k === "credit_card" || k === "mortgage";

export const months = ["juin", "juil.", "août", "sept.", "oct.", "nov."];
export const monthlySpending = [6420, 6810, 6590, 6930, 6710, 6884];
export const monthlyIncome = [7200, 7200, 7350, 7200, 7200, 7310];

export const categories: { name: string; amount: number; last: number; history: number[] }[] = [
  { name: "Logement", amount: 2140, last: 2140, history: [2140, 2140, 2140, 2140, 2140, 2140] },
  { name: "Épicerie", amount: 612, last: 574, history: [590, 640, 601, 655, 574, 612] },
  { name: "Services (électricité, internet)", amount: 498, last: 455, history: [402, 388, 395, 430, 455, 498] },
  { name: "Transport", amount: 384, last: 412, history: [350, 420, 398, 401, 412, 384] },
  { name: "Restaurants", amount: 238, last: 196, history: [180, 260, 214, 233, 196, 238] },
  { name: "Abonnements", amount: 146, last: 146, history: [121, 121, 146, 146, 146, 146] },
  { name: "Autres", amount: 2866, last: 2787, history: [2647, 2841, 2696, 2925, 2787, 2866] },
];

export type SubStatus = "keep" | "review" | "cancel";
export interface Subscription {
  id: string;
  name: string;
  amount: number;
  cadence: "mensuel" | "annuel";
  source: "transactions" | "courriel" | "les deux";
  account: string;
  lastUse: string;
  status: SubStatus;
  hint?: string;
}

export const subscriptions: Subscription[] = [
  { id: "s1", name: "Gym Énergie", amount: 54.99, cadence: "mensuel", source: "transactions", account: "Visa Banque Nord", lastUse: "il y a 3 mois", status: "review", hint: "Aucune visite depuis août" },
  { id: "s2", name: "Adobe Creative Cloud", amount: 29.99, cadence: "mensuel", source: "les deux", account: "Mastercard Banque Ouest", lastUse: "il y a 5 mois", status: "cancel", hint: "Pas utilisé depuis juin" },
  { id: "s3", name: "Netflix", amount: 16.99, cadence: "mensuel", source: "les deux", account: "Visa Banque Nord", lastUse: "cette semaine", status: "keep" },
  { id: "s4", name: "Disney+", amount: 14.99, cadence: "mensuel", source: "courriel", account: "Visa Banque Nord", lastUse: "il y a 4 mois", status: "review", hint: "Doublon possible avec Netflix" },
  { id: "s5", name: "Spotify", amount: 12.99, cadence: "mensuel", source: "transactions", account: "Mastercard Banque Ouest", lastUse: "aujourd'hui", status: "keep" },
  { id: "s6", name: "Amazon Prime", amount: 139, cadence: "annuel", source: "les deux", account: "Visa Banque Nord", lastUse: "ce mois-ci", status: "keep", hint: "Renouvellement le 21 nov. 2027" },
  { id: "s7", name: "Stockage infonuagique", amount: 3.99, cadence: "mensuel", source: "courriel", account: "Mastercard Banque Ouest", lastUse: "il y a 6 mois", status: "keep", hint: "Aucun fichier ajouté depuis juin" },
];

export const monthlyCost = (s: Subscription) => (s.cadence === "annuel" ? s.amount / 12 : s.amount);

export interface Goal {
  id: string;
  name: string;
  target: number;
  current: number;
  deadline: string;
}

export const goals: Goal[] = [
  { id: "g1", name: "Fonds d'urgence", target: 5000, current: 3250, deadline: "juin 2027" },
  { id: "g2", name: "Rembourser la Visa", target: 1284.1, current: 0, deadline: "mars 2027" },
  { id: "g3", name: "Voyage d'été", target: 2500, current: 600, deadline: "juillet 2027" },
];

export interface Bank {
  id: string;
  name: string;
  domain: string;
  accounts: number;
  lastStatement: string;
  recipe: "prête" | "à vérifier";
}

export const banks: Bank[] = [
  { id: "banquenord", name: "Banque Nord", domain: "banquenord.example", accounts: 4, lastStatement: "octobre 2026", recipe: "prête" },
  { id: "banqueouest", name: "Banque Ouest", domain: "banqueouest.example", accounts: 3, lastStatement: "octobre 2026", recipe: "prête" },
  { id: "assureursud", name: "Assureur Sud", domain: "assureursud.example", accounts: 1, lastStatement: "septembre 2026", recipe: "à vérifier" },
];

export interface Txn {
  id: string;
  date: string;
  account: string;
  amount: number;
  /** Libellé brut : reste dans le coffre, jamais envoyé. */
  raw: string;
  category: string | null;
  source?: "règle" | "toi" | "IA";
}

export const CATEGORIES = [
  "Revenus", "Logement", "Épicerie", "Restaurants", "Transport", "Services", "Abonnements",
  "Santé", "Magasinage", "Loisirs", "Transferts", "Frais bancaires", "Impôts et taxes", "Autres",
];

export const transactions: Txn[] = [
  { id: "t1", date: "2026-11-01", account: "Banque Nord · Courant", amount: 2600, raw: "PAIE EMPLOYEUR INC DEPOT DIRECT", category: null },
  { id: "t2", date: "2026-11-01", account: "Banque Ouest · Courant", amount: -1450.32, raw: "HYPOTHEQUE BANQUE OUEST PRET 0045-118822", category: null },
  { id: "t3", date: "2026-11-02", account: "Visa Banque Nord", amount: -87.3, raw: "IGA EXTRA MONTREAL QC", category: null },
  { id: "t4", date: "2026-11-03", account: "Visa Banque Nord", amount: -16.99, raw: "NETFLIX.COM 866-579-7172 CA", category: null },
  { id: "t5", date: "2026-11-04", account: "Mastercard Banque Ouest", amount: -62.1, raw: "PETRO-CANADA 98012 LAVAL", category: null },
  { id: "t6", date: "2026-11-05", account: "Banque Nord · Courant", amount: 450, raw: "Virement Interac de Marie Exemple réf. 81234-5678901", category: null },
  { id: "t7", date: "2026-11-06", account: "Visa Banque Nord", amount: -23.45, raw: "TIM HORTONS #2231", category: null },
  { id: "t8", date: "2026-11-08", account: "Mastercard Banque Ouest", amount: -48.75, raw: "LIBRAIRIE DU NORD 4411", category: null },
  { id: "t9", date: "2026-11-09", account: "Banque Ouest · Courant", amount: -138.4, raw: "HYDRO-QUEBEC FACTURE 299 004 512 887", category: null },
  { id: "t10", date: "2026-11-11", account: "Visa Banque Nord", amount: -54.99, raw: "GYM ENERGIE ABONNEMENT", category: null },
  { id: "t11", date: "2026-11-12", account: "Mastercard Banque Ouest", amount: -36.2, raw: "BOUTIQUE PLEIN AIR ZED", category: null },
  { id: "t12", date: "2026-11-14", account: "Visa Banque Nord", amount: -18.6, raw: "JEAN COUTU 112", category: null },
  { id: "t13", date: "2026-11-15", account: "Banque Nord · Courant", amount: 900, raw: "Virement Interac de LOCATAIRE A — loyer déc.", category: null },
  { id: "t14", date: "2026-11-16", account: "Mastercard Banque Ouest", amount: -12.99, raw: "SPOTIFY P2D4F8 STOCKHOLM", category: null },
  { id: "t15", date: "2026-11-18", account: "Visa Banque Nord", amount: -74.0, raw: "RESTO LE CHALET 0090", category: null },
  { id: "t16", date: "2026-11-20", account: "Banque Ouest · Courant", amount: -3.5, raw: "FRAIS MENSUELS COMPTE", category: null },
];
