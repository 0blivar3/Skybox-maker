import { useMemo, useState } from "react";
import { Activity, Aperture, Box, ChevronDown, ChevronRight, CircleHelp, Cloud, Command, Download, FileImage, FolderOpen, ImagePlus, Layers3, Maximize2, MoreHorizontal, PanelLeftClose, PanelRightClose, Plus, RotateCcw, Save, Search, Settings2, ShieldCheck, SlidersHorizontal, Sparkles, Sun, Upload } from "lucide-react";
import SkyboxViewport from "./components/SkyboxViewport";
import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";

type Asset = { id: string; path: string; name: string; url: string; width: number; height: number; size: number; type: string };
type ImageInfo = { path: string; format: string; width: number; height: number; fileSize: number; hasAlpha: boolean; aspectRatio: number };
type SkyProject = { schemaVersion: number; id: string; name: string; assets: string[]; activeAsset: string | null };
const formatBytes = (bytes: number) => bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(2)} MB`;

export default function App() {
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [projectName, setProjectName] = useState("Untitled Project");
  const [projectId, setProjectId] = useState(() => crypto.randomUUID());
  const [assets, setAssets] = useState<Asset[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [tab, setTab] = useState("Environment");
  const [view, setView] = useState<"panorama" | "preview">("panorama");
  const [leftOpen, setLeftOpen] = useState(true);
  const [rightOpen, setRightOpen] = useState(true);
  const [query, setQuery] = useState("");
  const [exposure, setExposure] = useState(0);
  const [status, setStatus] = useState("Ready");
  const active = assets.find(asset => asset.id === activeId) ?? null;
  const filtered = useMemo(() => assets.filter(asset => asset.name.toLowerCase().includes(query.toLowerCase())), [assets, query]);

  const loadAsset = async (path: string): Promise<Asset> => {
    const info = await invoke<ImageInfo>("inspect_image", { path });
    const bytes = await readFile(path);
    const extension = path.split(".").pop()?.toLowerCase() ?? "";
    const mime = extension === "jpg" || extension === "jpeg" ? "image/jpeg" : extension === "webp" ? "image/webp" : extension === "png" ? "image/png" : "application/octet-stream";
    const blob = new Blob([bytes.buffer as ArrayBuffer], { type: mime });
    let url = "";
    if (mime !== "application/octet-stream") {
      const candidate = URL.createObjectURL(blob);
      const canPreview = await new Promise<boolean>(resolve => {
        const image = new Image();
        image.onload = () => resolve(true);
        image.onerror = () => resolve(false);
        image.src = candidate;
      });
      if (canPreview) url = candidate;
      else URL.revokeObjectURL(candidate);
    }
    return {
      id: path, path, name: path.split(/[\\/]/).pop() ?? path, url,
      width: info.width, height: info.height, size: info.fileSize, type: info.format.toUpperCase()
    };
  };

  const openImport = async () => {
    try {
      const selected = await openDialog({
        multiple: true,
        directory: false,
        filters: [{ name: "Supported images", extensions: ["png", "jpg", "jpeg", "webp"] }]
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      const results = await Promise.allSettled(paths.map(loadAsset));
      const imported = results.filter((result): result is PromiseFulfilledResult<Asset> => result.status === "fulfilled").map(result => result.value);
      const failures = results.length - imported.length;
      setAssets(current => [...current, ...imported]);
      setActiveId(current => current ?? imported[0]?.id ?? null);
      setStatus(failures ? \`Imported \${imported.length}; failed \${failures}\` : \`Imported \${imported.length} asset(s)\`);
    } catch (error) {
      setStatus(\`Import failed: \${String(error)}\`);
    }
  };

  const saveProject = async () => {
    try {
      let target = projectPath;
      if (!target) {
        target = await saveDialog({
          defaultPath: \`\${projectName.replace(/[^\\w -]/g, "_")}.skyproj\`,
          filters: [{ name: "Skybox Studio Project", extensions: ["skyproj"] }]
        });
      }
      if (!target) return;
      const project: SkyProject = {
        schemaVersion: 1, id: projectId, name: projectName,
        assets: assets.map(asset => asset.path), activeAsset: active?.path ?? null
      };
      await invoke("save_project", { path: target, project });
      setProjectPath(target);
      setStatus("Project saved");
    } catch (error) {
      setStatus(\`Save failed: \${String(error)}\`);
    }
  };

  const openProject = async () => {
    try {
      const selected = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: "Skybox Studio Project", extensions: ["skyproj"] }]
      });
      if (!selected || Array.isArray(selected)) return;
      const project = await invoke<SkyProject>("read_project", { path: selected });
      const loaded = await Promise.allSettled(project.assets.map(loadAsset));
      const restored = loaded.filter((result): result is PromiseFulfilledResult<Asset> => result.status === "fulfilled").map(result => result.value);
      setAssets(restored);
      setActiveId(restored.find(asset => asset.path === project.activeAsset)?.id ?? restored[0]?.id ?? null);
      setProjectPath(selected);
      setProjectName(project.name);
      setProjectId(project.id);
      setStatus(loaded.length === restored.length ? "Project opened" : \`Project opened; \${loaded.length - restored.length} asset(s) missing\`);
    } catch (error) {
      setStatus(\`Open failed: \${String(error)}\`);
    }
  };

  const newProject = async () => {
    if (assets.length && !window.confirm("Create a new project? Unsaved changes in this session will be discarded.")) return;
    setAssets(current => { current.forEach(asset => { if (asset.url) URL.revokeObjectURL(asset.url); }); return []; });
    setActiveId(null);
    setProjectPath(null);
    setProjectName("Untitled Project");
    setProjectId(crypto.randomUUID());
    setStatus("New project");
  };

  const removeAsset = (id: string) => {
    const target = assets.find(asset => asset.id === id);
    if (target?.url) URL.revokeObjectURL(target.url);
    setAssets(current => current.filter(asset => asset.id !== id));
    if (activeId === id) setActiveId(assets.find(asset => asset.id !== id)?.id ?? null);
    setStatus("Asset removed from session");
  };

  return <div className="app-shell">
    <header className="topbar">
      <div className="brand"><div className="brand-mark"><Aperture size={19}/></div><span>SKYBOX <b>STUDIO</b></span><span className="version">0.1.0</span></div>
      <nav className="main-menu"><button onClick={newProject}>New</button><button onClick={openProject}>Open</button><button disabled title="Edit menu is not implemented yet">Edit <ChevronDown size={12}/></button><button disabled title="View menu is not implemented yet">View <ChevronDown size={12}/></button><button disabled title="Tools menu is not implemented yet">Tools <ChevronDown size={12}/></button><button disabled title="Help menu is not implemented yet">Help <ChevronDown size={12}/></button></nav>
      <div className="top-actions"><span className="project-name"><span className="unsaved-dot"/>{projectName}</span><button className="icon-button" title="Save project" onClick={saveProject}><Save size={16}/></button><button className="icon-button" title="Settings"><Settings2 size={16}/></button><button className="help-button"><CircleHelp size={15}/> Help</button></div>
    </header>

    <div className="toolbar">
      <div className="toolbar-group"><button className="tool-button active"><Box size={15}/> Scene</button><button className="tool-button" onClick={openImport}><ImagePlus size={15}/> Import</button><button className="tool-button" onClick={() => setStatus("Export pipeline is planned for a later milestone")}><Download size={15}/> Export</button></div>
      <div className="toolbar-divider"/>
      <div className="toolbar-group"><button className="tool-button" onClick={() => setStatus("Nothing to undo")}><RotateCcw size={14}/> Undo</button><button className="tool-button disabled"><RotateCcw size={14} className="flip-icon"/> Redo</button></div>
      <div className="toolbar-spacer"/>
      <div className="toolbar-group"><span className="toolbar-label">WORKSPACE</span><button className="workspace-select">Environment <ChevronDown size={13}/></button></div>
    </div>

    <div className="workspace">
      {leftOpen && <aside className="left-panel panel">
        <div className="panel-heading"><div><span className="eyebrow">WORKSPACE</span><h2>Project</h2></div><button className="subtle-icon" title="Collapse panel" onClick={() => setLeftOpen(false)}><PanelLeftClose size={15}/></button></div>
        <div className="project-card"><div className="project-icon"><Layers3 size={17}/></div><div><strong>{projectName}</strong><small>{projectPath ?? "Local session · Not saved"}</small></div><MoreHorizontal size={16}/></div>
        <div className="section-heading"><span>ASSETS <i>{assets.length}</i></span><button className="subtle-icon" onClick={openImport} title="Add assets"><Plus size={15}/></button></div>
        <div className="search-box"><Search size={14}/><input value={query} onChange={e => setQuery(e.target.value)} placeholder="Search assets..."/></div>
        <div className="asset-list">
          {filtered.map(asset => <div key={asset.id} role="button" tabIndex={0} className={`asset-row ${activeId === asset.id ? "selected" : ""}`} onClick={() => setActiveId(asset.id)} onKeyDown={e => { if (e.key === "Enter" || e.key === " ") setActiveId(asset.id); }}>
            <div className="asset-thumb">{asset.url ? <img src={asset.url} alt=""/> : <FileImage size={18}/>}</div>
            <div className="asset-info"><strong>{asset.name}</strong><small>{asset.width} × {asset.height} · {asset.type}</small></div>
            <button className="asset-remove" title="Remove asset" onClick={e => {e.stopPropagation();removeAsset(asset.id);}}>×</button>
          </div>)}
          {filtered.length === 0 && <div className="empty-assets"><div className="empty-icon"><FolderOpen size={21}/></div><strong>{assets.length ? "No matching assets" : "No assets yet"}</strong><span>Import a panorama or environment image to get started.</span><button className="primary-button compact" onClick={openImport}><Upload size={14}/> Import images</button></div>}
        </div>
        <div className="panel-footer"><span className="status-led"/> Asset browser <span className="footer-muted">{assets.length} items</span></div>
      </aside>}

      <main className="center-panel">
        <div className="center-tabs"><div className="tab-list"><button className="active"><Aperture size={14}/> Viewport <span className="tab-close">×</span></button><button onClick={() => setStatus("Asset inspector is available in the next milestone")}><SlidersHorizontal size={14}/> Inspector</button></div><div className="center-tab-actions"><button className="subtle-icon" onClick={() => setLeftOpen(!leftOpen)} title="Toggle project panel"><PanelLeftClose size={15}/></button><button className="subtle-icon" onClick={() => setRightOpen(!rightOpen)} title="Toggle properties panel"><PanelRightClose size={15}/></button><button className="subtle-icon" title="Maximize viewport"><Maximize2 size={15}/></button></div></div>
        <div className="viewport-toolbar"><div className="viewport-mode"><button className={view === "panorama" ? "active" : ""} onClick={() => setView("panorama")}>360° Panorama</button><button disabled title="Environment lighting preview is planned" className="disabled">Environment (planned)</button></div><div className="viewport-tools"><span className="live-indicator"/> LIVE PREVIEW <span className="toolbar-divider-small"/> <button title="Viewport options"><MoreHorizontal size={16}/></button></div></div>
        <div className="viewport-area">
          {active?.url ? <SkyboxViewport imageUrl={active.url} mode={view}/> : <div className="viewport-empty"><div className="empty-orbit"><div className="orbit-ring"/><Aperture size={36}/></div><h2>Your environment starts here</h2><p>Import an equirectangular panorama to explore it in an interactive 360° viewport.</p><button className="primary-button" onClick={openImport}><ImagePlus size={15}/> Import environment</button><span className="supported-formats">PNG · JPEG · WEBP · TIFF / HDR / EXR coming</span></div>}
          <div className="viewport-overlay top-left"><span className="overlay-dot"/>{active ? "PANORAMA VIEW" : "NO ENVIRONMENT LOADED"}</div>
          {active && <div className="viewport-overlay bottom-left">{active.width} × {active.height} <span>·</span> {active.type}</div>}
          <div className="viewport-overlay bottom-right">DRAG TO LOOK <span>·</span> SCROLL TO ZOOM</div>
        </div>
        <div className="timeline-bar"><div className="timeline-left"><Activity size={14}/><span>DIAGNOSTICS</span><span className="diagnostic-neutral">Awaiting analysis</span></div><div className="timeline-right"><span>GPU VIEWPORT</span><span className="gpu-dot"/> <span>READY</span></div></div>
      </main>

      {rightOpen && <aside className="right-panel panel">
        <div className="panel-heading"><div><span className="eyebrow">INSPECTOR</span><h2>Properties</h2></div><button className="subtle-icon" onClick={() => setRightOpen(false)} title="Collapse panel"><PanelRightClose size={15}/></button></div>
        <div className="inspector-tabs"><button className={tab === "Environment" ? "active" : ""} onClick={() => setTab("Environment")}><Sun size={14}/> Environment</button><button className={tab === "Image" ? "active" : ""} onClick={() => setTab("Image")}><FileImage size={14}/> Image</button></div>
        {tab === "Environment" ? <>
          <div className="property-section"><div className="property-title"><span>DISPLAY</span><ChevronDown size={13}/></div><label className="field-label">Projection</label><div className="select-field">Equirectangular <ChevronDown size={14}/></div><label className="field-label">View mode</label><div className="segmented"><button className={view === "panorama" ? "selected" : ""} onClick={() => setView("panorama")}>360°</button><button className={view === "preview" ? "selected" : ""} onClick={() => setView("preview")}>Sphere</button></div></div>
          <div className="property-section"><div className="property-title"><span>COLOR & EXPOSURE</span><ChevronDown size={13}/></div><div className="slider-label"><label>Exposure</label><output>{exposure.toFixed(1)} EV</output></div><input className="range" type="range" min="-5" max="5" step=".1" value={exposure} disabled title="Exposure processing is not implemented yet" onChange={e => setExposure(Number(e.target.value))}/><div className="range-ends"><span>-5 EV</span><span>+5 EV</span></div><div className="disabled-note">Color adjustments will be applied in the non-destructive processing pipeline.</div></div>
          <div className="property-section"><div className="property-title"><span>ENVIRONMENT LIGHTING</span><ChevronDown size={13}/></div><div className="feature-row"><div className="feature-icon"><Sparkles size={15}/></div><div><strong>HDRI lighting</strong><small>Light from environment map</small></div><span className="coming-tag">PLANNED</span></div><div className="feature-row"><div className="feature-icon"><Cloud size={15}/></div><div><strong>Atmosphere</strong><small>Procedural sky contribution</small></div><span className="coming-tag">PLANNED</span></div></div>
        </> : <div className="property-section">
          <div className="property-title"><span>ASSET INFORMATION</span><ChevronDown size={13}/></div>
          {active ? <><div className="metadata-preview">{active.url && <img src={active.url} alt="Preview"/>}</div><div className="metadata-grid"><span>Filename</span><b>{active.name}</b><span>Dimensions</span><b>{active.width} × {active.height}</b><span>File size</span><b>{formatBytes(active.size)}</b><span>Format</span><b>{active.type}</b><span>Aspect ratio</span><b>{active.width && active.height ? (active.width / active.height).toFixed(3) : "Unknown"}</b><span>Projection</span><b>Unverified</b><span>Color space</span><b>Unknown</b></div></> : <div className="inspector-empty">Select an asset to inspect its properties.</div>}
        </div>}
        <div className="right-bottom"><div className="compat-card"><div className="compat-icon"><ShieldCheck size={16}/></div><div><strong>Skybox Validator</strong><small>Run technical checks on your asset.</small></div><span className="coming-tag">PLANNED</span></div><button className="outline-button" onClick={() => setStatus("Validation engine is not implemented yet")}>Open validator <ChevronRight size={14}/></button></div>
      </aside>}
    </div>

    <footer className="statusbar"><div><span className="status-led"/> {status}</div><div className="status-center">SKYBOX STUDIO <span>·</span> DEVELOPMENT BUILD</div><div><Command size={12}/> SHORTCUTS <span className="status-separator">|</span> {active ? active.name : "No active asset"}</div></footer>

  </div>;
}