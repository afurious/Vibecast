"use client";

// === Imports
import React, { useState } from "react";
import { useRouter } from "next/navigation";
import { Cast, ArrowRight, ShieldCheck, Zap, Radio } from "lucide-react";

// === Auth Page Component
export default function AuthPage(): React.JSX.Element {
  const router = useRouter();
  const [isLoginMode, setIsLoginMode] = useState<boolean>(true);
  const [email, setEmail] = useState<string>("");
  const [password, setPassword] = useState<string>("");
  const [isSubmitting, setIsSubmitting] = useState<boolean>(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const apiUrl = process.env.NEXT_PUBLIC_API_URL || "http://localhost:8080";

  const handleFormSubmit = async (e: React.FormEvent<HTMLFormElement>): Promise<void> => {
    e.preventDefault();
    setErrorMessage(null);
    setIsSubmitting(true);

    const endpoint = isLoginMode ? "/api/auth/login" : "/api/auth/signup";

    try {
      const res = await fetch(`${apiUrl}${endpoint}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ email, password }),
      });

      const data = await res.json();

      if (!res.ok) {
        throw new Error(data.error || "Authentication failed");
      }

      localStorage.setItem("vibecast_token", data.token);
      router.push("/dashboard");
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "Something went wrong";
      setErrorMessage(msg);
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen bg-slate-950 flex flex-col justify-center items-center px-4 py-12">
      <div className="w-full max-w-md flex flex-col gap-8">
        {/* Brand Header */}
        <div className="flex flex-col items-center text-center gap-3">
          <div className="w-14 h-14 rounded-2xl bg-gradient-to-tr from-indigo-600 to-violet-500 flex items-center justify-center shadow-xl shadow-indigo-600/30">
            <Cast className="w-8 h-8 text-white" />
          </div>
          <div className="flex flex-col gap-1">
            <h1 className="text-3xl font-black text-white tracking-tight">VibeCast</h1>
            <p className="text-sm text-slate-400">
              One Stream In. Every Platform Live. Zero Re-encode Overhead.
            </p>
          </div>
        </div>

        {/* Auth Card */}
        <div className="rounded-3xl bg-slate-900 border border-slate-800 p-8 shadow-2xl flex flex-col gap-6">
          <div className="flex rounded-xl bg-slate-950 p-1 border border-slate-800">
            <button
              type="button"
              onClick={(): void => {
                setIsLoginMode(true);
                setErrorMessage(null);
              }}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                isLoginMode
                  ? "bg-indigo-600 text-white shadow-md"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Sign In
            </button>
            <button
              type="button"
              onClick={(): void => {
                setIsLoginMode(false);
                setErrorMessage(null);
              }}
              className={`flex-1 rounded-lg py-2 text-xs font-semibold transition ${
                !isLoginMode
                  ? "bg-indigo-600 text-white shadow-md"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Create Account
            </button>
          </div>

          {errorMessage ? (
            <div className="rounded-xl bg-rose-500/10 border border-rose-500/20 px-3.5 py-2.5 text-xs text-rose-400">
              {errorMessage}
            </div>
          ) : null}

          <form onSubmit={handleFormSubmit} className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">Email Address</label>
              <input
                type="email"
                value={email}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void => setEmail(e.target.value)}
                placeholder="creator@vibecast.io"
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-sm text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500"
                required
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <label className="text-xs font-medium text-slate-300">Password</label>
              <input
                type="password"
                value={password}
                onChange={(e: React.ChangeEvent<HTMLInputElement>): void => setPassword(e.target.value)}
                placeholder="••••••••••••"
                className="w-full rounded-xl bg-slate-950 border border-slate-800 px-3.5 py-2.5 text-sm text-slate-100 placeholder:text-slate-600 focus:outline-none focus:ring-2 focus:ring-indigo-500"
                required
                minLength={6}
              />
            </div>

            <button
              type="submit"
              disabled={isSubmitting}
              className="w-full inline-flex items-center justify-center gap-2 rounded-xl bg-indigo-600 hover:bg-indigo-500 py-3 text-sm font-semibold text-white shadow-lg shadow-indigo-600/30 transition disabled:opacity-50 mt-2"
            >
              <span>{isSubmitting ? "Processing..." : isLoginMode ? "Enter Studio" : "Provision Ingest Key"}</span>
              <ArrowRight className="w-4 h-4" />
            </button>
          </form>

          {/* Highlights */}
          <div className="pt-2 border-t border-slate-800/80 grid grid-cols-3 gap-2 text-center text-[10px] text-slate-400 font-medium">
            <div className="flex flex-col items-center gap-1">
              <Zap className="w-3.5 h-3.5 text-indigo-400" />
              <span>Zero Re-encode</span>
            </div>
            <div className="flex flex-col items-center gap-1">
              <Radio className="w-3.5 h-3.5 text-emerald-400" />
              <span>1-Click OAuth</span>
            </div>
            <div className="flex flex-col items-center gap-1">
              <ShieldCheck className="w-3.5 h-3.5 text-purple-400" />
              <span>AES-256 Keys</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
