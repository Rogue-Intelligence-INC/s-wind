"""S-wind Studio — desktop front end for the fixed S-wind workflow (`swind pipeline`).

Every run executes the same six gated stages; this program only selects the manifest,
streams the engine output, shows the gate status and opens the produced PDFs.
"""
import json
import os
import pathlib
import queue
import re
import subprocess
import sys
import threading
import tkinter as tk
from tkinter import filedialog, messagebox, ttk

APP = "S-wind Studio"
SETTINGS = pathlib.Path(os.environ.get("APPDATA", pathlib.Path.home())) / "SwindStudio" / "settings.json"
STAGES = [
    ("1 knowledge base", "knowledge base", "Knowledge base: fundamentals + OEIS + Blondle + industry library"),
    ("2 optimisation", "optimisation", "Exhaustive industry optimisation (exact arithmetic, closure)"),
    ("3 baseline", "baseline", "Current practice scored under the same model"),
    ("4 sensitivity", "sensitivity", "Reference case recomputed with every input scaled"),
    ("5 verification", "verification", "Verified / self-loop / full + Voyager derivations"),
    ("6 fit", "fit", "Exhaustive fits on empirical rows"),
    ("7 review track", "review track", "PendingReview, KB JSON + TeX export"),
    ("8 evidence", "evidence", "Evidence package + public evidence annex"),
    ("9 publish", "publish", "Forbidden-term scan, public PDFs, deliverables copy"),
    ("report PDF", "internal report PDF", "Internal pipeline report PDF"),
]
NO_WINDOW = 0x08000000 if os.name == "nt" else 0


def is_root(p: pathlib.Path) -> bool:
    cargo = p / "Cargo.toml"
    return cargo.exists() and 'name = "s-wind-sim"' in cargo.read_text(encoding="utf-8", errors="ignore")


def find_root() -> pathlib.Path | None:
    start = pathlib.Path(sys.executable if getattr(sys, "frozen", False) else __file__).resolve().parent
    for p in [start, *start.parents]:
        if is_root(p):
            return p
    if SETTINGS.exists():
        p = pathlib.Path(json.loads(SETTINGS.read_text(encoding="utf-8")).get("root", ""))
        if is_root(p):
            return p
    return None


def open_path(p: pathlib.Path) -> None:
    if not p.exists():
        messagebox.showwarning(APP, f"Not found yet:\n{p}\n\nRun the project first.")
        return
    os.startfile(str(p))  # noqa: S606 — Windows shell open


def resolve(root: pathlib.Path, rel: str) -> pathlib.Path:
    q = pathlib.Path(rel)
    return (q if q.is_absolute() else root / q).resolve()


class Studio(tk.Tk):
    def __init__(self, root: pathlib.Path):
        super().__init__()
        self.root_dir = root
        self.title(f"{APP} — {root}")
        self.geometry("1180x760")
        self.minsize(980, 620)
        self.q: queue.Queue = queue.Queue()
        self.proc: subprocess.Popen | None = None
        self.manifests: list[pathlib.Path] = []
        self._build_ui()
        self.refresh()
        self.after(100, self._drain)

    # ---------- layout ----------
    def _build_ui(self) -> None:
        style = ttk.Style(self)
        style.configure("Treeview", rowheight=24)
        top = ttk.Frame(self, padding=(10, 8))
        top.pack(fill="x")
        self.engine_lbl = ttk.Label(top, text="")
        self.engine_lbl.pack(side="left")
        ttk.Button(top, text="Build engine", command=self.build_engine).pack(side="right")
        ttk.Button(top, text="Deliverables folder", command=lambda: open_path(self.root_dir.parent / "deliverables")).pack(side="right", padx=6)

        body = ttk.PanedWindow(self, orient="horizontal")
        body.pack(fill="both", expand=True, padx=10, pady=(0, 10))

        left = ttk.Frame(body, padding=4)
        body.add(left, weight=1)
        ttk.Label(left, text="Projects (pipelines/*.json)", font=("Segoe UI", 10, "bold")).pack(anchor="w")
        self.listbox = tk.Listbox(left, height=18, activestyle="dotbox", font=("Segoe UI", 10))
        self.listbox.pack(fill="both", expand=True, pady=4)
        self.listbox.bind("<<ListboxSelect>>", lambda _e: self.show_last_result())
        for text, cmd in [("▶ Run selected", self.run_selected), ("▶▶ Run all", self.run_all), ("■ Stop", self.stop),
                          ("+ New project…", self.new_project), ("Edit manifest", self.edit_manifest), ("Refresh", self.refresh)]:
            ttk.Button(left, text=text, command=cmd).pack(fill="x", pady=2)

        right = ttk.Frame(body, padding=4)
        body.add(right, weight=3)
        self.status_lbl = ttk.Label(right, text="Select a project.", font=("Segoe UI", 11, "bold"))
        self.status_lbl.pack(anchor="w")
        self.tree = ttk.Treeview(right, columns=("gate", "detail"), show="tree headings", height=len(STAGES))
        self.tree.heading("#0", text="Stage")
        self.tree.heading("gate", text="Gate")
        self.tree.heading("detail", text="Detail")
        self.tree.column("#0", width=170, stretch=False)
        self.tree.column("gate", width=70, stretch=False, anchor="center")
        self.tree.column("detail", width=640)
        for tag, color in [("PASS", "#1b7f3a"), ("FAIL", "#b3261e"), ("RUN", "#9a6700"), ("WAIT", "#666666")]:
            self.tree.tag_configure(tag, foreground=color)
        for key, _, desc in STAGES:
            self.tree.insert("", "end", iid=key, text=key, values=("—", desc), tags=("WAIT",))
        self.tree.pack(fill="x", pady=4)

        btns = ttk.Frame(right)
        btns.pack(fill="x", pady=4)
        for text, cmd in [("Open proposal PDF", self.open_public_pdf), ("Open evidence annex", self.open_annex),
                          ("Open internal report PDF", lambda: self.open_out("PIPELINE_REPORT.pdf")),
                          ("Open output folder", lambda: self.open_out("")), ("Open optimiser log", lambda: self.open_out("optimizer_log.txt"))]:
            ttk.Button(btns, text=text, command=cmd).pack(side="left", padx=(0, 6))

        self.log = tk.Text(right, wrap="none", font=("Consolas", 9), bg="#101418", fg="#d6dde3", insertbackground="#d6dde3")
        ysb = ttk.Scrollbar(right, orient="vertical", command=self.log.yview)
        self.log.configure(yscrollcommand=ysb.set)
        ysb.pack(side="right", fill="y")
        self.log.pack(fill="both", expand=True)
        self.log.tag_configure("ok", foreground="#6fdc8c")
        self.log.tag_configure("bad", foreground="#ff8a80")
        self.log.tag_configure("head", foreground="#82cfff")

    # ---------- data ----------
    def engine(self) -> pathlib.Path:
        return self.root_dir / "target" / "release" / ("swind.exe" if os.name == "nt" else "swind")

    def refresh(self) -> None:
        exe = self.engine()
        self.engine_lbl.config(text=f"Engine: {exe}  {'(ready)' if exe.exists() else '(not built — click Build engine)'}")
        self.manifests = sorted((self.root_dir / "pipelines").glob("*.json"))
        self.listbox.delete(0, "end")
        for m in self.manifests:
            try:
                title = json.loads(m.read_text(encoding="utf-8-sig")).get("title", m.stem)
            except json.JSONDecodeError:
                title = f"{m.stem}  [invalid JSON]"
            self.listbox.insert("end", title)

    def selected(self) -> pathlib.Path | None:
        sel = self.listbox.curselection()
        return self.manifests[sel[0]] if sel else None

    def manifest_data(self, m: pathlib.Path | None = None) -> dict | None:
        m = m or self.selected()
        return json.loads(m.read_text(encoding="utf-8-sig")) if m else None

    def out_dir(self) -> pathlib.Path | None:
        d = self.manifest_data()
        return resolve(self.root_dir, d["output_dir"]) if d else None

    def reset_tree(self) -> None:
        for key, _, desc in STAGES:
            self.tree.item(key, values=("—", desc), tags=("WAIT",))

    def show_last_result(self) -> None:
        self.reset_tree()
        out = self.out_dir()
        if not out:
            return
        rm = out / "run_manifest.json"
        if not rm.exists():
            self.status_lbl.config(text="Not run yet.")
            return
        data = json.loads(rm.read_text(encoding="utf-8"))
        for st in data.get("stages", []):
            if self.tree.exists(st["stage"]):
                g = "PASS" if st["ok"] else "FAIL"
                self.tree.item(st["stage"], values=(g, st["detail"]), tags=(g,))
        if (out / "PIPELINE_REPORT.pdf").exists():
            self.tree.item("report PDF", values=("PASS", str(out / "PIPELINE_REPORT.pdf")), tags=("PASS",))
        self.status_lbl.config(text=f"Last result: {data.get('result')}  —  {out}")

    # ---------- actions ----------
    def open_out(self, name: str) -> None:
        out = self.out_dir()
        if out:
            open_path(out / name if name else out)

    def open_public_pdf(self) -> None:
        d = self.manifest_data()
        if not d:
            return
        if not d.get("publish"):
            messagebox.showinfo(APP, "This manifest has no public document (publish section).")
            return
        open_path(resolve(self.root_dir, d["publish"]["pdf"]))

    def open_annex(self) -> None:
        d = self.manifest_data()
        if not d:
            return
        annex = (d.get("evidence") or {}).get("annex")
        if annex:
            open_path(resolve(self.root_dir, annex["pdf"]))
        else:
            self.open_out("EVIDENCE.md")

    def edit_manifest(self) -> None:
        m = self.selected()
        if m:
            open_path(m)

    def run_selected(self) -> None:
        m = self.selected()
        if not m:
            messagebox.showinfo(APP, "Select a project first.")
            return
        self.start([str(self.engine()), "pipeline", str(m)], f"Running {m.name}")

    def run_all(self) -> None:
        self.start([str(self.engine()), "pipeline", str(self.root_dir / "pipelines")], "Running all projects")

    def build_engine(self) -> None:
        cargo = os.environ.get("CARGO") or str(pathlib.Path.home() / ".cargo" / "bin" / "cargo.exe")
        if not pathlib.Path(cargo).exists():
            cargo = "cargo"
        self.start([cargo, "build", "--release", "--bin", "swind"], "Building engine", need_engine=False)

    def stop(self) -> None:
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            self.q.put(("line", "\n[stopped by user]\n"))

    def start(self, cmd: list[str], label: str, need_engine: bool = True) -> None:
        if self.proc and self.proc.poll() is None:
            messagebox.showinfo(APP, "A run is already in progress.")
            return
        if need_engine and not self.engine().exists():
            messagebox.showwarning(APP, "Engine not built. Click 'Build engine' first.")
            return
        self.reset_tree()
        self.log.delete("1.0", "end")
        self.status_lbl.config(text=f"{label}…")
        if need_engine:
            self.tree.item("1 knowledge base", tags=("RUN",), values=("…", "running"))

        def worker() -> None:
            env = dict(os.environ, PYTHONIOENCODING="utf-8")
            self.proc = subprocess.Popen(cmd, cwd=self.root_dir, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                         env=env, creationflags=NO_WINDOW)
            assert self.proc.stdout
            for raw in self.proc.stdout:
                self.q.put(("line", raw.decode("utf-8", errors="replace")))
            self.q.put(("done", self.proc.wait()))

        threading.Thread(target=worker, daemon=True).start()

    def _drain(self) -> None:
        try:
            while True:
                kind, payload = self.q.get_nowait()
                if kind == "line":
                    self._on_line(payload)
                else:
                    self._on_done(payload)
        except queue.Empty:
            pass
        self.after(100, self._drain)

    def _on_line(self, line: str) -> None:
        if line.startswith("[Blondle") or line.startswith(("╔", "║", "╚")) or re.match(r"^\s*(warning|-->|\||= note|= help)", line):
            return
        tag = "ok" if "✓" in line else "bad" if "✗" in line else "head" if line.startswith("==") else None
        self.log.insert("end", line, tag)
        self.log.see("end")
        m = re.match(r"^\s+([✓✗]) ([^:]+): (.*)", line)
        if m:
            mark, name, detail = m.groups()
            for i, (key, prefix, _) in enumerate(STAGES):
                if name.strip() == prefix:
                    g = "PASS" if mark == "✓" else "FAIL"
                    self.tree.item(key, values=(g, detail.strip()), tags=(g,))
                    if i + 1 < len(STAGES) and g == "PASS":
                        nxt = STAGES[i + 1][0]
                        if self.tree.item(nxt, "values")[0] == "—":
                            self.tree.item(nxt, values=("…", "running"), tags=("RUN",))
        if line.startswith("== S-wind pipeline"):
            self.reset_tree()
            self.tree.item("1 knowledge base", tags=("RUN",), values=("…", "running"))
            self.status_lbl.config(text=line.strip("= \n"))

    def _on_done(self, code: int) -> None:
        for key, *_ in STAGES:
            if self.tree.item(key, "values")[0] == "…":
                self.tree.item(key, values=("—", "not reached"), tags=("WAIT",))
        self.refresh()
        self.status_lbl.config(text=("PASS — all gates passed" if code == 0 else f"FAIL (exit {code}) — see log"))

    # ---------- new project ----------
    def new_project(self) -> None:
        dlg = NewProject(self)
        self.wait_window(dlg)
        if not dlg.result:
            return
        pid, title, domain = dlg.result
        try:
            created = scaffold(self.root_dir, pid, title, domain)
        except FileExistsError as e:
            messagebox.showerror(APP, str(e))
            return
        self.refresh()
        idx = next(i for i, m in enumerate(self.manifests) if m.stem == pid)
        self.listbox.selection_clear(0, "end")
        self.listbox.selection_set(idx)
        messagebox.showinfo(APP, "Created:\n\n" + "\n".join(str(c) for c in created) +
                            "\n\nFill the industry library and the optimiser constraints, then Run selected.")


class NewProject(tk.Toplevel):
    def __init__(self, master: tk.Tk):
        super().__init__(master)
        self.title("New project")
        self.resizable(False, False)
        self.result = None
        self.vars = {k: tk.StringVar() for k in ("id", "title", "domain")}
        for r, (k, label) in enumerate([("id", "Project id (snake_case)"), ("title", "Title"), ("domain", "Library domain folder")]):
            ttk.Label(self, text=label).grid(row=r, column=0, sticky="w", padx=10, pady=6)
            ttk.Entry(self, textvariable=self.vars[k], width=46).grid(row=r, column=1, padx=10, pady=6)
        self.vars["domain"].set("engineering")
        ttk.Button(self, text="Create", command=self.ok).grid(row=3, column=1, sticky="e", padx=10, pady=10)
        self.grab_set()

    def ok(self) -> None:
        pid = self.vars["id"].get().strip()
        if not re.fullmatch(r"[a-z][a-z0-9_]{2,40}", pid):
            messagebox.showerror(APP, "Project id: lowercase letters, digits, underscores (3–41 chars).", parent=self)
            return
        self.result = (pid, self.vars["title"].get().strip() or pid, self.vars["domain"].get().strip() or "engineering")
        self.destroy()


OPTIMIZER_TEMPLATE = '''//! Industry exhaustive optimization: {title}
//! Industry library: knowledge_base/{domain}/{pid}.json
//! Replace the illustrative design space, data table and constraints below with the project's own.
//! All feasibility decisions and rankings use EPR exact rational arithmetic.

use s_wind::EPR;

fn r(n: i128, d: i128) -> EPR {{ EPR::from_ratio(n, d) }}

// (option name, capacity, unit cost) — illustrative data table
const OPTIONS: &[(&str, i128, i128)] = &[("A", 10, 100), ("B", 20, 180), ("C", 40, 330)];
const COUNTS: &[i128] = &[1, 2, 3, 4];

fn main() {{
    for (n, cap, cost) in OPTIONS {{
        let unit = r(*cost, *cap);
        println!("data-check {{}}: cost per capacity {{:.3}}", n, unit.to_f64_lossy());
        assert!(*cap > 0 && *cost > 0, "data table inconsistent: {{}}", n);
    }}
    let demand = r(50, 1);
    let declared = (OPTIONS.len() * COUNTS.len()) as u64;
    let mut evaluated = 0u64;
    let mut feasible: Vec<(EPR, String)> = Vec::new();
    for (n, cap, cost) in OPTIONS {{
        for &k in COUNTS {{
            evaluated += 1;
            if r(cap * k, 1) >= demand {{
                feasible.push((r(cost * k, 1), format!("{{}} x{{}}", n, k)));
            }}
        }}
    }}
    println!("\\nExhaustive search: {{}} configurations evaluated (declared {{}}), {{}} feasible", evaluated, declared, feasible.len());
    assert_eq!(evaluated, declared, "closure failed");
    println!("Closure: evaluated == declared space  ✓");
    feasible.sort_by(|a, b| a.0.cmp(&b.0));
    for (i, (c, d)) in feasible.iter().take(5).enumerate() {{
        println!("  #{{}} {{}} cost={{:.2}}", i + 1, d, c.to_f64_lossy());
    }}
    if let Some((c, d)) = feasible.first() {{
        println!("\\nOPTIMUM (proven by exhaustion over the declared space): {{}} @ {{:.2}}, exact = {{}}", d, c.to_f64_lossy(), c);
    }}
}}
'''


def scaffold(root: pathlib.Path, pid: str, title: str, domain: str) -> list[pathlib.Path]:
    lib = root / "knowledge_base" / domain / f"{pid}.json"
    ex = root / "examples" / f"{pid}_optimize.rs"
    man = root / "pipelines" / f"{pid}.json"
    for p in (lib, ex, man):
        if p.exists():
            raise FileExistsError(f"Already exists: {p}")
    lib.parent.mkdir(parents=True, exist_ok=True)
    lib.write_text(json.dumps({"domain": title, "formulas": [{
        "id": "EXAMPLE_CAPACITY", "name": "Capacity constraint", "latex": "k\\,c \\ge D",
        "variables": {"k": "Count", "c": "Unit capacity", "D": "Demand"}, "source": "Replace with the governing standard"}]},
        indent=2, ensure_ascii=False), encoding="utf-8")
    ex.write_text(OPTIMIZER_TEMPLATE.format(title=title, domain=domain, pid=pid), encoding="utf-8")
    man.write_text(json.dumps({
        "project": pid, "title": title, "output_dir": f"../{pid}/swind_run",
        "libraries": [f"knowledge_base/{domain}/{pid}.json"],
        "optimizer": {"example": f"{pid}_optimize"},
        "verify": [{"name": "linear_check", "sequence": "80,160,240,320,400,480", "expect": "80·n"}],
    }, indent=2, ensure_ascii=False), encoding="utf-8")
    return [lib, ex, man]


def main() -> None:
    root = find_root()
    if root is None:
        tk.Tk().withdraw()
        picked = filedialog.askdirectory(title="Select the s-wind repository folder (contains Cargo.toml)")
        if not picked or not is_root(pathlib.Path(picked)):
            messagebox.showerror(APP, "Not an s-wind repository.")
            return
        root = pathlib.Path(picked)
        SETTINGS.parent.mkdir(parents=True, exist_ok=True)
        SETTINGS.write_text(json.dumps({"root": str(root)}), encoding="utf-8")
    Studio(root).mainloop()


if __name__ == "__main__":
    main()
