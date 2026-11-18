// === Imports
import React, { useState, useEffect } from "react";
import { X, ExternalLink, KeyRound, Radio, ShieldCheck, Copy, Check } from "lucide-react";

// === Interfaces
export interface RtmpPlatformConfig {
  id: string;
  name: string;
  defaultUrl: string;
  deepLink: string;
  deepLinkLabel: string;
  color: string;
}

interface RtmpModalProps {
  platform: RtmpPlatformConfig | null;
  isOpen: boolean;
  initialMode?: "oauth" | "rtmp";
  onClose: () => void;
  onSave: (
    platform: string,
    rtmpUrl: string,
    streamKey: string,
    accessToken?: string
  ) => Promise<void>;
  onConfigureOAuth?: (
    platform: string,
    clientId: string,
    clientSecret: string,
    redirectUri: string
  ) => Promise<void>;
}

const OAUTH_DEV_CONSOLES: Record<string, { url: string; label: string }> = {
  twitch: {
    url: "https://dev.twitch.tv/console/apps/create",
    label: "Open Twitch Developer Console (Register App)",
  },
  youtube: {
    url: "https://console.cloud.google.com/apis/credentials",
    label: "Open Google Cloud Console (OAuth 2.0 Client IDs)",
  },
  facebook: {
    url: "https://developers.facebook.com/apps",
    label: "Open Meta for Developers (App Dashboard)",
  },
};

// === Modal Component
export function RtmpModal({
  platform,
  isOpen,
  initialMode = "rtmp",
  onClose,
  onSave,
  onConfigureOAuth,
}: RtmpModalProps): React.JSX.Element | null {
  const [mode, setMode] = useState<"oauth" | "rtmp">(initialMode);
  const [rtmpUrl, setRtmpUrl] = useState<string>(platform ? platform.defaultUrl : "");
  const [streamKey, setStreamKey] = useState<string>("");
  const [accessToken, setAccessToken] = useState<string>("");
  const [oauthClientId, setOauthClientId] = useState<string>("");
  const [oauthClientSecret, setOauthClientSecret] = useState<string>("");
  const [copiedRedirect, setCopiedRedirect] = useState<boolean>(false);
  const [isSaving, setIsSaving] = useState<boolean>(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    if (platform) {
      setRtmpUrl(platform.defaultUrl);
      setStreamKey("");
      setAccessToken("");
      setOauthClientId("");
      setOauthClientSecret("");
      setErrorMessage(null);
      setMode(initialMode);
    }
  }, [platform, initialMode]);

  if (!isOpen || !platform) {
    return null;
  }

  const isFacebook = platform.id === "facebook";
  const supportsOAuth = Boolean(OAUTH_DEV_CONSOLES[platform.id]);
  const origin = typeof window !== "undefined" ? window.location.origin : "http://localhost:3000";
  const redirectUri = `${origin}/api/oauth/callback/${platform.id}`;
  const devConsole = OAUTH_DEV_CONSOLES[platform.id];

  const handleCopyRedirect = async (): Promise<void> => {
    try {
      await navigator.clipboard.writeText(redirectUri);
      setCopiedRedirect(true);
      setTimeout(() => setCopiedRedirect(false), 2000);
    } catch {
      // Ignore clipboard error
    }
  };

  const handleOAuthSetupSubmit = async (e: React.FormEvent<HTMLFormElement>): Promise<void> => {
    e.preventDefault();
    setErrorMessage(null);

    if (!oauthClientId.trim() || !oauthClientSecret.trim()) {
      setErrorMessage("Both OAuth Client ID and Client Secret are required.");
      return;
    }

    if (!onConfigureOAuth) return;

    try {
      setIsSaving(true);
      await onConfigureOAuth(
        platform.id,
        oauthClientId.trim(),
        oauthClientSecret.trim(),
        redirectUri
      );
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : "Failed to configure OAuth";
      setErrorMessage(message);
    } finally {
      setIsSaving(false);
    }
  };

  const handleFormSubmit = async (e: React.FormEvent<HTMLFormElement>): Promise<void> => {
    e.preventDefault();
    setErrorMessage(null);

    if (!rtmpUrl.trim() || (!streamKey.trim() && !accessToken.trim())) {
      setErrorMessage(
        isFacebook
          ? "Please enter either a Facebook Access Token (for auto-live) or a Stream Key."
          : "Both Server URL and Stream Key are required."
      );
      return;
    }

    try {
      setIsSaving(true);
      await onSave(
        platform.id,
        rtmpUrl.trim(),
        streamKey.trim(),
        accessToken.trim() || undefined
      );
      setStreamKey("");
      setAccessToken("");
      onClose();
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : "Failed to save destination";
      setErrorMessage(message);
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4">
      <div className="w-full max-w-lg rounded-2xl bg-slate-900 border border-slate-800 shadow-2xl p-6 flex flex-col gap-6">
        {/* Header */}
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className={`w-10 h-10 rounded-xl flex items-center justify-center font-bold text-white ${platform.color}`}>
              {platform.name.charAt(0)}
            </div>
            <div className="flex flex-col">
              <h3 className="text-lg font-semibold text-white">Connect {platform.name}</h3>
              <p className="text-xs text-slate-400">Enter your RTMP stream key and server endpoint</p>
            </div>
          </div>
          <button
            onClick={onClose}
            type="button"
            className="rounded-lg p-2 text-slate-400 hover:text-white hover:bg-slate-800 transition"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Mode Switcher for OAuth Platforms */}
        {supportsOAuth ? (
          <div className="flex rounded-xl bg-slate-950 p-1 border border-slate-800">
            <button
              type="button"
              onClick={(): void => {
                setMode("oauth");
                setErrorMessage(null);
              }}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                mode === "oauth"
                  ? "bg-indigo-600 text-white shadow-md"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              1-Click OAuth Auto-Fetch
            </button>
            <button
              type="button"
              onClick={(): void => {
                setMode("rtmp");
                setErrorMessage(null);
              }}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                mode === "rtmp"
                  ? "bg-indigo-600 text-white shadow-md"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Manual Stream Key / Token
            </button>
          </div>
        ) : null}

        {/* Error Notification */}
        {errorMessage ? (
          <div className="rounded-lg bg-rose-500/10 border border-rose-500/20 px-3 py-2 text-xs text-rose-400">
            {errorMessage}
          </div>
        ) : null}

        {supportsOAuth && mode === "oauth" ? (
          <form onSubmit={handleOAuthSetupSubmit} className="flex flex-col gap-4">
            <div className="rounded-xl bg-indigo-500/10 border border-indigo-500/20 p-3.5 flex flex-col gap-2">
              <span className="text-xs font-semibold text-indigo-300 flex items-center gap-1.5">
                <ShieldCheck className="w-4 h-4 text-indigo-400" />
                One-Time {platform.name} OAuth App Setup
              </span>
              <span className="text-[11px] text-slate-300 leading-relaxed">
                Enter your {platform.name} OAuth App credentials once below. Once saved, clicking{" "}
                <strong>1-Click OAuth</strong> opens {platform.name} directly and automatically fetches every user&apos;s username and stream key without manual entry.
              </span>
              {devConsole ? (
                <a
                  href={devConsole.url}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-400 hover:text-emerald-300 underline pt-0.5"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  {devConsole.label}
                </a>
              ) : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">
                1. Paste this OAuth Redirect URL into {platform.name} Developer Console:
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  readOnly
                  value={redirectUri}
                  className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3 py-2 text-xs font-mono text-indigo-300 select-all focus:outline-none"
                />
                <button
                  type="button"
                  onClick={handleCopyRedirect}
                  className="p-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 hover:text-white transition flex-shrink-0"
                  title="Copy Redirect URL"
                >
                  {copiedRedirect ? (
                    <Check className="w-4 h-4 text-emerald-400" />
                  ) : (
                    <Copy className="w-4 h-4" />
                  )}
                </button>
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">
                2. {platform.name} Client ID / App ID
              </label>
              <input
                type="text"
                value={oauthClientId}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void =>
                  setOauthClientId(e.target.value)
                }
                placeholder={`Paste ${platform.name} Client ID`}
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-xs text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500 font-mono"
                required
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">
                3. {platform.name} Client Secret / App Secret
              </label>
              <input
                type="password"
                value={oauthClientSecret}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void =>
                  setOauthClientSecret(e.target.value)
                }
                placeholder={`Paste ${platform.name} Client Secret`}
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-xs text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500 font-mono"
                required
              />
            </div>

            <div className="flex items-center justify-end gap-3 pt-2">
              <button
                type="button"
                onClick={onClose}
                disabled={isSaving}
                className="rounded-xl px-4 py-2 text-sm font-medium text-slate-400 hover:text-white hover:bg-slate-800 transition"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={isSaving}
                className="rounded-xl bg-indigo-600 hover:bg-indigo-500 px-5 py-2 text-sm font-semibold text-white shadow-lg shadow-indigo-600/30 transition disabled:opacity-50"
              >
                {isSaving ? "Connecting..." : `Save & Open ${platform.name}`}
              </button>
            </div>
          </form>
        ) : (
          <>
            {/* Deep-link Action Drawer */}
            <div className="rounded-xl bg-slate-850/80 border border-slate-800 p-4 flex flex-col gap-2">
              <span className="text-xs font-medium text-slate-300">Need your stream credentials?</span>
              <a
                href={platform.deepLink}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-2 text-xs font-semibold text-emerald-400 hover:text-emerald-300 hover:underline"
              >
                <ExternalLink className="w-4 h-4" />
                {platform.deepLinkLabel}
              </a>
            </div>

            {/* Form */}
            <form onSubmit={handleFormSubmit} className="flex flex-col gap-4">
          <div className="flex flex-col gap-1.5">
            <label className="text-xs font-medium text-slate-300 flex items-center gap-1.5">
              <Radio className="w-3.5 h-3.5 text-slate-400" />
              Server Ingest URL
            </label>
            <input
              type="text"
              value={rtmpUrl}
              onChange={(e: React.ChangeEvent<HTMLInputElement>): void => setRtmpUrl(e.target.value)}
              placeholder="rtmp://live.example.com/app"
              className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-sm text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-transparent"
              required
            />
          </div>

          {isFacebook ? (
            <div className="flex flex-col gap-1.5 rounded-xl bg-blue-500/5 border border-blue-500/20 p-3.5">
              <div className="flex items-center justify-between gap-2">
                <label className="text-xs font-semibold text-blue-300 flex items-center gap-1.5">
                  <KeyRound className="w-3.5 h-3.5 text-blue-400" />
                  Facebook Access Token (1-Click Auto-Live with Title &amp; Description)
                </label>
                <a
                  href="https://developers.facebook.com/tools/explorer"
                  target="_blank"
                  rel="noopener noreferrer"
                  className="text-[11px] font-semibold text-blue-400 hover:text-blue-300 underline"
                >
                  Get Token (publish_video)
                </a>
              </div>
              <input
                type="password"
                value={accessToken}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void =>
                  setAccessToken(e.target.value)
                }
                placeholder="Paste EAA... token to go live automatically without opening Facebook"
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2 text-xs text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-blue-500 font-mono"
              />
              <span className="text-[11px] text-slate-400">
                With an Access Token, clicking &ldquo;Go Live&rdquo; in VibeCast creates and publishes your Facebook Live post immediately using your VibeCast Title &amp; Description.
              </span>
            </div>
          ) : null}

          <div className="flex flex-col gap-1.5">
            <label className="text-xs font-medium text-slate-300 flex items-center gap-1.5">
              <KeyRound className="w-3.5 h-3.5 text-slate-400" />
              {isFacebook
                ? "Or Manual Stream Key (Optional if Access Token is provided above)"
                : "Stream Key (Encrypted with AES-256-GCM)"}
            </label>
            <input
              type="password"
              value={streamKey}
              onChange={(e: React.ChangeEvent<HTMLInputElement>): void => setStreamKey(e.target.value)}
              placeholder={isFacebook ? "FB-... (leave blank if using Access Token)" : "Paste secret stream key"}
              className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-sm text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-transparent font-mono"
              required={!isFacebook || !accessToken.trim()}
            />
          </div>

          <div className="flex items-center justify-end gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              disabled={isSaving}
              className="rounded-xl px-4 py-2 text-sm font-medium text-slate-400 hover:text-white hover:bg-slate-800 transition"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isSaving}
              className="rounded-xl bg-indigo-600 hover:bg-indigo-500 px-5 py-2 text-sm font-semibold text-white shadow-lg shadow-indigo-600/30 transition disabled:opacity-50"
            >
              {isSaving ? "Saving..." : "Save Destination"}
            </button>
          </div>
        </form>
          </>
        )}
      </div>
    </div>
  );
}
