import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

type Drive = {
  letter: string;
  label: string;
  filesystem: string;
  kind: string;
  total_bytes: number;
  free_bytes: number;
};

type IntegrityStatus = {
  valid: boolean;
  message: string;
  checked_files: string[];
};

const formatBytes = (bytes: number) => {
  if (!bytes) return "0 GB";
  const gigabytes = bytes / 1024 / 1024 / 1024;
  return `${gigabytes.toFixed(gigabytes >= 10 ? 0 : 1)} GB`;
};

export default function App() {
  const [drives, setDrives] = useState<Drive[]>([]);
  const [integrity, setIntegrity] = useState<IntegrityStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(true);

  useEffect(() => {
    Promise.all([
      invoke<Drive[]>("get_system_drives"),
      invoke<IntegrityStatus>("check_companion_integrity"),
    ])
      .then(([driveResult, integrityResult]) => {
        setDrives(driveResult);
        setIntegrity(integrityResult);
      })
      .catch((reason) => setError(String(reason)))
      .finally(() => setBusy(false));
  }, []);

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand">S<span>XD</span></div>
        <nav>
          <button className="active">Overview</button>
          <button disabled>Stacks</button>
          <button disabled>Large files</button>
          <button disabled>Duplicates</button>
        </nav>
        <button
          className="windows-button"
          onClick={() => invoke("restore_windows_shell").catch((reason) => setError(String(reason)))}
        >
          Return to Windows OS
        </button>
      </aside>

      <section className="content">
        <header>
          <div>
            <p className="eyebrow">StorageXD OS</p>
            <h1>Storage overview</h1>
          </div>
          <div className={`integrity ${integrity?.valid ? "valid" : ""}`}>
            {busy ? "Checking integrity" : integrity?.valid ? "Protected" : "Integrity issue"}
          </div>
        </header>

        {error && <div className="notice error">{error}</div>}
        {!error && integrity && !integrity.valid && (
          <div className="notice">{integrity.message}</div>
        )}

        <div className="drive-grid">
          {drives.map((drive) => {
            const used = Math.max(0, drive.total_bytes - drive.free_bytes);
            const percent = drive.total_bytes ? Math.round((used / drive.total_bytes) * 100) : 0;
            return (
              <article className="drive-card" key={drive.letter}>
                <div className="drive-heading">
                  <span className="drive-icon">{drive.letter}</span>
                  <div>
                    <h2>{drive.label || drive.letter}</h2>
                    <p>{drive.filesystem} · {drive.kind}</p>
                  </div>
                </div>
                <div className="meter">
                  <span style={{ width: `${percent}%` }} />
                </div>
                <div className="drive-meta">
                  <strong>{percent}% used</strong>
                  <span>{formatBytes(drive.free_bytes)} free of {formatBytes(drive.total_bytes)}</span>
                </div>
              </article>
            );
          })}
        </div>
      </section>
    </main>
  );
}
