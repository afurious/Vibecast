"use client";

// === Imports
import React, { useState, useEffect, useCallback } from "react";
import { useRouter } from "next/navigation";
import { Radio, RefreshCw, LogOut, Cast } from "lucide-react";
import { PlatformGrid, DestinationItem, PLATFORMS } from "@/components/PlatformGrid";
import { RtmpModal, RtmpPlatformConfig } from "@/components/RtmpModal";
import { StreamMonitor } from "@/components/StreamMonitor";

// === Interfaces
interface UserProfile {
  user_id: string;
  email: string;
  ingest_stream_key: string;
}

interface StreamStatus {
  is_live: boolean;
  active_destinations: number;
  session_id: string | null;
  started_at: string | null;
  title?: string | null;
  description?: string | null;
}

// === Dashboard Component
export default function DashboardPage(): React.JSX.Element {
  const router = useRouter();
  const [profile, setProfile] = useState<UserProfile | null>(null);
  const [destinations, setDestinations] = useState<DestinationItem[]>([]);
  const [streamStatus, setStreamStatus] = useState<StreamStatus>({
    is_live: false,
    active_destinations: 0,
    session_id: null,
    started_at: null,
  });
  const [activeModalPlatform, setActiveModalPlatform] = useState<RtmpPlatformConfig | null>(null);
  const [modalInitialMode, setModalInitialMode] = useState<"oauth" | "rtmp">("rtmp");
  const [isModalOpen, setIsModalOpen] = useState<boolean>(false);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const apiUrl = process.env.NEXT_PUBLIC_API_URL || "";

  const getAuthToken = (): string | null => {
    if (typeof window !== "undefined") {
      return localStorage.getItem("vibecast_token");
    }
    return null;
  };

  const fetchProfile = useCallback(async (token: string): Promise<UserProfile | null> => {
    try {
      const res = await fetch(`${apiUrl}/api/auth/me`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (!res.ok) {
        if (res.status === 401) {
          localStorage.removeItem("vibecast_token");
          router.push("/");
        }
        return null;
      }
      const data: UserProfile = await res.json();
      return data;
    } catch {
      return null;
    }
  }, [apiUrl, router]);

  const fetchDestinations = useCallback(async (token: string): Promise<void> => {
    try {
      const res = await fetch(`${apiUrl}/api/destinations`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (res.ok) {
        const data: DestinationItem[] = await res.json();
        setDestinations(data);
      }
    } catch {
      // Ignore network errors on background poll
    }
  }, [apiUrl]);

  const fetchStreamStatus = useCallback(async (token: string): Promise<void> => {
    try {
      const res = await fetch(`${apiUrl}/api/stream/status`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (res.ok) {
        const data: StreamStatus = await res.json();
        setStreamStatus(data);
      }
    } catch {
      // Ignore network errors on background poll
    }
  }, [apiUrl]);

  useEffect(() => {
    const token = getAuthToken();
    if (!token) {
      router.push("/");
      return;
    }

    const init = async (): Promise<void> => {
      setIsLoading(true);
      const user = await fetchProfile(token);
      if (user) {
        setProfile(user);
        await Promise.all([fetchDestinations(token), fetchStreamStatus(token)]);
      }
      setIsLoading(false);
    };

    init();

    // Periodic stream health polling
    const interval = setInterval(() => {
      const currentToken = getAuthToken();
      if (currentToken) {
        fetchStreamStatus(currentToken);
      }
    }, 4000);

    return () => clearInterval(interval);
  }, [fetchProfile, fetchDestinations, fetchStreamStatus, router]);

  const handleConnectOAuth = async (platform: string): Promise<void> => {
    const token = getAuthToken();
    if (!token) return;

    try {
      const res = await fetch(`${apiUrl}/api/oauth/connect/${platform}`, {
        headers: { Authorization: `Bearer ${token}` },
      });
      if (res.ok) {
        const data = await res.json();
        if (data.url) {
          window.location.href = data.url;
          return;
        }
        if (data.needs_oauth_setup) {
          const fallbackPlatform = PLATFORMS.find((p) => p.id === platform);
          if (fallbackPlatform?.rtmpConfig) {
            setErrorMessage(null);
            setModalInitialMode("oauth");
            setActiveModalPlatform(fallbackPlatform.rtmpConfig);
            setIsModalOpen(true);
            return;
          }
        }
      } else {
        const errData = await res.json().catch(() => ({}));
        const fallbackPlatform = PLATFORMS.find((p) => p.id === platform);
        if (fallbackPlatform?.rtmpConfig) {
          setErrorMessage(null);
          setModalInitialMode("rtmp");
          setActiveModalPlatform(fallbackPlatform.rtmpConfig);
          setIsModalOpen(true);
          return;
        }
        setErrorMessage(
          errData.error || `OAuth connection for ${platform} requires configured credentials`
        );
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "OAuth connection failed";
      setErrorMessage(msg);
    }
  };

  const handleOpenRtmpDrawer = (platformConfig: RtmpPlatformConfig): void => {
    setErrorMessage(null);
    setModalInitialMode("rtmp");
    setActiveModalPlatform(platformConfig);
    setIsModalOpen(true);
  };

  const handleConfigureOAuth = async (
    platform: string,
    clientId: string,
    clientSecret: string,
    redirectUri: string
  ): Promise<void> => {
    const token = getAuthToken();
    if (!token) throw new Error("Unauthorized");

    const res = await fetch(`${apiUrl}/api/oauth/configure/${platform}`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token}`,
      },
      body: JSON.stringify({
        client_id: clientId,
        client_secret: clientSecret,
        redirect_uri: redirectUri,
      }),
    });

    const data = await res.json();
    if (!res.ok) {
      throw new Error(data.error || "Failed to save OAuth configuration");
    }

    if (data.url) {
      window.location.href = data.url;
    }
  };

  const handleSaveRtmp = async (
    platform: string,
    rtmpUrl: string,
    streamKey: string,
    accessToken?: string
  ): Promise<void> => {
    const token = getAuthToken();
    if (!token) throw new Error("Unauthorized");

    const res = await fetch(`${apiUrl}/api/destinations/custom`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token}`,
      },
      body: JSON.stringify({
        platform,
        rtmp_ingest_url: rtmpUrl,
        stream_key: streamKey,
        access_token: accessToken,
      }),
    });

    if (!res.ok) {
      const err = await res.json();
      throw new Error(err.error || "Failed to save destination");
    }

    setErrorMessage(null);
    await fetchDestinations(token);
  };

  const handleToggleDestination = async (
    id: string,
    currentState: boolean
  ): Promise<void> => {
    const token = getAuthToken();
    if (!token) return;

    const res = await fetch(`${apiUrl}/api/destinations/${id}/toggle`, {
      method: "PATCH",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token}`,
      },
      body: JSON.stringify({ is_enabled: !currentState }),
    });

    if (res.ok) {
      await fetchDestinations(token);
    }
  };

  const handleDeleteDestination = async (id: string): Promise<void> => {
    const token = getAuthToken();
    if (!token) return;

    const res = await fetch(`${apiUrl}/api/destinations/${id}`, {
      method: "DELETE",
      headers: { Authorization: `Bearer ${token}` },
    });

    if (res.ok) {
      await fetchDestinations(token);
    }
  };

  const handleLogout = (): void => {
    localStorage.removeItem("vibecast_token");
    router.push("/");
  };

  if (isLoading) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-slate-950">
        <div className="flex items-center gap-3 text-indigo-400">
          <RefreshCw className="w-5 h-5 animate-spin" />
          <span className="text-sm font-medium">Loading VibeCast Studio...</span>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-slate-950 text-slate-100 flex flex-col">
      {/* Top Navigation */}
      <header className="border-b border-slate-850 bg-slate-900/60 backdrop-blur-md sticky top-0 z-30 px-6 py-4">
        <div className="max-w-7xl mx-auto flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-tr from-indigo-600 to-violet-500 flex items-center justify-center shadow-lg shadow-indigo-600/30">
              <Cast className="w-5 h-5 text-white" />
            </div>
            <div className="flex items-baseline gap-2">
              <h1 className="text-xl font-black text-white tracking-tight">VibeCast</h1>
              <span className="text-xs font-semibold px-2 py-0.5 rounded-full bg-indigo-500/10 text-indigo-400 border border-indigo-500/20">
                MVP Studio
              </span>
            </div>
          </div>

          <div className="flex items-center gap-4">
            <span className="text-xs text-slate-400 hidden sm:inline-block">
              {profile?.email}
            </span>
            <button
              onClick={handleLogout}
              className="inline-flex items-center gap-2 rounded-xl bg-slate-800 hover:bg-slate-700 px-3.5 py-2 text-xs font-medium text-slate-300 hover:text-white transition"
            >
              <LogOut className="w-3.5 h-3.5" />
              Sign Out
            </button>
          </div>
        </div>
      </header>

      {/* Main Studio Body */}
      <main className="max-w-7xl mx-auto w-full px-6 py-8 flex flex-col gap-8 flex-grow">
        {errorMessage ? (
          <div className="rounded-xl bg-rose-500/10 border border-rose-500/20 px-4 py-3 text-xs text-rose-300 flex items-center justify-between">
            <span>{errorMessage}</span>
            <button
              onClick={(): void => setErrorMessage(null)}
              className="font-bold text-rose-400 hover:text-rose-200"
            >
              ✕
            </button>
          </div>
        ) : null}

        {/* Ingest Monitor and Encoder Configuration */}
        <StreamMonitor
          ingestKey={profile?.ingest_stream_key || ""}
          isLive={streamStatus.is_live}
          activeDestinationsCount={destinations.filter((d) => d.is_enabled).length}
          activeTitle={streamStatus.title}
          activeDescription={streamStatus.description}
          onStreamStateChange={(): void => {
            const currentToken = getAuthToken();
            if (currentToken) {
              void fetchStreamStatus(currentToken);
            }
          }}
        />

        {/* Social Destination Grid */}
        <PlatformGrid
          destinations={destinations}
          onConnectOAuth={handleConnectOAuth}
          onOpenRtmpDrawer={handleOpenRtmpDrawer}
          onToggleDestination={handleToggleDestination}
          onDeleteDestination={handleDeleteDestination}
        />
      </main>

      {/* RTMP / OAuth Modal Drawer */}
      <RtmpModal
        platform={activeModalPlatform}
        isOpen={isModalOpen}
        initialMode={modalInitialMode}
        onClose={(): void => setIsModalOpen(false)}
        onSave={handleSaveRtmp}
        onConfigureOAuth={handleConfigureOAuth}
      />
    </div>
  );
}
