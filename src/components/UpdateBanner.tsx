import { useEffect, useState } from "react";
import { inTauri } from "../lib/api";

type Update = { version: string; downloadAndInstall: (cb?: (e: { event: string; data?: { contentLength?: number; chunkLength?: number } }) => void) => Promise<void> };

/** Mise à jour en un clic : l'app télécharge la nouvelle version signée, l'installe et redémarre. */
export default function UpdateBanner() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [state, setState] = useState<"idle" | "busy" | "error">("idle");
  const [progress, setProgress] = useState(0);
  const [err, setErr] = useState("");

  useEffect(() => {
    if (!inTauri) return;
    const run = () =>
      import("@tauri-apps/plugin-updater")
        .then(({ check }) => check())
        .then((u) => u && setUpdate(u as unknown as Update))
        .catch(() => {}); // hors ligne : on réessaie plus tard
    run();
    const t = setInterval(run, 6 * 60 * 60 * 1000);
    return () => clearInterval(t);
  }, []);

  if (!update) return null;
  const install = async () => {
    setState("busy");
    let total = 0, got = 0;
    try {
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data?.contentLength ?? 0;
        if (e.event === "Progress") { got += e.data?.chunkLength ?? 0; if (total) setProgress(Math.round((got / total) * 100)); }
      });
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (e) {
      setErr(String(e));
      setState("error");
    }
  };
  return (
    <div className="banner update">
      <div>
        <b>Nouvelle version {update.version} disponible.</b>{" "}
        {state === "busy" ? `Installation… ${progress ? progress + " %" : ""}` : state === "error" ? `Échec : ${err}` : "Tes données restent en place."}
      </div>
      <button className="btn small primary" disabled={state === "busy"} onClick={install}>Mettre à jour et redémarrer</button>
    </div>
  );
}
