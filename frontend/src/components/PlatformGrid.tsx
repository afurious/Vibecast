// === Imports
import React from "react";
import { CheckCircle2, Power, Trash2, ExternalLink } from "lucide-react";
import { RtmpPlatformConfig } from "./RtmpModal";

// === Interfaces
export interface DestinationItem {
  id: string;
  platform: string;
  platform_username: string | null;
  rtmp_ingest_url: string;
  is_enabled: boolean;
  token_expires_at?: string | null;
  created_at: string;
}

interface PlatformDefinition {
  id: string;
  name: string;
  isOAuth: boolean;
  badge: string;
  color: string;
  rtmpConfig?: RtmpPlatformConfig;
}

interface PlatformGridProps {
  destinations: DestinationItem[];
  onConnectOAuth: (platform: string) => void;
  onOpenRtmpDrawer: (platform: RtmpPlatformConfig) => void;
  onToggleDestination: (id: string, currentState: boolean) => Promise<void>;
  onDeleteDestination: (id: string) => Promise<void>;
}

// === Static Platform Definitions
export const PLATFORMS: PlatformDefinition[] = [
  {
    id: "twitch",
    name: "Twitch",
    isOAuth: true,
    badge: "1-Click OAuth / RTMP",
    color: "bg-purple-600",
    rtmpConfig: {
      id: "twitch",
      name: "Twitch",
      defaultUrl: "rtmp://live.twitch.tv/app",
      deepLink: "https://dashboard.twitch.tv/settings/stream",
      deepLinkLabel: "Open Twitch Creator Dashboard",
      color: "bg-purple-600",
    },
  },
  {
    id: "youtube",
    name: "YouTube Live",
    isOAuth: true,
    badge: "1-Click OAuth / RTMP",
    color: "bg-red-600",
    rtmpConfig: {
      id: "youtube",
      name: "YouTube Live",
      defaultUrl: "rtmp://a.rtmp.youtube.com/live2",
      deepLink: "https://studio.youtube.com",
      deepLinkLabel: "Open YouTube Studio Live Control Room",
      color: "bg-red-600",
    },
  },
  {
    id: "facebook",
    name: "Facebook Live",
    isOAuth: true,
    badge: "1-Click OAuth / RTMP",
    color: "bg-blue-600",
    rtmpConfig: {
      id: "facebook",
      name: "Facebook Live",
      defaultUrl: "rtmps://live-api-s.facebook.com:443/rtmp",
      deepLink: "https://www.facebook.com/live/producer",
      deepLinkLabel: "Open Facebook Live Producer",
      color: "bg-blue-600",
    },
  },
  {
    id: "tiktok",
    name: "TikTok LIVE",
    isOAuth: false,
    badge: "RTMP Drawer",
    color: "bg-pink-600",
    rtmpConfig: {
      id: "tiktok",
      name: "TikTok LIVE",
      defaultUrl: "rtmp://live-upload.tiktok.com/live",
      deepLink: "https://www.tiktok.com/live/creator-hub",
      deepLinkLabel: "Open TikTok LIVE Creator Center",
      color: "bg-pink-600",
    },
  },
  {
    id: "instagram",
    name: "Instagram Live",
    isOAuth: false,
    badge: "RTMP Drawer",
    color: "bg-rose-500",
    rtmpConfig: {
      id: "instagram",
      name: "Instagram Live",
      defaultUrl: "rtmps://live-upload.instagram.com:443/rtmp",
      deepLink: "https://www.instagram.com/live/producer",
      deepLinkLabel: "Open Instagram Live Producer",
      color: "bg-rose-500",
    },
  },
  {
    id: "kick",
    name: "Kick",
    isOAuth: false,
    badge: "RTMP Drawer",
    color: "bg-emerald-600",
    rtmpConfig: {
      id: "kick",
      name: "Kick",
      defaultUrl: "rtmps://fa723710ecf3.global-contribute.live-video.net:443/app",
      deepLink: "https://kick.com/dashboard/settings/stream",
      deepLinkLabel: "Open Kick Creator Settings",
      color: "bg-emerald-600",
    },
  },
  {
    id: "bigo",
    name: "Bigo Live",
    isOAuth: false,
    badge: "RTMP / OBS Key",
    color: "bg-teal-500",
    rtmpConfig: {
      id: "bigo",
      name: "Bigo Live",
      defaultUrl: "rtmp://live.bigo.tv/live",
      deepLink: "https://www.bigo.tv",
      deepLinkLabel: "Open Bigo Live (bigo.tv)",
      color: "bg-teal-500",
    },
  },
  {
    id: "x",
    name: "X (Twitter)",
    isOAuth: false,
    badge: "RTMP / Live Studio",
    color: "bg-black border border-slate-700",
    rtmpConfig: {
      id: "x",
      name: "X (Twitter)",
      defaultUrl: "rtmp://va.pscp.tv:80/x",
      deepLink: "https://studio.x.com/producer",
      deepLinkLabel: "Open X Media Studio Producer (studio.x.com)",
      color: "bg-black border border-slate-700",
    },
  },
];

// === Grid Component
export function PlatformGrid({
  destinations,
  onConnectOAuth,
  onOpenRtmpDrawer,
  onToggleDestination,
  onDeleteDestination,
}: PlatformGridProps): React.JSX.Element {
  const getConnectedAccount = (platformId: string): DestinationItem | undefined => {
    return destinations.find((d: DestinationItem) => d.platform === platformId);
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between">
        <h2 className="text-xl font-bold text-white tracking-tight">Stream Destinations</h2>
        <span className="text-xs text-slate-400">
          {destinations.filter((d) => d.is_enabled).length} of {destinations.length} active
        </span>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {PLATFORMS.map((platform: PlatformDefinition) => {
          const connected = getConnectedAccount(platform.id);

          return (
            <div
              key={platform.id}
              className={`rounded-2xl border p-5 flex flex-col justify-between gap-4 transition duration-200 ${
                connected
                  ? connected.is_enabled
                    ? "bg-slate-900 border-indigo-500/40 shadow-lg shadow-indigo-950/20"
                    : "bg-slate-900/60 border-slate-800"
                  : "bg-slate-900/40 border-slate-800/80 hover:border-slate-700"
              }`}
            >
              {/* Card Header */}
              <div className="flex items-start justify-between gap-3">
                <div className="flex items-center gap-3">
                  <div
                    className={`w-10 h-10 rounded-xl flex items-center justify-center font-bold text-white shadow-md ${platform.color}`}
                  >
                    {platform.name.charAt(0)}
                  </div>
                  <div className="flex flex-col">
                    <span className="font-semibold text-white text-sm">{platform.name}</span>
                    <span className="text-xs text-slate-400">
                      {connected ? (
                        <span className="text-emerald-400 flex items-center gap-1">
                          <CheckCircle2 className="w-3 h-3" />
                          {connected.platform_username || "Connected"}
                        </span>
                      ) : (
                        platform.badge
                      )}
                    </span>
                  </div>
                </div>

                {connected ? (
                  <button
                    onClick={(): Promise<void> =>
                      onToggleDestination(connected.id, connected.is_enabled)
                    }
                    title={connected.is_enabled ? "Turn destination off" : "Turn destination on"}
                    className={`p-2 rounded-xl border transition ${
                      connected.is_enabled
                        ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-400 hover:bg-emerald-500/20"
                        : "bg-slate-800 border-slate-700 text-slate-500 hover:text-slate-300"
                    }`}
                  >
                    <Power className="w-4 h-4" />
                  </button>
                ) : null}
              </div>

              {/* Card Bottom Actions */}
              <div className="flex items-center justify-between pt-2 border-t border-slate-800/60">
                {connected ? (
                  <div className="flex items-center justify-between w-full">
                    <span
                      className={`text-xs px-2.5 py-1 rounded-full font-medium ${
                        connected.is_enabled
                          ? "bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
                          : "bg-slate-800 text-slate-400"
                      }`}
                    >
                      {connected.is_enabled ? "Broadcasting Enabled" : "Disabled"}
                    </span>
                    <button
                      onClick={(): Promise<void> => onDeleteDestination(connected.id)}
                      title="Disconnect channel"
                      className="text-slate-500 hover:text-rose-400 p-1.5 rounded-lg hover:bg-rose-500/10 transition"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                ) : platform.isOAuth ? (
                  <div className="flex items-center gap-2 w-full">
                    <button
                      onClick={(): void => onConnectOAuth(platform.id)}
                      className="flex-1 inline-flex items-center justify-center gap-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 px-3 py-2 text-xs font-semibold text-white transition"
                    >
                      1-Click OAuth
                    </button>
                    {platform.rtmpConfig ? (
                      <button
                        onClick={(): void => {
                          if (platform.rtmpConfig) {
                            onOpenRtmpDrawer(platform.rtmpConfig);
                          }
                        }}
                        className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-slate-800/70 hover:bg-slate-700 border border-slate-700/60 px-3 py-2 text-xs font-semibold text-slate-300 hover:text-white transition"
                        title="Connect manually using RTMP Stream Key"
                      >
                        <ExternalLink className="w-3.5 h-3.5" />
                        Stream Key
                      </button>
                    ) : null}
                  </div>
                ) : (
                  <button
                    onClick={(): void => {
                      if (platform.rtmpConfig) {
                        onOpenRtmpDrawer(platform.rtmpConfig);
                      }
                    }}
                    className="w-full inline-flex items-center justify-center gap-2 rounded-xl bg-slate-800 hover:bg-slate-700 px-4 py-2 text-xs font-semibold text-white transition"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    Add Stream Key
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
