export type MediaMode = "video" | "audio" | "image";

export interface HealthResponse {
  ok: boolean;
  yt_dlp: string | null;
  ffmpeg: string | null;
  active_jobs: number;
}

export interface FormatInfo {
  format_id: string;
  ext: string;
  resolution: string | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  vcodec: string | null;
  acodec: string | null;
  filesize: number | null;
  filesize_approx: number | null;
  tbr: number | null;
  abr: number | null;
  vbr: number | null;
  format_note: string | null;
}

export interface ThumbnailInfo {
  id: string | null;
  url: string;
  width: number | null;
  height: number | null;
  resolution: string | null;
}

export interface PlaylistEntry {
  id: string | null;
  title: string | null;
  url: string | null;
  duration: number | null;
}

export interface InspectResponse {
  id: string;
  title: string;
  uploader: string | null;
  duration: number | null;
  view_count: number | null;
  upload_date: string | null;
  thumbnail: string | null;
  webpage_url: string | null;
  is_playlist: boolean;
  entries: PlaylistEntry[];
  formats: FormatInfo[];
  thumbnails: ThumbnailInfo[];
  subtitles: string[];
  auto_subtitles: string[];
  cached: boolean;
}

export interface VideoOptions {
  quality: string;
  format_id: string | null;
  container: string;
  codec_pref: string | null;
  write_subs: boolean;
  write_auto_subs: boolean;
  embed_subs: boolean;
  sub_lang: string | null;
  sub_format: string | null;
  sponsorblock_remove: string | null;
}

export interface AudioOptions {
  format: string;
  quality: string;
  embed_thumbnail: boolean;
  add_metadata: boolean;
}

export interface ImageOptions {
  mode: "thumbnail" | "all_thumbnails" | "frame";
  convert_format: string;
  frame_timestamp: string | null;
}

export interface CommonOptions {
  playlist_mode: "single" | "playlist";
  playlist_items: string | null;
  download_sections: string | null;
  rate_limit: string | null;
  use_aria2c: boolean;
  restrict_filenames: boolean;
  proxy: string | null;
}

export type JobEvent =
  | { type: "status"; status: string; message: string }
  | { type: "progress"; percent: number; speed: string; eta: string; downloaded: string; total: string }
  | { type: "log"; line: string }
  | { type: "completed"; filename: string; size_bytes: number }
  | { type: "error"; message: string };
