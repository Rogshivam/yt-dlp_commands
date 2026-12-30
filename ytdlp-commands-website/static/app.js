(() => {
  const STORAGE_KEY = "ytdlp_wrapper_prefs_v1";

  const defaults = {
    mode: "audio",            // "audio" | "video" | "formats"
    exec: "yt-dlp",           // "yt-dlp" | ".\\yt-dlp" | ".\\yt-dlp.exe"
    target: "single",         // "single" | "playlist"
    url: "",
    audioPreset: "mp3-cover", // "original" | "mp3" | "mp3-cover"
    audioEmbedThumb: true,
    audioAddMetadata: true,
    audioNoPlaylist: false,
    audioFolder: "",
    videoRes: "1080",         // "144".."2160" | "best"
    videoMatch: "<=",         // "<=" | "="
    videoResume: false,
    videoNoPlaylist: false,
    videoFolder: "",
  };

  let state = loadState();
  let backendOnline = false;
  let activeAbort = null;
  let isRunning = false;

  function loadState() {
    try {
      const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}");
      return {
        ...defaults,
        exec: saved.exec || defaults.exec,
        audioFolder: typeof saved.audioFolder === "string" ? saved.audioFolder : defaults.audioFolder,
        videoFolder: typeof saved.videoFolder === "string" ? saved.videoFolder : defaults.videoFolder,
      };
    } catch {
      return { ...defaults };
    }
  }

  function savePrefs() {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          exec: state.exec,
          audioFolder: state.audioFolder,
          videoFolder: state.videoFolder,
        })
      );
    } catch {
      // Ignore storage errors.
    }
  }

  // DOM refs
  const chipBackend = document.getElementById("chip-backend");
  const chipYtdlp = document.getElementById("chip-ytdlp");
  const chipFfmpeg = document.getElementById("chip-ffmpeg");
  const statusDefaultDir = document.getElementById("status-default-dir");

  const execBtns = document.querySelectorAll("[data-exec]");
  const modeTabs = document.querySelectorAll("[data-mode]");
  const modePanels = {
    audio: document.getElementById("panel-audio"),
    video: document.getElementById("panel-video"),
    formats: document.getElementById("panel-formats"),
  };

  const urlInput = document.getElementById("url-input");
  const urlLabel = document.getElementById("url-label");
  const urlHint = document.getElementById("url-hint");
  const clearUrlBtn = document.getElementById("clear-url-btn");
  const targetBtns = document.querySelectorAll("[data-target]");

  const audioPresetBtns = document.querySelectorAll("[data-audio-preset]");
  const audioEmbedThumb = document.getElementById("audio-embed-thumb");
  const audioAddMetadata = document.getElementById("audio-add-metadata");
  const audioNoPlaylist = document.getElementById("audio-no-playlist");
  const audioFolderInput = document.getElementById("audio-folder");
  const audioTemplatePreview = document.getElementById("audio-template-preview");

  const resMatchBtns = document.querySelectorAll("[data-res-match]");
  const resBtns = document.querySelectorAll("[data-res]");
  const resHint = document.getElementById("res-hint");
  const videoResume = document.getElementById("video-resume");
  const videoNoPlaylist = document.getElementById("video-no-playlist");
  const videoFolderInput = document.getElementById("video-folder");
  const videoTemplatePreview = document.getElementById("video-template-preview");

  const runBtn = document.getElementById("run-btn");
  const cancelBtn = document.getElementById("cancel-btn");
  const runHint = document.getElementById("run-hint");
  const runOutputBox = document.getElementById("run-output-box");
  const runStatusPill = document.getElementById("run-status-pill");
  const runStatusText = document.getElementById("run-status-text");
  const progressWrap = document.getElementById("progress-wrap");
  const progressFill = document.getElementById("progress-fill");
  const progressLabel = document.getElementById("progress-label");
  const runLog = document.getElementById("run-log");
  const closeLogBtn = document.getElementById("close-log-btn");

  const commandOutput = document.getElementById("command-output");
  const commandSummary = document.getElementById("command-summary");
  const mkdirBox = document.getElementById("mkdir-box");
  const mkdirOutput = document.getElementById("mkdir-output");

  const jumpToFormatsBtn = document.getElementById("jump-to-formats");
  const resetDefaultsBtn = document.getElementById("reset-defaults");

  const guideTabs = document.querySelectorAll("[data-guide]");
  const guidePanels = document.querySelectorAll("[data-guide-panel]");

  async function probeBackend() {
    try {
      const res = await fetch("/api/status", { cache: "no-store" });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = await res.json();
      backendOnline = true;

      chipBackend.className = "status-chip is-ok";
      chipBackend.innerHTML = `<span class="status-dot"></span>Rust backend connected`;

      chipYtdlp.hidden = false;
      if (data.ytdlp?.installed) {
        chipYtdlp.className = "status-chip is-ok";
        chipYtdlp.innerHTML = `<span class="status-dot"></span>yt-dlp ${escapeHtml(data.ytdlp.version)}`;
      } else {
        chipYtdlp.className = "status-chip is-warn";
        chipYtdlp.innerHTML = `<span class="status-dot"></span>yt-dlp missing`;
      }

      chipFfmpeg.hidden = false;
      if (data.ffmpeg?.installed) {
        chipFfmpeg.className = "status-chip is-ok";
        chipFfmpeg.innerHTML = `<span class="status-dot"></span>FFmpeg ready`;
      } else {
        chipFfmpeg.className = "status-chip is-warn";
        chipFfmpeg.innerHTML = `<span class="status-dot"></span>FFmpeg missing`;
      }

      if (data.defaultDownloadDir) {
        statusDefaultDir.hidden = false;
        statusDefaultDir.textContent = `Default: ${data.defaultDownloadDir}`;
      }
    } catch {
      backendOnline = false;
      chipBackend.className = "status-chip is-warn";
      chipBackend.innerHTML = `<span class="status-dot"></span>Command builder mode (Rust server offline)`;
      chipYtdlp.hidden = true;
      chipFfmpeg.hidden = true;
      statusDefaultDir.hidden = true;
    }
    render();
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (ch) => {
      switch (ch) {
        case "&": return "&amp;";
        case "<": return "&lt;";
        case ">": return "&gt;";
        case '"': return "&quot;";
        case "'": return "&#39;";
        default: return ch;
      }
    });
  }

  function escapePsDouble(value) {
    return value.replace(/`/g, "``").replace(/"/g, '`"');
  }

  function escapePsUrl(value) {
    return value
      .replace(/`/g, "``")
      .replace(/"/g, '`"')
      .replace(/\$/g, "`$");
  }

  function normalizePathForAudioTemplate(rawPath) {
    return rawPath.trim().replace(/[\\/]+$/, "").replace(/\\/g, "/");
  }

  function normalizePathForWindowsFlag(rawPath) {
    return rawPath.trim().replace(/[\\/]+$/, "");
  }

  function getUrlPlaceholder() {
    if (state.mode !== "formats" && state.target === "playlist") {
      return "PLAYLIST_URL";
    }
    return "VIDEO_URL";
  }

  function getEffectiveUrl() {
    const trimmed = state.url.trim();
    return trimmed ? escapePsUrl(trimmed) : getUrlPlaceholder();
  }

  function buildCommand() {
    const parts = [state.exec];
    const url = getEffectiveUrl();
    const isPlaylist = state.target === "playlist";
    let summary = "";
    let folderToCreate = "";

    if (state.mode === "formats") {
      parts.push("-F", `"${url}"`);
      summary = "Lists every available audio and video format so you can inspect resolutions before downloading.";
      return { cmd: parts.join(" "), summary, folderToCreate };
    }

    if (state.mode === "audio") {
      parts.push('-f "bestaudio/best"', "-x");

      const convertToMp3 = state.audioPreset !== "original";
      if (convertToMp3) {
        parts.push("--audio-format mp3", "--audio-quality 0");
      }

      if (state.audioEmbedThumb) {
        parts.push("--embed-thumbnail");
      }
      if (state.audioAddMetadata) {
        parts.push("--add-metadata");
      }
      if (!isPlaylist && state.audioNoPlaylist) {
        parts.push("--no-playlist");
      }

      const rawFolder = state.audioFolder.trim();
      const fileTemplate = isPlaylist
        ? "%(playlist_title)s/%(playlist_index)02d - %(title)s.%(ext)s"
        : "%(title)s.%(ext)s";

      if (rawFolder) {
        const cleanAudioFolder = normalizePathForAudioTemplate(rawFolder);
        parts.push(`-o "${escapePsDouble(cleanAudioFolder)}/${fileTemplate}"`);
        folderToCreate = normalizePathForWindowsFlag(rawFolder);
      } else if (isPlaylist) {
        parts.push(`-o "${fileTemplate}"`);
      }

      parts.push(`"${url}"`);

      const summaryBits = [
        convertToMp3 ? "High-quality MP3" : "Best original audio (no MP3 conversion)",
      ];
      if (state.audioEmbedThumb) summaryBits.push("embedded cover art");
      if (state.audioAddMetadata) summaryBits.push("metadata");
      summaryBits.push(isPlaylist ? "playlist" : "single video");
      if (rawFolder) summaryBits.push(`saved to ${folderToCreate}`);
      summary = summaryBits.join(" · ");
      return { cmd: parts.join(" "), summary, folderToCreate };
    }

    // Video Only mode
    if (state.videoResume) {
      parts.push("-c");
    }

    if (state.videoRes === "best") {
      parts.push('-f "bv*"');
    } else {
      parts.push(`-f "bv*[height${state.videoMatch}${state.videoRes}]"`);
    }

    if (!isPlaylist && state.videoNoPlaylist) {
      parts.push("--no-playlist");
    }

    const rawFolder = state.videoFolder.trim();
    if (rawFolder) {
      folderToCreate = normalizePathForWindowsFlag(rawFolder);
      parts.push(`-P "${escapePsDouble(folderToCreate)}"`);
      const fileTemplate = isPlaylist
        ? "%(playlist_index)02d - %(title)s.%(ext)s"
        : "%(title)s.%(ext)s";
      parts.push(`-o "${fileTemplate}"`);
    } else if (isPlaylist) {
      parts.push('-o "%(playlist_index)02d - %(title)s.%(ext)s"');
    }

    parts.push(`"${url}"`);

    const resLabel =
      state.videoRes === "best"
        ? "Best available video-only"
        : state.videoMatch === "="
          ? `Exact ${state.videoRes}p video-only`
          : `Best video-only up to ${state.videoRes}p`;

    const summaryBits = [resLabel, "no audio track"];
    if (state.videoResume) summaryBits.push("resume enabled");
    summaryBits.push(isPlaylist ? "playlist" : "single video");
    if (rawFolder) summaryBits.push(`saved to ${folderToCreate}`);
    summary = summaryBits.join(" · ");

    return { cmd: parts.join(" "), summary, folderToCreate };
  }

  function detectUrlSuggestion() {
    const trimmed = state.url.trim();
    if (!trimmed || state.mode === "formats") {
      urlHint.hidden = true;
      urlHint.className = "field-hint";
      urlHint.innerHTML = "";
      return;
    }

    const isPlaylistUrl =
      /youtube\.com\/playlist\?list=/i.test(trimmed) ||
      (/[?&]list=/i.test(trimmed) && !/[?&]v=/i.test(trimmed));
    const hasVideoAndList = /[?&]v=/i.test(trimmed) && /[?&]list=/i.test(trimmed);

    if (isPlaylistUrl && state.target === "single") {
      urlHint.hidden = false;
      urlHint.className = "field-hint is-suggestion";
      urlHint.innerHTML = `<span>This looks like a playlist link.</span><button type="button" class="chip-btn" id="switch-to-playlist">Switch to Playlist</button>`;
      document.getElementById("switch-to-playlist").addEventListener("click", () => {
        state.target = "playlist";
        render();
      });
    } else if (hasVideoAndList && state.target === "single") {
      const noPlChecked = state.mode === "audio" ? state.audioNoPlaylist : state.videoNoPlaylist;
      if (!noPlChecked) {
        urlHint.hidden = false;
        urlHint.className = "field-hint is-suggestion";
        urlHint.innerHTML = `<span>This link contains a playlist ID (<code>list=</code>).</span><button type="button" class="chip-btn" id="enable-no-playlist">Add --no-playlist</button>`;
        document.getElementById("enable-no-playlist").addEventListener("click", () => {
          if (state.mode === "audio") state.audioNoPlaylist = true;
          else state.videoNoPlaylist = true;
          render();
        });
      } else {
        urlHint.hidden = true;
      }
    } else {
      urlHint.hidden = true;
    }
  }

  function render() {
    execBtns.forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.exec === state.exec);
    });

    modeTabs.forEach((tab) => {
      const active = tab.dataset.mode === state.mode;
      tab.classList.toggle("is-active", active);
      tab.setAttribute("aria-selected", String(active));
    });

    Object.entries(modePanels).forEach(([key, panel]) => {
      panel.hidden = key !== state.mode;
    });

    targetBtns.forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.target === state.target);
      btn.disabled = state.mode === "formats";
    });
    const isPlaylist = state.target === "playlist";
    urlLabel.textContent = isPlaylist && state.mode !== "formats" ? "YouTube Playlist URL" : "YouTube URL";
    urlInput.placeholder =
      isPlaylist && state.mode !== "formats"
        ? "https://www.youtube.com/playlist?list=..."
        : "https://www.youtube.com/watch?v=...";
    clearUrlBtn.hidden = !state.url;

    // Audio controls
    audioPresetBtns.forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.audioPreset === state.audioPreset);
    });
    audioEmbedThumb.checked = state.audioEmbedThumb;
    audioAddMetadata.checked = state.audioAddMetadata;
    audioNoPlaylist.checked = state.audioNoPlaylist;
    audioNoPlaylist.disabled = isPlaylist;
    audioNoPlaylist.closest(".check-row").classList.toggle("is-disabled", isPlaylist);
    if (audioFolderInput.value !== state.audioFolder) {
      audioFolderInput.value = state.audioFolder;
    }
    audioTemplatePreview.textContent = isPlaylist
      ? "%(playlist_title)s/%(playlist_index)02d - %(title)s.%(ext)s"
      : "%(title)s.%(ext)s";

    // Video controls
    const isBest = state.videoRes === "best";
    resMatchBtns.forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.resMatch === state.videoMatch);
      btn.disabled = isBest;
    });
    resBtns.forEach((btn) => {
      btn.classList.toggle("is-active", btn.dataset.res === state.videoRes);
    });
    resHint.textContent = isBest
      ? "Selects the best available video-only stream regardless of resolution."
      : state.videoMatch === "<="
        ? `Flexible mode selects the best available video-only stream at or below ${state.videoRes}p.`
        : `Exact mode only downloads ${state.videoRes}p. If unavailable, yt-dlp will report no matching format.`;

    videoResume.checked = state.videoResume;
    videoNoPlaylist.checked = state.videoNoPlaylist;
    videoNoPlaylist.disabled = isPlaylist;
    videoNoPlaylist.closest(".check-row").classList.toggle("is-disabled", isPlaylist);
    if (videoFolderInput.value !== state.videoFolder) {
      videoFolderInput.value = state.videoFolder;
    }
    videoTemplatePreview.textContent = isPlaylist
      ? "%(playlist_index)02d - %(title)s.%(ext)s"
      : "%(title)s.%(ext)s";

    // Primary button
    if (state.mode === "formats") {
      runBtn.textContent = isRunning ? "Listing formats…" : "List Available Formats";
    } else if (state.mode === "audio") {
      runBtn.textContent = isRunning ? "Downloading audio…" : "Download Audio";
    } else {
      runBtn.textContent = isRunning ? "Downloading video…" : "Download Video Only";
    }
    runBtn.disabled = isRunning || !backendOnline;
    cancelBtn.hidden = !isRunning;
    runHint.textContent = backendOnline
      ? "Runs through the local Rust backend and streams live progress."
      : "Start the Rust server (cargo run) to execute downloads directly, or copy the command below.";

    // Command preview
    const { cmd, summary, folderToCreate } = buildCommand();
    commandOutput.textContent = cmd;
    commandSummary.textContent = summary;

    if (folderToCreate) {
      mkdirBox.hidden = false;
      mkdirOutput.textContent = `New-Item -ItemType Directory -Force "${escapePsDouble(folderToCreate)}"`;
    } else {
      mkdirBox.hidden = true;
    }

    detectUrlSuggestion();
  }

  function appendLog(line) {
    runLog.textContent += (runLog.textContent ? "\n" : "") + line;
    runLog.scrollTop = runLog.scrollHeight;

    const pctMatch = line.match(/\[download\]\s+(\d+(?:\.\d+)?)%/);
    if (pctMatch) {
      const pct = Math.min(100, Math.max(0, parseFloat(pctMatch[1])));
      progressWrap.hidden = false;
      progressFill.style.width = `${pct}%`;
      progressLabel.textContent = `${pct.toFixed(1)}%`;
    }
  }

  function showRunPanel(pillText, statusText, pillClass = "") {
    runOutputBox.hidden = false;
    runStatusPill.className = `run-status-pill ${pillClass}`.trim();
    runStatusPill.textContent = pillText;
    runStatusText.textContent = statusText;
  }

  async function runFormats() {
    const url = state.url.trim();
    if (!url) {
      urlInput.focus();
      showRunPanel("Missing URL", "Paste a YouTube link first.", "is-error");
      return;
    }

    isRunning = true;
    runLog.textContent = "";
    progressWrap.hidden = true;
    showRunPanel("Running", "Querying available formats via yt-dlp -F…");
    render();

    activeAbort = new AbortController();
    try {
      const res = await fetch("/api/formats", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url }),
        signal: activeAbort.signal,
      });
      const data = await res.json();
      if (!res.ok) {
        showRunPanel("Error", data.error || `HTTP ${res.status}`, "is-error");
        appendLog(data.error || "Request failed.");
      } else {
        if (data.command) appendLog(`$ ${data.command}\n`);
        if (data.stdout) appendLog(data.stdout.trimEnd());
        if (data.stderr) appendLog(data.stderr.trimEnd());
        showRunPanel(
          data.ok ? "Done" : "Failed",
          data.ok ? "Formats loaded successfully." : `Exited with code ${data.exitCode}`,
          data.ok ? "is-done" : "is-error"
        );
      }
    } catch (err) {
      if (err.name === "AbortError") {
        showRunPanel("Cancelled", "Stopped by user.", "is-error");
      } else {
        showRunPanel("Error", err.message, "is-error");
      }
    } finally {
      activeAbort = null;
      isRunning = false;
      render();
    }
  }

  async function runDownload() {
    const url = state.url.trim();
    if (!url) {
      urlInput.focus();
      showRunPanel("Missing URL", "Paste a YouTube link first.", "is-error");
      return;
    }

    isRunning = true;
    runLog.textContent = "";
    progressWrap.hidden = false;
    progressFill.style.width = "0%";
    progressLabel.textContent = "0%";
    showRunPanel("Running", "Starting yt-dlp on Rust backend…");
    render();

    const payload = {
      mode: state.mode,
      url,
      target: state.target,
      audioPreset: state.audioPreset,
      audioEmbedThumb: state.audioEmbedThumb,
      audioAddMetadata: state.audioAddMetadata,
      noPlaylist: state.mode === "audio" ? state.audioNoPlaylist : state.videoNoPlaylist,
      videoRes: state.videoRes,
      videoMatch: state.videoMatch,
      resume: state.videoResume,
      folder: state.mode === "audio" ? state.audioFolder.trim() : state.videoFolder.trim(),
    };

    activeAbort = new AbortController();
    try {
      const res = await fetch("/api/download", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
        signal: activeAbort.signal,
      });

      if (!res.ok || !res.body) {
        let msg = `HTTP ${res.status}`;
        try {
          const data = await res.json();
          if (data.error) msg = data.error;
        } catch {
          // ignore
        }
        showRunPanel("Error", msg, "is-error");
        appendLog(msg);
        return;
      }

      const reader = res.body.getReader();
      const decoder = new TextDecoder();
      let buffer = "";

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });

        const frames = buffer.split("\n\n");
        buffer = frames.pop() || "";

        for (const frame of frames) {
          let eventName = "message";
          let dataRaw = "";
          for (const line of frame.split("\n")) {
            if (line.startsWith("event:")) eventName = line.slice(6).trim();
            else if (line.startsWith("data:")) dataRaw += line.slice(5).trim();
          }
          if (!dataRaw) continue;
          let parsed;
          try {
            parsed = JSON.parse(dataRaw);
          } catch {
            continue;
          }

          if (eventName === "command") {
            appendLog(`$ ${parsed.command}`);
            showRunPanel("Downloading", `Saving to ${parsed.folder}`);
          } else if (eventName === "log") {
            appendLog(parsed.line);
          } else if (eventName === "done") {
            if (parsed.ok) {
              progressFill.style.width = "100%";
              progressLabel.textContent = "100%";
              showRunPanel("Complete", `Saved in ${parsed.folder}`, "is-done");
            } else {
              showRunPanel("Failed", `yt-dlp exited with code ${parsed.exitCode}`, "is-error");
            }
          }
        }
      }
    } catch (err) {
      if (err.name === "AbortError") {
        showRunPanel("Cancelled", "Download cancelled.", "is-error");
        appendLog("[cancelled by user]");
      } else {
        showRunPanel("Error", err.message, "is-error");
        appendLog(err.message);
      }
    } finally {
      activeAbort = null;
      isRunning = false;
      render();
    }
  }

  async function copyText(text, button) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      ta.remove();
    }

    if (!button) return;
    const original = button.dataset.originalLabel || button.textContent;
    button.dataset.originalLabel = original;
    button.textContent = "Copied";
    button.classList.add("is-copied");
    clearTimeout(button._copyTimer);
    button._copyTimer = setTimeout(() => {
      button.textContent = original;
      button.classList.remove("is-copied");
    }, 1500);
  }

  // Event listeners
  runBtn.addEventListener("click", () => {
    if (state.mode === "formats") runFormats();
    else runDownload();
  });

  cancelBtn.addEventListener("click", () => {
    if (activeAbort) activeAbort.abort();
  });

  closeLogBtn.addEventListener("click", () => {
    runOutputBox.hidden = true;
    runLog.textContent = "";
    progressWrap.hidden = true;
  });

  execBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      state.exec = btn.dataset.exec;
      savePrefs();
      render();
    });
  });

  modeTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      state.mode = tab.dataset.mode;
      render();
    });
  });

  targetBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      state.target = btn.dataset.target;
      render();
    });
  });

  urlInput.addEventListener("input", () => {
    state.url = urlInput.value;
    render();
  });

  clearUrlBtn.addEventListener("click", () => {
    state.url = "";
    urlInput.value = "";
    urlInput.focus();
    render();
  });

  audioPresetBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const preset = btn.dataset.audioPreset;
      state.audioPreset = preset;
      if (preset === "original" || preset === "mp3") {
        state.audioEmbedThumb = false;
        state.audioAddMetadata = false;
      } else if (preset === "mp3-cover") {
        state.audioEmbedThumb = true;
        state.audioAddMetadata = true;
      }
      render();
    });
  });

  audioEmbedThumb.addEventListener("change", () => {
    state.audioEmbedThumb = audioEmbedThumb.checked;
    render();
  });

  audioAddMetadata.addEventListener("change", () => {
    state.audioAddMetadata = audioAddMetadata.checked;
    render();
  });

  audioNoPlaylist.addEventListener("change", () => {
    state.audioNoPlaylist = audioNoPlaylist.checked;
    render();
  });

  audioFolderInput.addEventListener("input", () => {
    state.audioFolder = audioFolderInput.value;
    savePrefs();
    render();
  });

  resMatchBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      state.videoMatch = btn.dataset.resMatch;
      render();
    });
  });

  resBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      state.videoRes = btn.dataset.res;
      render();
    });
  });

  videoResume.addEventListener("change", () => {
    state.videoResume = videoResume.checked;
    render();
  });

  videoNoPlaylist.addEventListener("change", () => {
    state.videoNoPlaylist = videoNoPlaylist.checked;
    render();
  });

  videoFolderInput.addEventListener("input", () => {
    state.videoFolder = videoFolderInput.value;
    savePrefs();
    render();
  });

  document.querySelectorAll("[data-set-folder]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (btn.dataset.setFolder === "audio") state.audioFolder = btn.dataset.path;
      else state.videoFolder = btn.dataset.path;
      savePrefs();
      render();
    });
  });

  document.querySelectorAll("[data-copy-target]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const el = document.getElementById(btn.dataset.copyTarget);
      if (el) copyText(el.textContent, btn);
    });
  });

  jumpToFormatsBtn.addEventListener("click", () => {
    state.mode = "formats";
    render();
    window.scrollTo({ top: 0, behavior: "smooth" });
  });

  resetDefaultsBtn.addEventListener("click", () => {
    state = { ...defaults };
    urlInput.value = "";
    savePrefs();
    render();
  });

  guideTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.guide;
      guideTabs.forEach((t) => {
        const active = t.dataset.guide === target;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });
      guidePanels.forEach((panel) => {
        panel.hidden = panel.dataset.guidePanel !== target;
      });
    });
  });

  document.querySelectorAll("[data-quick-cmd]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const action = btn.dataset.quickCmd;
      if (action === "formats") {
        state.mode = "formats";
      } else if (action === "audio-original") {
        state.mode = "audio";
        state.audioPreset = "original";
        state.audioEmbedThumb = false;
        state.audioAddMetadata = false;
      } else if (action === "audio-mp3") {
        state.mode = "audio";
        state.audioPreset = "mp3";
        state.audioEmbedThumb = false;
        state.audioAddMetadata = false;
      } else if (action === "audio-mp3-cover") {
        state.mode = "audio";
        state.audioPreset = "mp3-cover";
        state.audioEmbedThumb = true;
        state.audioAddMetadata = true;
      } else if (action === "video-best") {
        state.mode = "video";
        state.videoRes = "best";
      } else if (action === "video-1080-eq") {
        state.mode = "video";
        state.videoRes = "1080";
        state.videoMatch = "=";
      } else if (action === "video-1080-lte") {
        state.mode = "video";
        state.videoRes = "1080";
        state.videoMatch = "<=";
      }
      render();
      window.scrollTo({ top: 0, behavior: "smooth" });
    });
  });

  document.querySelectorAll("[data-pick-res]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.mode = "video";
      state.videoRes = btn.dataset.pickRes;
      render();
      window.scrollTo({ top: 0, behavior: "smooth" });
    });
  });

  render();
  probeBackend();
})();
