// === Imports
import React, { useState, useEffect, useRef } from "react";
import {
  Eye,
  EyeOff,
  Copy,
  Check,
  Radio,
  Activity,
  Globe,
  Wifi,
  Video,
  MonitorUp,
  Play,
  Square,
} from "lucide-react";

// === Interfaces
interface StreamMonitorProps {
  ingestKey: string;
  isLive: boolean;
  activeDestinationsCount: number;
  activeTitle?: string | null;
  activeDescription?: string | null;
  onStreamStateChange?: () => void;
}

// === Monitor Component
export function StreamMonitor({
  ingestKey,
  isLive,
  activeDestinationsCount,
  activeTitle,
  activeDescription,
  onStreamStateChange,
}: StreamMonitorProps): React.JSX.Element {
  const [showKey, setShowKey] = useState<boolean>(false);
  const [copiedKey, setCopiedKey] = useState<boolean>(false);
  const [copiedUrl, setCopiedUrl] = useState<boolean>(false);
  const [elapsedSeconds, setElapsedSeconds] = useState<number>(0);
  const [broadcastMode, setBroadcastMode] = useState<"idle" | "camera" | "screen" | "test">("idle");
  const [streamTitle, setStreamTitle] = useState<string>("");
  const [streamDescription, setStreamDescription] = useState<string>("");
  const [studioError, setStudioError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState<boolean>(false);

  const videoRef = useRef<HTMLVideoElement | null>(null);
  const mediaStreamRef = useRef<MediaStream | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const uploadChainRef = useRef<Promise<void>>(Promise.resolve());

  const rtmpIngestUrl = "rtmp://localhost:1935/live";

  const getToken = (): string | null => {
    if (typeof window !== "undefined") {
      return localStorage.getItem("vibecast_token");
    }
    return null;
  };

  useEffect(() => {
    let timer: NodeJS.Timeout | null = null;
    if (isLive || broadcastMode !== "idle") {
      timer = setInterval(() => {
        setElapsedSeconds((prev: number): number => prev + 1);
      }, 1000);
    } else {
      setElapsedSeconds(0);
    }
    return () => {
      if (timer) clearInterval(timer);
    };
  }, [isLive, broadcastMode]);

  useEffect(() => {
    if ((broadcastMode === "camera" || broadcastMode === "screen") && videoRef.current && mediaStreamRef.current) {
      videoRef.current.srcObject = mediaStreamRef.current;
      void videoRef.current.play().catch(() => {
        // Ignore autoplay warning on muted element
      });
    }
  }, [broadcastMode]);

  useEffect(() => {
    return () => {
      if (recorderRef.current && recorderRef.current.state !== "inactive") {
        recorderRef.current.stop();
      }
      if (mediaStreamRef.current) {
        mediaStreamRef.current.getTracks().forEach((t) => t.stop());
      }
    };
  }, []);

  const cleanupLocalMedia = (): void => {
    if (recorderRef.current && recorderRef.current.state !== "inactive") {
      try {
        recorderRef.current.stop();
      } catch {
        // Ignore stop error
      }
    }
    recorderRef.current = null;

    if (mediaStreamRef.current) {
      mediaStreamRef.current.getTracks().forEach((t) => t.stop());
      mediaStreamRef.current = null;
    }

    if (videoRef.current) {
      videoRef.current.srcObject = null;
    }
  };

  const validateMetadata = (): boolean => {
    if (!streamTitle.trim() || !streamDescription.trim()) {
      setStudioError("Please enter both a Stream Title and Stream Description before going live.");
      return false;
    }
    return true;
  };

  const startMediaCapture = async (mode: "camera" | "screen"): Promise<void> => {
    setStudioError(null);
    if (!validateMetadata()) return;

    const token = getToken();
    if (!token) return;

    try {
      setIsBusy(true);
      cleanupLocalMedia();

      const stream =
        mode === "camera"
          ? await navigator.mediaDevices.getUserMedia({
              video: { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 30 } },
              audio: true,
            })
          : await navigator.mediaDevices.getDisplayMedia({
              video: { frameRate: { ideal: 30 } },
              audio: true,
            });

      const startRes = await fetch("/api/stream/browser/start", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${token}`,
        },
        body: JSON.stringify({
          title: streamTitle.trim(),
          description: streamDescription.trim(),
        }),
      });

      if (!startRes.ok) {
        stream.getTracks().forEach((t) => t.stop());
        const errData = await startRes.json().catch(() => ({}));
        throw new Error(errData.error || "Failed to initialize browser broadcast pipeline");
      }

      mediaStreamRef.current = stream;
      setBroadcastMode(mode);
      if (videoRef.current) {
        videoRef.current.srcObject = stream;
        void videoRef.current.play().catch(() => {});
      }

      const preferredTypes = [
        "video/webm;codecs=h264,opus",
        "video/webm;codecs=vp8,opus",
        "video/webm",
      ];
      const mimeType =
        preferredTypes.find((t) => MediaRecorder.isTypeSupported(t)) || "video/webm";

      const recorder = new MediaRecorder(stream, {
        mimeType,
        videoBitsPerSecond: 2500000,
        audioBitsPerSecond: 128000,
      });

      uploadChainRef.current = Promise.resolve();

      recorder.ondataavailable = (event: BlobEvent): void => {
        if (event.data && event.data.size > 0) {
          const currentToken = getToken();
          if (!currentToken) return;
          uploadChainRef.current = uploadChainRef.current
            .then(async () => {
              const buf = await event.data.arrayBuffer();
              await fetch("/api/stream/browser/chunk", {
                method: "POST",
                headers: {
                  Authorization: `Bearer ${currentToken}`,
                  "Content-Type": "application/octet-stream",
                },
                body: buf,
              });
            })
            .catch(() => {
              // Ignore transient chunk error
            });
        }
      };

      stream.getVideoTracks()[0]?.addEventListener("ended", () => {
        void handleStopBroadcast();
      });

      recorder.start(250);
      recorderRef.current = recorder;
      setTimeout(() => {
        if (onStreamStateChange) onStreamStateChange();
      }, 1500);
    } catch (err: unknown) {
      cleanupLocalMedia();
      const msg = err instanceof Error ? err.message : "Could not access camera/screen";
      setStudioError(msg);
    } finally {
      setIsBusy(false);
    }
  };

  const handleStartTestStream = async (): Promise<void> => {
    setStudioError(null);
    if (!validateMetadata()) return;

    const token = getToken();
    if (!token) return;

    try {
      setIsBusy(true);
      cleanupLocalMedia();

      const res = await fetch("/api/stream/test/start", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${token}`,
        },
        body: JSON.stringify({
          title: streamTitle.trim(),
          description: streamDescription.trim(),
        }),
      });

      if (!res.ok) {
        const errData = await res.json().catch(() => ({}));
        throw new Error(errData.error || "Failed to start test stream");
      }

      setBroadcastMode("test");
      setTimeout(() => {
        if (onStreamStateChange) onStreamStateChange();
      }, 1500);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "Failed to start test broadcast";
      setStudioError(msg);
    } finally {
      setIsBusy(false);
    }
  };

  const handleStopBroadcast = async (): Promise<void> => {
    setStudioError(null);
    const token = getToken();
    setIsBusy(true);
    cleanupLocalMedia();

    try {
      if (token) {
        await fetch("/api/stream/stop", {
          method: "POST",
          headers: { Authorization: `Bearer ${token}` },
        });
      }
    } finally {
      setBroadcastMode("idle");
      setIsBusy(false);
      if (onStreamStateChange) onStreamStateChange();
    }
  };

  const copyToClipboard = async (text: string, isKey: boolean): Promise<void> => {
    try {
      await navigator.clipboard.writeText(text);
      if (isKey) {
        setCopiedKey(true);
        setTimeout(() => setCopiedKey(false), 2000);
      } else {
        setCopiedUrl(true);
        setTimeout(() => setCopiedUrl(false), 2000);
      }
    } catch {
      // Fallback if clipboard API is restricted
    }
  };

  const formatElapsedTime = (totalSeconds: number): string => {
    const hours = Math.floor(totalSeconds / 3600);
    const minutes = Math.floor((totalSeconds % 3600) / 60);
    const seconds = totalSeconds % 60;
    const pad = (n: number): string => (n < 10 ? `0${n}` : `${n}`);
    return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}`;
  };

  const isBroadcasting = isLive || broadcastMode !== "idle";

  return (
    <div className="rounded-2xl bg-slate-900 border border-slate-800 p-6 flex flex-col gap-6 shadow-xl">
      {/* Broadcast Health Bar */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-4 border-b border-slate-800">
        <div className="flex items-center gap-3">
          <div
            className={`flex items-center gap-2 px-3 py-1.5 rounded-full text-xs font-semibold uppercase tracking-wider ${
              isBroadcasting
                ? "bg-rose-500/20 text-rose-400 border border-rose-500/30 animate-pulse"
                : "bg-slate-800 text-slate-400 border border-slate-700"
            }`}
          >
            <span
              className={`w-2 h-2 rounded-full ${
                isBroadcasting ? "bg-rose-500 shadow-sm shadow-rose-500" : "bg-slate-500"
              }`}
            />
            {isBroadcasting ? "Live Streaming" : "Offline"}
          </div>

          {isBroadcasting ? (
            <span className="text-xs font-mono font-medium text-slate-300 bg-slate-800/80 px-2.5 py-1 rounded-md">
              {formatElapsedTime(elapsedSeconds)}
            </span>
          ) : null}
        </div>

        {/* Real-time Metrics */}
        <div className="flex items-center gap-4 text-xs text-slate-400">
          <div className="flex items-center gap-1.5">
            <Radio className="w-3.5 h-3.5 text-indigo-400" />
            <span>Fanning out to:</span>
            <strong className="text-white font-medium">{activeDestinationsCount} destinations</strong>
          </div>
          <div className="flex items-center gap-1.5">
            <Activity className="w-3.5 h-3.5 text-emerald-400" />
            <span>Pass-through:</span>
            <strong className="text-emerald-400 font-medium">720p/1080p Live</strong>
          </div>
          <div className="flex items-center gap-1.5">
            <Wifi className="w-3.5 h-3.5 text-sky-400" />
            <span>Fan-Out Overhead:</span>
            <strong className="text-sky-400 font-medium">0% (Packet Copy)</strong>
          </div>
        </div>
      </div>

      {/* Built-in Browser Broadcast Studio */}
      <div className="rounded-2xl bg-slate-950/80 border border-slate-800 p-5 flex flex-col gap-4">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex flex-col">
            <h3 className="text-sm font-semibold text-white flex items-center gap-2">
              <Video className="w-4 h-4 text-indigo-400" />
              Browser Live Broadcast Studio
            </h3>
            <p className="text-xs text-slate-400">
              Stream directly from your browser camera, screen share, or a live 720p test feed to all enabled destinations.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {!isBroadcasting ? (
              <>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={(): Promise<void> => startMediaCapture("camera")}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-500 px-3.5 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-600/25 transition disabled:opacity-50"
                >
                  <Video className="w-3.5 h-3.5" />
                  Go Live (Camera)
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={(): Promise<void> => startMediaCapture("screen")}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 px-3.5 py-2 text-xs font-semibold text-white transition disabled:opacity-50"
                >
                  <MonitorUp className="w-3.5 h-3.5 text-sky-400" />
                  Share Screen
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={handleStartTestStream}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600/20 hover:bg-emerald-600/30 border border-emerald-500/30 px-3.5 py-2 text-xs font-semibold text-emerald-300 transition disabled:opacity-50"
                >
                  <Play className="w-3.5 h-3.5" />
                  Start Test Broadcast
                </button>
              </>
            ) : (
              <button
                type="button"
                disabled={isBusy}
                onClick={handleStopBroadcast}
                className="inline-flex items-center gap-1.5 rounded-xl bg-rose-600 hover:bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-600/30 transition disabled:opacity-50"
              >
                <Square className="w-3.5 h-3.5 fill-current" />
                Stop Broadcast
              </button>
            )}
          </div>
        </div>

        {studioError ? (
          <div className="rounded-xl bg-rose-500/10 border border-rose-500/20 px-3.5 py-2 text-xs text-rose-400">
            {studioError}
          </div>
        ) : null}

        {/* Stream Title & Description Fields (Required Before Going Live) */}
        {!isBroadcasting ? (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">
                Stream Title <span className="text-rose-400">*</span>
              </label>
              <input
                type="text"
                value={streamTitle}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void => {
                  setStreamTitle(e.target.value);
                  if (studioError) setStudioError(null);
                }}
                placeholder="e.g., Live Q&A and Hangout!"
                className="w-full rounded-xl bg-slate-900 border border-slate-800 px-3.5 py-2 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:ring-2 focus:ring-indigo-500"
                required
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">
                Stream Description <span className="text-rose-400">*</span>
              </label>
              <input
                type="text"
                value={streamDescription}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void => {
                  setStreamDescription(e.target.value);
                  if (studioError) setStudioError(null);
                }}
                placeholder="Describe what your live stream is about..."
                className="w-full rounded-xl bg-slate-900 border border-slate-800 px-3.5 py-2 text-xs text-slate-100 placeholder:text-slate-500 focus:outline-none focus:ring-2 focus:ring-indigo-500"
                required
              />
            </div>
          </div>
        ) : (
          <div className="rounded-xl bg-slate-900/90 border border-slate-800 px-4 py-2.5 flex flex-col gap-0.5">
            <span className="text-xs font-bold text-white">
              {streamTitle || activeTitle || "Live Broadcast"}
            </span>
            <span className="text-xs text-slate-400">
              {streamDescription || activeDescription || ""}
            </span>
          </div>
        )}

        {/* Video Preview Area */}
        <div
          className={`relative w-full overflow-hidden rounded-xl border border-slate-800 bg-slate-900 flex items-center justify-center ${
            broadcastMode === "camera" || broadcastMode === "screen" ? "h-72" : "h-28"
          }`}
        >
          <video
            ref={videoRef}
            autoPlay
            muted
            playsInline
            className={`w-full h-full object-contain ${
              broadcastMode === "camera" || broadcastMode === "screen" ? "block" : "hidden"
            }`}
          />
          {broadcastMode !== "camera" && broadcastMode !== "screen" ? (
            <div className="flex flex-col items-center gap-1.5 text-center px-4">
              {broadcastMode === "test" || isLive ? (
                <>
                  <span className="text-xs font-semibold text-emerald-400 flex items-center gap-1.5">
                    <span className="w-2 h-2 rounded-full bg-emerald-400 animate-ping" />
                    Broadcasting Live 720p Stream to {activeDestinationsCount} Active Destination(s)
                  </span>
                  <span className="text-[11px] text-slate-400">
                    Check your Facebook Live Producer / YouTube Studio preview to see the incoming video feed.
                  </span>
                </>
              ) : (
                <span className="text-xs text-slate-500">
                  Click &ldquo;Go Live (Camera)&rdquo;, &ldquo;Share Screen&rdquo;, or &ldquo;Start Test Broadcast&rdquo; above to begin streaming.
                </span>
              )}
            </div>
          ) : null}
        </div>
      </div>

      {/* Upstream Ingest Credentials */}
      <div className="flex flex-col gap-4">
        <div className="flex items-center justify-between">
          <div className="flex flex-col">
            <h3 className="text-sm font-semibold text-white">OBS / External Encoder Ingest</h3>
            <p className="text-xs text-slate-400">
              Prefer OBS? Broadcast once to VibeCast and our fan-out worker replicates your stream to all connected socials.
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* RTMP Server URL */}
          <div className="flex flex-col gap-1.5">
            <label className="text-xs font-medium text-slate-300 flex items-center gap-1.5">
              <Globe className="w-3.5 h-3.5 text-slate-400" />
              RTMP Server Ingest URL
            </label>
            <div className="flex items-center gap-2">
              <input
                type="text"
                readOnly
                value={rtmpIngestUrl}
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2 text-xs font-mono text-slate-200 select-all focus:outline-none"
              />
              <button
                onClick={(): Promise<void> => copyToClipboard(rtmpIngestUrl, false)}
                className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white transition flex-shrink-0"
                title="Copy RTMP URL"
              >
                {copiedUrl ? <Check className="w-4 h-4 text-emerald-400" /> : <Copy className="w-4 h-4" />}
              </button>
            </div>
          </div>

          {/* Upstream Stream Key */}
          <div className="flex flex-col gap-1.5">
            <label className="text-xs font-medium text-slate-300 flex items-center gap-1.5">
              <Radio className="w-3.5 h-3.5 text-slate-400" />
              Your Private Stream Key
            </label>
            <div className="flex items-center gap-2">
              <input
                type={showKey ? "text" : "password"}
                readOnly
                value={ingestKey || "vcast_live_loading"}
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2 text-xs font-mono text-slate-200 select-all focus:outline-none"
              />
              <button
                onClick={(): void => setShowKey(!showKey)}
                className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white transition flex-shrink-0"
                title={showKey ? "Hide stream key" : "Show stream key"}
              >
                {showKey ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
              </button>
              <button
                onClick={(): Promise<void> => copyToClipboard(ingestKey, true)}
                className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white transition flex-shrink-0"
                title="Copy Stream Key"
              >
                {copiedKey ? <Check className="w-4 h-4 text-emerald-400" /> : <Copy className="w-4 h-4" />}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
