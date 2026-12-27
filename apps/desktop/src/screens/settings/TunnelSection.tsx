import clsx from "clsx";
import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { errorMessage } from "../../api";
import { Choices, Panel, Segmented } from "../../components/controls";
import { Button, monoInputClass, SectionLabel } from "../../components/ui";
import { fromBackend, t } from "../../i18n";
import type { Backend, OwnProxy, TunnelProvider, TunnelSettings } from "../../types";

type FilledProxy = Required<OwnProxy>;

const NO_PROXY: FilledProxy = { scheme: "socks5", server: "", username: "", password: "" };

const field = clsx(monoInputClass, "w-full bg-bg-2 px-2.5");

/**
 * Where Netwend Tunnel goes out: Cloudflare's WARP network, or the user's
 * own proxy or WireGuard server. The whole computer and the chosen apps use the same one.
 */
export function TunnelSection({ backend }: { backend: Backend }) {
  const [saved, setSaved] = useState<TunnelSettings | null>(null);
  const [choice, setChoice] = useState<TunnelProvider>("warp");
  const [proxy, setProxy] = useState<FilledProxy>(NO_PROXY);
  const [wireguard, setWireguard] = useState("");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  function show(settings: TunnelSettings) {
    setSaved(settings);
    setChoice(settings.provider);
    // The backend leaves out a user name and a password that are empty.
    setProxy({ ...NO_PROXY, ...settings.proxy });
    setWireguard("");
  }

  useEffect(() => {
    void backend.tunnelSettings().then(show, (error) => setFailure(errorMessage(error)));
  }, [backend]);

  async function save(provider: TunnelProvider) {
    setBusy(true);
    setFailure(null);
    setDone(false);
    try {
      show(
        await backend.setTunnel(
          provider,
          provider === "proxy" ? { ...proxy, server: proxy.server.trim(), username: proxy.username.trim() } : null,
          provider === "wireguard" && wireguard.trim() ? wireguard : null,
        ),
      );
      setDone(true);
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function forgetWireguard() {
    setBusy(true);
    setFailure(null);
    setDone(false);
    try {
      show(await backend.removeWireguard());
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  function choose(provider: TunnelProvider) {
    setChoice(provider);
    setFailure(null);
    setDone(false);
    // WARP needs nothing typed, so it applies at once.
    if (provider === "warp" && saved?.provider !== "warp") void save("warp");
  }

  const set = (change: Partial<FilledProxy>) => {
    setDone(false);
    setProxy((current) => ({ ...current, ...change }));
  };
  const proxyChanged =
    saved?.provider !== "proxy" || JSON.stringify(proxy) !== JSON.stringify({ ...NO_PROXY, ...saved.proxy });
  const wireguardReady = wireguard.trim() !== "" || (saved?.wireguard ?? false);
  const wireguardChanged = saved?.provider !== "wireguard" || wireguard.trim() !== "";

  return (
    <section>
      <SectionLabel>{t("Netwend Tunnel")}</SectionLabel>
      <Panel>
        <Choices<TunnelProvider>
          label={t("Where Netwend Tunnel goes out")}
          value={choice}
          onChange={choose}
          options={[
            {
              value: "warp",
              label: "Cloudflare WARP",
              hint: t("Cloudflare's network, free. The first connection registers with Cloudflare, which accepts its terms."),
            },
            { value: "proxy", label: t("Your own proxy"), hint: t("A SOCKS5 or HTTP proxy you run or pay for.") },
            {
              value: "wireguard",
              label: t("Your own WireGuard server"),
              hint: saved?.wireguardAvailable === false
                ? t("This build of Netwend can't connect to WireGuard.")
                : t("From your VPN provider or your own server: its configuration file, as WireGuard apps take it."),
            },
          ]}
        />

        {choice === "proxy" && (
          <div className="flex flex-col gap-3 py-3">
            <div className="flex items-center gap-3">
              <Segmented<OwnProxy["scheme"]>
                label={t("Proxy type")}
                value={proxy.scheme}
                onChange={(scheme) => set({ scheme })}
                options={[
                  { value: "socks5", label: "SOCKS5" },
                  { value: "http", label: "HTTP" },
                ]}
              />
              <input
                value={proxy.server}
                onChange={(event) => set({ server: event.target.value })}
                placeholder={t("Server and port, such as proxy.example.com:1080")}
                aria-label={t("Proxy server")}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                className={field}
              />
            </div>
            <div className="flex gap-3">
              <input
                value={proxy.username}
                onChange={(event) => set({ username: event.target.value })}
                placeholder={t("Username, if it asks for one")}
                aria-label={t("Username")}
                spellCheck={false}
                autoCapitalize="off"
                autoCorrect="off"
                autoComplete="off"
                className={field}
              />
              <input
                type="password"
                value={proxy.password}
                onChange={(event) => set({ password: event.target.value })}
                placeholder={t("Password")}
                aria-label={t("Password")}
                autoComplete="off"
                className={field}
              />
            </div>
            <div className="flex items-center gap-3">
              <p className="flex-1 text-[0.75rem] text-fg-3">
                {t("Netwend keeps these in its settings file on this computer, and connects to the proxy for you; apps only see Netwend.")}
              </p>
              <Button variant="primary" busy={busy} disabled={!proxy.server.trim() || !proxyChanged} onClick={() => void save("proxy")}>
                {t("Use this proxy")}
              </Button>
            </div>
          </div>
        )}

        {choice === "wireguard" && saved?.wireguardAvailable !== false && (
          <div className="flex flex-col gap-3 py-3">
            <textarea
              value={wireguard}
              onChange={(event) => {
                setDone(false);
                setWireguard(event.target.value);
              }}
              placeholder={
                saved?.wireguard
                  ? t("A configuration is kept. Paste another to replace it.")
                  : "[Interface]\nPrivateKey = ...\nAddress = ...\n\n[Peer]\nPublicKey = ...\nEndpoint = ..."
              }
              aria-label={t("WireGuard configuration")}
              spellCheck={false}
              autoCapitalize="off"
              autoCorrect="off"
              rows={7}
              className={clsx(field, "h-auto resize-none py-2 leading-relaxed")}
            />
            <div className="flex items-center gap-3">
              <p className="flex-1 text-[0.75rem] text-fg-3">
                {t("Kept in Netwend's data folder, readable only by your user. Only Netwend's own connections use it; WireGuard isn't installed on this computer.")}
              </p>
              {saved?.wireguard && (
                <Button variant="danger" disabled={busy} onClick={() => void forgetWireguard()}>
                  {t("Remove")}
                </Button>
              )}
              <Button variant="primary" busy={busy} disabled={!wireguardReady || !wireguardChanged} onClick={() => void save("wireguard")}>
                {t("Use WireGuard")}
              </Button>
            </div>
          </div>
        )}

        <p className="py-3 text-[0.75rem] text-fg-3">
          {t("Netwend Tunnel on the Connection screen goes out this way. A connection that is on keeps its way until you connect again.")}
        </p>
      </Panel>
      {failure && (
        <p role="alert" className="selectable mt-2 text-[0.75rem] text-bad">
          {fromBackend(failure)}
        </p>
      )}
      {done && !failure && (
        <p role="status" className="mt-2 flex items-center gap-1.5 text-[0.75rem] text-fg-2">
          <Check className="size-3.5 text-ok" aria-hidden />
          {t("Saved.")}
        </p>
      )}
    </section>
  );
}
