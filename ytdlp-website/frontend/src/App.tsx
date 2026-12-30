import { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  AudioLines,
  CheckCircle2,
  Download,
  Film,
  Image as ImageIcon,
  ListPlus,
  Loader2,
  Search,
  Settings2,
  Terminal,
  Trash2,
  X,
  XCircle,
  Zap,
} from "lucide-react";
import type {
  AudioOptions,
  CommonOptions,
  HealthResponse,
  ImageOptions,
  InspectResponse,
  JobEvent,
  MediaMode,
  VideoOptions,
} from "./types";

const API_BASE = import.meta.env.VITE_API_BASE || "";

interface QueueJob {
  id: string;
  url: string;
  title: string;
  mode: MediaMode;
  status: string;
  commandPreview: string;
  progress: {
    percent: number;
    speed: string;
    eta: string;
    downloaded: string;
    total: string;
  };
  logs: string[];
  showLogs: boolean;
  completedFile: { filename: string; size_bytes: number } | null;
  error: string | null;
}

function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(val >= 100 ? 0 : 1)} ${units[idx]}`;
}

function formatDuration(sec: number | null | undefined): string {
  if (!sec || sec <= 0) return "—";
  const s = Math.floor(sec % 60);
  const m = Math.floor((sec / 60) % 60);
  const h = Math.floor(sec / 3600);
  return h > 0
    ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`
    : `${m}:${String(s).padStart(2, "0")}`;
}

export default function App() {
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [url, setUrl] = useState("");
  const [flatPlaylist, setFlatPlaylist] = useState(true);
  const [inspecting, setInspecting] = useState(false);
  const [inspectError, setInspectError] = useState<string | null>(null);
  const [media, setMedia] = useState<InspectResponse | null>(null);

  const [mode, setMode] = useState<MediaMode>("video");

  const [videoOpts, setVideoOpts] = useState<VideoOptions>({
    quality: "1080",
    format_id: null,
    container: "mp4",
    codec_pref: null,
    write_subs: false,
    write_auto_subs: false,
    embed_subs: false,
    sub_lang: "en",
    sub_format: "srt",
    sponsorblock_remove: null,
  });

  const [audioOpts, setAudioOpts] = useState<AudioOptions>({
    format: "mp3",
    quality: "192K",
    embed_thumbnail: true,
    add_metadata: true,
  });

  const [imageOpts, setImageOpts] = useState<ImageOptions>({
    mode: "thumbnail",
    convert_format: "jpg",
    frame_timestamp: "00:00:05",
  });

  const [commonOpts, setCommonOpts] = useState<CommonOptions>({
    playlist_mode: "single",
    playlist_items: null,
    download_sections: null,
    rate_limit: null,
    use_aria2c: false,
    restrict_filenames: true,
    proxy: null,
  });

  const [showAdvanced, setShowAdvanced] = useState(false);
  const [jobs, setJobs] = useState<QueueJob[]>([]);
  const [queueError, setQueueError] = useState<string | null>(null);

  const sseMapRef = useRef<Map<string, EventSource>>(new Map());

  useEffect(() => {
    const loadHealth = async () => {
      try {
        const res = await fetch(`${API_BASE}/api/health`);
        if (res.ok) setHealth(await res.json());
      } catch {
        setHealth(null);
      }
    };
    loadHealth();
    const t = setInterval(loadHealth, 10000);
    return () => clearInterval(t);
  }, []);

  useEffect(() => {
    const map = sseMapRef.current;
    return () => {
      map.forEach((es) => es.close());
      map.clear();
    };
  }, []);

  const videoFormats = useMemo(
    () =>
      (media?.formats || [])
        .filter((f) => f.vcodec !== "none" || f.acodec !== "none")
        .slice()
        .reverse(),
    [media]
  );

  const activeJobCount = useMemo(
    () =>
      jobs.filter(
        (j) =>
          j.status === "queued" ||
          j.status === "running" ||
          j.status === "postprocessing"
      ).length,
    [jobs]
  );

  const updateJob = (id: string, updater: (job: QueueJob) => QueueJob) => {
    setJobs((prev) => prev.map((j) => (j.id === id ? updater(j) : j)));
  };

  const handleInspect = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!url.trim()) return;
    setInspecting(true);
    setInspectError(null);
    try {
      const res = await fetch(`${API_BASE}/api/inspect`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url: url.trim(), flat_playlist: flatPlaylist }),
      });
      if (!res.ok) {
        throw new Error(await res.text());
      }
      const data: InspectResponse = await res.json();
      setMedia(data);
    } catch (err) {
      setInspectError(err instanceof Error ? err.message : "Failed to inspect URL");
    } finally {
      setInspecting(false);
    }
  };

  const handleEnqueueDownload = async () => {
    const targetUrl = url.trim();
    if (!targetUrl) return;
    setQueueError(null);

    const jobTitle =
      media && media.webpage_url === targetUrl ? media.title : targetUrl;

    try {
      const res = await fetch(`${API_BASE}/api/download`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          url: targetUrl,
          mode,
          video: mode === "video" ? videoOpts : null,
          audio: mode === "audio" ? audioOpts : null,
          image: mode === "image" ? imageOpts : null,
          common: commonOpts,
        }),
      });
      if (!res.ok) {
        throw new Error(await res.text());
      }
      const { job_id, command_preview } = await res.json();

      const newJob: QueueJob = {
        id: job_id,
        url: targetUrl,
        title: jobTitle,
        mode,
        status: "queued",
        commandPreview: command_preview,
        progress: { percent: 0, speed: "—", eta: "—", downloaded: "—", total: "—" },
        logs: [],
        showLogs: false,
        completedFile: null,
        error: null,
      };

      setJobs((prev) => [newJob, ...prev]);

      const es = new EventSource(`${API_BASE}/api/jobs/${job_id}/events`);
      sseMapRef.current.set(job_id, es);

      es.onmessage = (ev) => {
        try {
          const parsed: JobEvent = JSON.parse(ev.data);
          if (parsed.type === "status") {
            updateJob(job_id, (j) => ({
              ...j,
              status: parsed.status,
              logs: [...j.logs.slice(-120), `[status] ${parsed.message}`],
            }));
          } else if (parsed.type === "progress") {
            updateJob(job_id, (j) => ({
              ...j,
              status: j.status === "queued" ? "running" : j.status,
              progress: {
                percent: parsed.percent,
                speed: parsed.speed,
                eta: parsed.eta,
                downloaded: parsed.downloaded,
                total: parsed.total,
              },
            }));
          } else if (parsed.type === "log") {
            updateJob(job_id, (j) => ({
              ...j,
              logs: [...j.logs.slice(-120), parsed.line],
            }));
          } else if (parsed.type === "completed") {
            updateJob(job_id, (j) => ({
              ...j,
              status: "completed",
              progress: { ...j.progress, percent: 100 },
              completedFile: {
                filename: parsed.filename,
                size_bytes: parsed.size_bytes,
              },
            }));
            es.close();
            sseMapRef.current.delete(job_id);
          } else if (parsed.type === "error") {
            updateJob(job_id, (j) => ({
              ...j,
              status: "error",
              error: parsed.message,
              showLogs: true,
            }));
            es.close();
            sseMapRef.current.delete(job_id);
          }
        } catch {
          // ignore malformed SSE chunk
        }
      };

      es.onerror = () => {
        es.close();
        sseMapRef.current.delete(job_id);
      };
    } catch (err) {
      setQueueError(err instanceof Error ? err.message : "Failed to queue download");
    }
  };

  const handleRemoveOrCancelJob = async (job: QueueJob) => {
    const es = sseMapRef.current.get(job.id);
    if (es) {
      es.close();
      sseMapRef.current.delete(job.id);
    }
    try {
      await fetch(`${API_BASE}/api/jobs/${job.id}`, { method: "DELETE" });
    } catch {
      // ignore if already cleaned up
    }
    setJobs((prev) => prev.filter((j) => j.id !== job.id));
  };

  const handleClearFinished = async () => {
    const finished = jobs.filter(
      (j) => j.status === "completed" || j.status === "error"
    );
    for (const job of finished) {
      try {
        await fetch(`${API_BASE}/api/jobs/${job.id}`, { method: "DELETE" });
      } catch {
        // ignore
      }
    }
    setJobs((prev) =>
      prev.filter((j) => j.status !== "completed" && j.status !== "error")
    );
  };

  return (
    <div className="min-h-screen flex flex-col">
      {/* Cloudflare-style Top Telemetry Bar */}
      <header className="border-b border-[#242429] bg-[#111114] px-4 py-2.5">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-7 w-7 items-center justify-center rounded bg-[#f38020] text-black font-bold">
              <Zap className="h-4 w-4 fill-current" />
            </div>
            <div>
              <div className="flex items-center gap-2 text-sm font-semibold tracking-tight">
                <span>EDGE-DL</span>
                <span className="rounded border border-[#f38020]/40 bg-[#f38020]/10 px-1.5 py-0.5 text-[10px] font-medium text-[#f38020] mono">
                  RUST + REACT
                </span>
              </div>
            </div>
          </div>

          <div className="flex items-center gap-3 text-xs mono text-[#9a9aa6]">
            <span className="flex items-center gap-1.5">
              <span
                className={`h-2 w-2 rounded-full ${
                  health?.ok ? "bg-emerald-400" : "bg-rose-500"
                }`}
              />
              yt-dlp: {health?.yt_dlp ?? "missing"}
            </span>
            <span className="hidden sm:inline text-[#34343c]">|</span>
            <span className="hidden sm:inline">
              ffmpeg: {health?.ffmpeg ? "ready" : "missing"}
            </span>
            <span className="hidden md:inline text-[#34343c]">|</span>
            <span className="hidden md:flex items-center gap-1">
              <Activity className="h-3.5 w-3.5 text-[#f38020]" />
              active: {activeJobCount || health?.active_jobs || 0}
            </span>
          </div>
        </div>
      </header>

      {/* Main Workspace */}
      <main className="mx-auto w-full max-w-6xl flex-1 space-y-4 p-4">
        {/* URL Bar */}
        <form
          onSubmit={handleInspect}
          className="rounded-md border border-[#242429] bg-[#141418] p-3"
        >
          <div className="flex flex-col gap-2 sm:flex-row">
            <div className="relative flex-1">
              <input
                type="url"
                required
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                placeholder="Paste video, audio, or playlist URL (YouTube, Vimeo, X, SoundCloud, etc.)"
                className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-3 py-2 text-sm text-white placeholder-[#686873] focus:border-[#f38020] focus:outline-none"
              />
            </div>
            <button
              type="submit"
              disabled={inspecting || !url.trim()}
              className="inline-flex items-center justify-center gap-2 rounded border border-[#2c2c33] bg-[#1e1e24] px-4 py-2 text-sm font-medium text-white hover:border-[#f38020] disabled:opacity-50"
            >
              {inspecting ? (
                <Loader2 className="h-4 w-4 animate-spin text-[#f38020]" />
              ) : (
                <Search className="h-4 w-4 text-[#f38020]" />
              )}
              Inspect
            </button>
            <button
              type="button"
              onClick={handleEnqueueDownload}
              disabled={!url.trim()}
              className="inline-flex items-center justify-center gap-2 rounded bg-[#f38020] px-5 py-2 text-sm font-semibold text-black hover:bg-[#ff9138] disabled:opacity-50"
            >
              <ListPlus className="h-4 w-4" />
              Queue {mode.toUpperCase()}
            </button>
          </div>

          <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 text-xs text-[#9a9aa6]">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={flatPlaylist}
                onChange={(e) => setFlatPlaylist(e.target.checked)}
                className="accent-[#f38020]"
              />
              Fast flat-playlist inspection
            </label>
            {media?.cached && (
              <span className="rounded bg-emerald-500/10 px-2 py-0.5 text-emerald-400 mono">
                CACHE HIT (0ms)
              </span>
            )}
          </div>

          {inspectError && (
            <div className="mt-2 rounded border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-300 mono">
              {inspectError}
            </div>
          )}
          {queueError && (
            <div className="mt-2 rounded border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-xs text-rose-300 mono">
              {queueError}
            </div>
          )}
        </form>

        {/* Inspected Media Summary */}
        {media && (
          <section className="grid gap-4 rounded-md border border-[#242429] bg-[#141418] p-3 md:grid-cols-[220px_1fr]">
            <div className="overflow-hidden rounded border border-[#242429] bg-[#0b0b0d]">
              {media.thumbnail ? (
                <img
                  src={media.thumbnail}
                  alt={media.title}
                  className="h-32 w-full object-cover md:h-full"
                />
              ) : (
                <div className="flex h-32 items-center justify-center text-xs text-[#686873]">
                  No thumbnail
                </div>
              )}
            </div>
            <div className="flex flex-col justify-between gap-2">
              <div>
                <h2 className="text-base font-semibold text-white line-clamp-2">
                  {media.title}
                </h2>
                <div className="mt-1 flex flex-wrap gap-3 text-xs text-[#9a9aa6] mono">
                  <span>ID: {media.id}</span>
                  {media.uploader && <span>Uploader: {media.uploader}</span>}
                  <span>Duration: {formatDuration(media.duration)}</span>
                  <span>Formats: {media.formats.length}</span>
                  <span>Thumbnails: {media.thumbnails.length}</span>
                  {media.is_playlist && (
                    <span className="text-[#f38020]">
                      Playlist ({media.entries.length} items)
                    </span>
                  )}
                </div>
              </div>
              {media.subtitles.length > 0 && (
                <div className="text-xs text-[#9a9aa6]">
                  Subtitles:{" "}
                  <span className="mono text-[#ececf1]">
                    {media.subtitles.slice(0, 10).join(", ")}
                    {media.subtitles.length > 10 ? "…" : ""}
                  </span>
                </div>
              )}
            </div>
          </section>
        )}

        {/* Mode Selector & Options */}
        <section className="rounded-md border border-[#242429] bg-[#141418]">
          {/* Mode Tabs */}
          <div className="flex border-b border-[#242429]">
            {(
              [
                { id: "video", label: "Video", icon: Film },
                { id: "audio", label: "Audio", icon: AudioLines },
                { id: "image", label: "Image / Thumbnails", icon: ImageIcon },
              ] as const
            ).map(({ id, label, icon: Icon }) => {
              const active = mode === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setMode(id)}
                  className={`flex items-center gap-2 border-b-2 px-5 py-3 text-sm font-medium transition-colors ${
                    active
                      ? "border-[#f38020] bg-[#1a1a20] text-white"
                      : "border-transparent text-[#9a9aa6] hover:text-white"
                  }`}
                >
                  <Icon className={`h-4 w-4 ${active ? "text-[#f38020]" : ""}`} />
                  {label}
                </button>
              );
            })}
          </div>

          <div className="p-4 space-y-4">
            {/* VIDEO OPTIONS */}
            {mode === "video" && (
              <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Quality / Resolution</span>
                  <select
                    value={videoOpts.quality}
                    onChange={(e) =>
                      setVideoOpts({ ...videoOpts, quality: e.target.value })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="best">Best Available</option>
                    <option value="2160">4K (2160p max)</option>
                    <option value="1080">1080p HD</option>
                    <option value="720">720p</option>
                    <option value="480">480p</option>
                    <option value="360">360p</option>
                    {videoFormats.length > 0 && (
                      <option value="custom">Exact Format ID…</option>
                    )}
                  </select>
                </label>

                {videoOpts.quality === "custom" && videoFormats.length > 0 && (
                  <label className="space-y-1 text-xs sm:col-span-2">
                    <span className="text-[#9a9aa6]">Exact Format (-f)</span>
                    <select
                      value={videoOpts.format_id ?? ""}
                      onChange={(e) =>
                        setVideoOpts({ ...videoOpts, format_id: e.target.value })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white mono"
                    >
                      {videoFormats.map((f) => (
                        <option key={f.format_id} value={f.format_id}>
                          {f.format_id} | {f.ext} | {f.resolution ?? "audio"} |{" "}
                          {f.vcodec ?? "none"} | {formatBytes(f.filesize ?? f.filesize_approx)}
                        </option>
                      ))}
                    </select>
                  </label>
                )}

                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Container</span>
                  <select
                    value={videoOpts.container}
                    onChange={(e) =>
                      setVideoOpts({ ...videoOpts, container: e.target.value })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="mp4">MP4</option>
                    <option value="mkv">MKV</option>
                    <option value="webm">WebM</option>
                    <option value="auto">Auto</option>
                  </select>
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Video Codec Preference</span>
                  <select
                    value={videoOpts.codec_pref ?? ""}
                    onChange={(e) =>
                      setVideoOpts({
                        ...videoOpts,
                        codec_pref: e.target.value || null,
                      })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="">Any</option>
                    <option value="h264">H.264 (avc1)</option>
                    <option value="vp9">VP9</option>
                    <option value="av1">AV1 (av01)</option>
                  </select>
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">SponsorBlock Remove</span>
                  <select
                    value={videoOpts.sponsorblock_remove ?? ""}
                    onChange={(e) =>
                      setVideoOpts({
                        ...videoOpts,
                        sponsorblock_remove: e.target.value || null,
                      })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="">Disabled</option>
                    <option value="sponsor">Sponsors only</option>
                    <option value="all">All segments</option>
                  </select>
                </label>

                <div className="sm:col-span-2 lg:col-span-4 flex flex-wrap gap-4 pt-1 text-xs text-[#ececf1]">
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={videoOpts.write_subs}
                      onChange={(e) =>
                        setVideoOpts({ ...videoOpts, write_subs: e.target.checked })
                      }
                      className="accent-[#f38020]"
                    />
                    Download Subtitles
                  </label>
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={videoOpts.write_auto_subs}
                      onChange={(e) =>
                        setVideoOpts({
                          ...videoOpts,
                          write_auto_subs: e.target.checked,
                        })
                      }
                      className="accent-[#f38020]"
                    />
                    Auto-Generated Subs
                  </label>
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={videoOpts.embed_subs}
                      onChange={(e) =>
                        setVideoOpts({ ...videoOpts, embed_subs: e.target.checked })
                      }
                      className="accent-[#f38020]"
                    />
                    Embed Subtitles
                  </label>
                  {(videoOpts.write_subs || videoOpts.write_auto_subs) && (
                    <input
                      type="text"
                      value={videoOpts.sub_lang ?? ""}
                      onChange={(e) =>
                        setVideoOpts({ ...videoOpts, sub_lang: e.target.value })
                      }
                      placeholder="Langs (e.g. en,es)"
                      className="rounded border border-[#2c2c33] bg-[#0b0b0d] px-2 py-1 text-xs text-white mono w-36"
                    />
                  )}
                </div>
              </div>
            )}

            {/* AUDIO OPTIONS */}
            {mode === "audio" && (
              <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Audio Format</span>
                  <select
                    value={audioOpts.format}
                    onChange={(e) =>
                      setAudioOpts({ ...audioOpts, format: e.target.value })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="mp3">MP3</option>
                    <option value="m4a">M4A (AAC)</option>
                    <option value="opus">Opus</option>
                    <option value="flac">FLAC (Lossless)</option>
                    <option value="wav">WAV</option>
                    <option value="aac">AAC</option>
                    <option value="best">Best Original</option>
                  </select>
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Quality / Bitrate</span>
                  <select
                    value={audioOpts.quality}
                    onChange={(e) =>
                      setAudioOpts({ ...audioOpts, quality: e.target.value })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="0">0 (Best VBR)</option>
                    <option value="320K">320 kbps</option>
                    <option value="192K">192 kbps</option>
                    <option value="128K">128 kbps</option>
                    <option value="5">5 (Default VBR)</option>
                  </select>
                </label>

                <div className="sm:col-span-2 flex items-end gap-5 pb-2 text-xs">
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={audioOpts.embed_thumbnail}
                      onChange={(e) =>
                        setAudioOpts({
                          ...audioOpts,
                          embed_thumbnail: e.target.checked,
                        })
                      }
                      className="accent-[#f38020]"
                    />
                    Embed Cover Art
                  </label>
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={audioOpts.add_metadata}
                      onChange={(e) =>
                        setAudioOpts({
                          ...audioOpts,
                          add_metadata: e.target.checked,
                        })
                      }
                      className="accent-[#f38020]"
                    />
                    Write ID3 Metadata
                  </label>
                </div>
              </div>
            )}

            {/* IMAGE OPTIONS */}
            {mode === "image" && (
              <div className="grid gap-4 sm:grid-cols-3">
                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Image Mode</span>
                  <select
                    value={imageOpts.mode}
                    onChange={(e) =>
                      setImageOpts({
                        ...imageOpts,
                        mode: e.target.value as ImageOptions["mode"],
                      })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="thumbnail">Best Thumbnail</option>
                    <option value="all_thumbnails">All Thumbnails</option>
                    <option value="frame">Extract Frame (FFmpeg)</option>
                  </select>
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-[#9a9aa6]">Output Image Format</span>
                  <select
                    value={imageOpts.convert_format}
                    onChange={(e) =>
                      setImageOpts({
                        ...imageOpts,
                        convert_format: e.target.value,
                      })
                    }
                    className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white"
                  >
                    <option value="jpg">JPG</option>
                    <option value="png">PNG</option>
                    <option value="webp">WebP</option>
                    <option value="original">Original</option>
                  </select>
                </label>

                {imageOpts.mode === "frame" && (
                  <label className="space-y-1 text-xs">
                    <span className="text-[#9a9aa6]">Timestamp (HH:MM:SS)</span>
                    <input
                      type="text"
                      value={imageOpts.frame_timestamp ?? "00:00:05"}
                      onChange={(e) =>
                        setImageOpts({
                          ...imageOpts,
                          frame_timestamp: e.target.value,
                        })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-2 text-sm text-white mono"
                    />
                  </label>
                )}
              </div>
            )}

            {/* COMMON / ADVANCED OPTIONS TOGGLE */}
            <div className="border-t border-[#242429] pt-3">
              <button
                type="button"
                onClick={() => setShowAdvanced(!showAdvanced)}
                className="inline-flex items-center gap-1.5 text-xs font-medium text-[#9a9aa6] hover:text-white"
              >
                <Settings2 className="h-3.5 w-3.5 text-[#f38020]" />
                {showAdvanced ? "Hide" : "Show"} Network, Playlist & Clip Options
              </button>

              {showAdvanced && (
                <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                  <label className="space-y-1 text-xs">
                    <span className="text-[#9a9aa6]">Playlist Mode</span>
                    <select
                      value={commonOpts.playlist_mode}
                      onChange={(e) =>
                        setCommonOpts({
                          ...commonOpts,
                          playlist_mode: e.target.value as "single" | "playlist",
                        })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-1.5 text-sm text-white"
                    >
                      <option value="single">Single Item (--no-playlist)</option>
                      <option value="playlist">Full Playlist</option>
                    </select>
                  </label>

                  <label className="space-y-1 text-xs">
                    <span className="text-[#9a9aa6]">Clip Section (--download-sections)</span>
                    <input
                      type="text"
                      placeholder="*00:00:30-00:01:00"
                      value={commonOpts.download_sections ?? ""}
                      onChange={(e) =>
                        setCommonOpts({
                          ...commonOpts,
                          download_sections: e.target.value || null,
                        })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-1.5 text-sm text-white mono"
                    />
                  </label>

                  <label className="space-y-1 text-xs">
                    <span className="text-[#9a9aa6]">Rate Limit (-r)</span>
                    <input
                      type="text"
                      placeholder="e.g. 5M or 500K"
                      value={commonOpts.rate_limit ?? ""}
                      onChange={(e) =>
                        setCommonOpts({
                          ...commonOpts,
                          rate_limit: e.target.value || null,
                        })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-1.5 text-sm text-white mono"
                    />
                  </label>

                  <label className="space-y-1 text-xs">
                    <span className="text-[#9a9aa6]">Proxy URL</span>
                    <input
                      type="text"
                      placeholder="socks5://127.0.0.1:1080"
                      value={commonOpts.proxy ?? ""}
                      onChange={(e) =>
                        setCommonOpts({
                          ...commonOpts,
                          proxy: e.target.value || null,
                        })
                      }
                      className="w-full rounded border border-[#2c2c33] bg-[#0b0b0d] px-2.5 py-1.5 text-sm text-white mono"
                    />
                  </label>

                  <div className="sm:col-span-2 lg:col-span-4 flex flex-wrap gap-5 pt-1 text-xs">
                    <label className="flex items-center gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={commonOpts.use_aria2c}
                        onChange={(e) =>
                          setCommonOpts({
                            ...commonOpts,
                            use_aria2c: e.target.checked,
                          })
                        }
                        className="accent-[#f38020]"
                      />
                      Use aria2c multi-connection downloader
                    </label>
                    <label className="flex items-center gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={commonOpts.restrict_filenames}
                        onChange={(e) =>
                          setCommonOpts({
                            ...commonOpts,
                            restrict_filenames: e.target.checked,
                          })
                        }
                        className="accent-[#f38020]"
                      />
                      ASCII-only filenames
                    </label>
                  </div>
                </div>
              )}
            </div>
          </div>
        </section>

        {/* Multi-Job Download Queue */}
        {jobs.length > 0 && (
          <section className="space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-[#9a9aa6] mono">
                Download Queue ({jobs.length}) · {activeJobCount} active
              </h3>
              {jobs.some((j) => j.status === "completed" || j.status === "error") && (
                <button
                  type="button"
                  onClick={handleClearFinished}
                  className="text-xs text-[#9a9aa6] hover:text-white mono"
                >
                  Clear Finished
                </button>
              )}
            </div>

            <div className="space-y-3">
              {jobs.map((job) => (
                <div
                  key={job.id}
                  className="rounded-md border border-[#242429] bg-[#141418] p-4 space-y-3"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2 text-sm font-medium">
                      {job.status === "completed" ? (
                        <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                      ) : job.status === "error" ? (
                        <XCircle className="h-4 w-4 shrink-0 text-rose-400" />
                      ) : (
                        <Loader2 className="h-4 w-4 shrink-0 animate-spin text-[#f38020]" />
                      )}
                      <span className="rounded border border-[#2c2c33] bg-[#0b0b0d] px-1.5 py-0.5 text-[10px] uppercase text-[#f38020] mono">
                        {job.mode}
                      </span>
                      <span className="truncate text-white" title={job.url}>
                        {job.title}
                      </span>
                      <span className="uppercase mono text-[11px] text-[#9a9aa6]">
                        [{job.status}]
                      </span>
                    </div>

                    <div className="flex items-center gap-2">
                      {job.completedFile && (
                        <a
                          href={`${API_BASE}/api/jobs/${job.id}/file`}
                          className="inline-flex items-center gap-1.5 rounded bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-black hover:bg-emerald-400"
                        >
                          <Download className="h-3.5 w-3.5" />
                          Save {job.completedFile.filename} (
                          {formatBytes(job.completedFile.size_bytes)})
                        </a>
                      )}
                      <button
                        type="button"
                        onClick={() => handleRemoveOrCancelJob(job)}
                        title={
                          job.status === "running" || job.status === "queued"
                            ? "Cancel job"
                            : "Remove from queue"
                        }
                        className="inline-flex items-center gap-1 rounded border border-[#2c2c33] px-2 py-1 text-xs text-[#9a9aa6] hover:border-rose-500/40 hover:text-rose-300"
                      >
                        {job.status === "running" || job.status === "queued" ? (
                          <>
                            <Trash2 className="h-3.5 w-3.5" />
                            Cancel
                          </>
                        ) : (
                          <X className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  </div>

                  {/* Progress Bar */}
                  <div className="space-y-1.5">
                    <div className="h-2 w-full overflow-hidden rounded border border-[#242429] bg-[#0b0b0d]">
                      <div
                        className={`h-full transition-all duration-150 ${
                          job.status === "completed"
                            ? "bg-emerald-400"
                            : job.status === "error"
                            ? "bg-rose-500"
                            : "bg-[#f38020]"
                        }`}
                        style={{
                          width: `${Math.min(100, Math.max(0, job.progress.percent))}%`,
                        }}
                      />
                    </div>
                    <div className="flex flex-wrap justify-between text-xs text-[#9a9aa6] mono">
                      <span>{job.progress.percent.toFixed(1)}%</span>
                      <span>
                        {job.progress.downloaded} / {job.progress.total}
                      </span>
                      <span>Speed: {job.progress.speed}</span>
                      <span>ETA: {job.progress.eta}</span>
                    </div>
                  </div>

                  {job.error && (
                    <div className="rounded border border-rose-500/40 bg-rose-500/10 p-2.5 text-xs text-rose-300 mono whitespace-pre-wrap">
                      {job.error}
                    </div>
                  )}

                  <div>
                    <button
                      type="button"
                      onClick={() =>
                        updateJob(job.id, (j) => ({ ...j, showLogs: !j.showLogs }))
                      }
                      className="inline-flex items-center gap-1.5 text-xs text-[#9a9aa6] hover:text-white"
                    >
                      <Terminal className="h-3.5 w-3.5 text-[#f38020]" />
                      {job.showLogs ? "Hide" : "Show"} Command & Logs ({job.logs.length})
                    </button>
                    {job.showLogs && (
                      <div className="mt-2 space-y-1.5">
                        <div className="rounded border border-[#242429] bg-[#0b0b0d] px-2.5 py-1.5 text-[11px] text-[#9a9aa6] mono overflow-x-auto">
                          $ {job.commandPreview}
                        </div>
                        {job.logs.length > 0 && (
                          <pre className="max-h-40 overflow-y-auto rounded border border-[#242429] bg-[#0b0b0d] p-2.5 text-[11px] text-[#b4b4c0] mono">
                            {job.logs.join("\n")}
                          </pre>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}
      </main>
    </div>
  );
}
