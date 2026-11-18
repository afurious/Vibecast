// === Imports
import React, { useState, useEffect } from "react";
import { Eye, EyeOff, Copy, Check, Radio, Activity, Globe, Wifi } from "lucide-react";

// === Interfaces
interface StreamMonitorProps {
  ingestKey: string;
  isLive: boolean;
  activeDestinationsCount: number;
}

// === Monitor Component
export function StreamMonitor({
  ingestKey,
  isLive,
  activeDestinationsCount,
}: StreamMonitorProps): React.JSX.Element {
  const [showKey, setShowKey] = useState<boolean>(false);
  const [copiedKey, setCopiedKey] = useState<boolean>(false);
  const [copiedUrl, setCopiedUrl] = useState<boolean>(false);
  const [elapsedSeconds, setElapsedSeconds] = useState<number>(0);

  const rtmpIngestUrl = "rtmp://localhost:1935/live";
  const whipIngestUrl = `http://localhost:8889/live/${ingestKey}`;

  useEffect(() => {
    let timer: NodeJS.Timeout | null = null;
    if (isLive) {
      timer = setInterval(() => {
        setElapsedSeconds((prev: number): number => prev + 1);
      }, 1000);
    } else {
      setElapsedSeconds(0);
    }
    return () => {
      if (timer) clearInterval(timer);
    };
  }, [isLive]);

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

  return (
    <div className="rounded-2xl bg-slate-900 border border-slate-800 p-6 flex flex-col gap-6 shadow-xl">
      {/* Broadcast Health Bar */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-4 border-b border-slate-800">
        <div className="flex items-center gap-3">
          <div
            className={`flex items-center gap-2 px-3 py-1.5 rounded-full text-xs font-semibold uppercase tracking-wider ${
              isLive
                ? "bg-rose-500/20 text-rose-400 border border-rose-500/30 animate-pulse"
                : "bg-slate-800 text-slate-400 border border-slate-700"
            }`}
          >
            <span
              className={`w-2 h-2 rounded-full ${
                isLive ? "bg-rose-500 shadow-sm shadow-rose-500" : "bg-slate-500"
              }`}
            />
            {isLive ? "Live Streaming" : "Offline"}
          </div>

          {isLive ? (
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
            <strong className="text-emerald-400 font-medium">1080p @ 6 Mbps</strong>
          </div>
          <div className="flex items-center gap-1.5">
            <Wifi className="w-3.5 h-3.5 text-sky-400" />
            <span>Transcode Overhead:</span>
            <strong className="text-sky-400 font-medium">0% (Packet Copy)</strong>
          </div>
        </div>
      </div>

      {/* Upstream Ingest Credentials */}
      <div className="flex flex-col gap-4">
        <div className="flex items-center justify-between">
          <div className="flex flex-col">
            <h3 className="text-sm font-semibold text-white">OBS / Hardware Encoder Ingest</h3>
            <p className="text-xs text-slate-400">
              Broadcast once to VibeCast. Our cloud fan-out worker replicates your stream to all connected socials.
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

        {/* Browser Studio WHIP link info */}
        <div className="rounded-xl bg-slate-950/60 border border-slate-850 p-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2 text-xs text-slate-400">
          <span>WebRTC WHIP Studio Ingest Endpoint:</span>
          <code className="text-indigo-400 font-mono bg-slate-900 px-2 py-0.5 rounded border border-slate-800 truncate max-w-md">
            {whipIngestUrl}
          </code>
        </div>
      </div>
    </div>
  );
}
