import { useEffect, useState } from "react";
import { lookupPublicIp, type IpInfo } from "../lib/ip";
import { pageTitleCls } from "../lib/ui";
import { Widget } from "../widgets/Widget";

/** IP info — natives' IP page parity: public IP + geo/org + connection
 *  details. (Browser can't enumerate LAN interfaces; DNS lookup lives on
 *  the separate DNS page.) */
export const IPView = ({
  host,
  port,
  secure,
}: {
  host: string;
  port: string;
  secure: boolean;
}) => {
  const [info, setInfo] = useState<IpInfo | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    lookupPublicIp()
      .then((i) => live && (setInfo(i), setErr(null)))
      .catch(() => live && setErr("lookup failed"));
    return () => {
      live = false;
    };
  }, []);

  const place = [info?.city, info?.region, info?.country]
    .filter(Boolean)
    .join(", ");

  return (
    <>
      <div className={pageTitleCls}>IP</div>
      <Widget>
        <div className="flex flex-col gap-1 text-sm">
          <div className="flex justify-between">
            <span className="text-muted">Public IP</span>
            <span className="font-mono">{info?.ip ?? err ?? "…"}</span>
          </div>
          {place && (
            <div className="flex justify-between">
              <span className="text-muted">Location</span>
              <span>{place}</span>
            </div>
          )}
          {info?.org && (
            <div className="flex justify-between">
              <span className="text-muted">Org</span>
              <span>{info.org}</span>
            </div>
          )}
          <div className="flex justify-between">
            <span className="text-muted">Host</span>
            <span className="font-mono">
              {host}:{port}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-muted">Socket</span>
            <span className="font-mono">{secure ? "wss" : "ws"}://</span>
          </div>
        </div>
      </Widget>
    </>
  );
};
