import { useState } from "react";
import { fmtBytes, fmtRate, fmtUptime } from "../lib/format";
import {
  barCls,
  barFillCls,
  cx,
  gridCls,
  numCls,
  pageTitleCls,
  rowCls,
  rowNameCls,
  subCls,
  valueCls,
  valueSmallCls,
} from "../lib/ui";
import type { HelloMsg, StatsMsg, StatusMsg } from "../types";
import { DetailModal } from "./DetailModal";
import { Widget } from "../widgets/Widget";

const Bar = ({ pct }: { pct: number }) => {
  const fill = pct > 90 ? "bg-error" : pct > 70 ? "bg-warning" : "bg-primary";
  return (
    <div className={barCls}>
      <i
        className={cx(barFillCls, fill)}
        style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
      />
    </div>
  );
};

const DetailRow = ({ label, value }: { label: string; value: string }) => (
  <div className={rowCls}>
    <span className={rowNameCls}>{label}</span>
    <span className={numCls}>{value}</span>
  </div>
);

type SpecKey =
  "cpu" | "mem" | "disk" | "host" | "net" | "uptime" | "display" | "battery";

export const SystemView = ({
  stats,
  hello,
  server,
}: {
  stats: StatsMsg | null;
  hello: HelloMsg | null;
  server: StatusMsg | null;
}) => {
  const s = stats;
  const [open, setOpen] = useState<SpecKey | null>(null);

  const cpuPct = s?.cpu_percent ?? 0;
  const memPct = s?.mem_total ? (s.mem_used / s.mem_total) * 100 : 0;
  const diskPct = s?.disk_total ? (s.disk_used / s.disk_total) * 100 : 0;

  const detail = (() => {
    switch (open) {
      case "cpu":
        return {
          title: "CPU",
          rows: [
            <DetailRow
              key="pct"
              label="Usage"
              value={`${cpuPct.toFixed(1)}%`}
            />,
            ...(s?.load_avg_1 != null
              ? [
                  <DetailRow
                    key="load"
                    label="Load avg"
                    value={`${s.load_avg_1.toFixed(2)} / ${s.load_avg_5?.toFixed(2)} / ${s.load_avg_15?.toFixed(2)}`}
                  />,
                ]
              : []),
          ],
        };
      case "mem":
        return {
          title: "Memory",
          rows: [
            <DetailRow
              key="used"
              label="Used / total"
              value={`${fmtBytes(s?.mem_used)} / ${fmtBytes(s?.mem_total)}`}
            />,
            ...(s?.mem_active != null
              ? [
                  <DetailRow
                    key="act"
                    label="Active"
                    value={fmtBytes(s.mem_active)}
                  />,
                  <DetailRow
                    key="wired"
                    label="Wired"
                    value={fmtBytes(s.mem_wired)}
                  />,
                  <DetailRow
                    key="cmp"
                    label="Compressed"
                    value={fmtBytes(s.mem_compressed)}
                  />,
                  <DetailRow
                    key="inact"
                    label="Inactive"
                    value={fmtBytes(s.mem_inactive)}
                  />,
                  <DetailRow
                    key="cache"
                    label="Cached"
                    value={fmtBytes(s.mem_cached)}
                  />,
                  <DetailRow
                    key="free"
                    label="Free"
                    value={fmtBytes(s.mem_free)}
                  />,
                ]
              : []),
            ...(s?.swap_total
              ? [
                  <DetailRow
                    key="swap"
                    label="Swap"
                    value={`${fmtBytes(s.swap_used)} / ${fmtBytes(s.swap_total)}`}
                  />,
                ]
              : []),
            ...(s?.memory_pressure != null
              ? [
                  <DetailRow
                    key="pressure"
                    label="Pressure"
                    value={`${s.memory_pressure.toFixed(0)}%`}
                  />,
                ]
              : []),
          ],
        };
      case "disk":
        return {
          title: "Storage",
          rows: [
            <DetailRow
              key="used"
              label="Used / total"
              value={`${fmtBytes(s?.disk_used)} / ${fmtBytes(s?.disk_total)}`}
            />,
            ...(s?.disk_free != null
              ? [
                  <DetailRow
                    key="free"
                    label="Free"
                    value={fmtBytes(s.disk_free)}
                  />,
                  ...(s.disk_purgeable != null && s.disk_purgeable > 0
                    ? [
                        <DetailRow
                          key="purge"
                          label="Purgeable"
                          value={fmtBytes(s.disk_purgeable)}
                        />,
                      ]
                    : []),
                ]
              : []),
          ],
        };
      case "host":
        return {
          title: "Host",
          rows: [
            ...(s?.host_model
              ? [<DetailRow key="model" label="Model" value={s.host_model} />]
              : []),
            ...(s?.cpu_brand
              ? [<DetailRow key="cpu" label="CPU" value={s.cpu_brand} />]
              : []),
            ...(s?.physical_cores != null
              ? [
                  <DetailRow
                    key="cores"
                    label="Cores"
                    value={`${s.physical_cores} physical · ${s.logical_cores ?? "?"} logical`}
                  />,
                ]
              : []),
          ],
        };
      case "net":
        return {
          title: "Network",
          rows: [
            <DetailRow
              key="rx"
              label="Download"
              value={fmtRate(s?.net_rx_rate)}
            />,
            <DetailRow
              key="tx"
              label="Upload"
              value={fmtRate(s?.net_tx_rate)}
            />,
          ],
        };
      case "uptime":
        return {
          title: "Uptime",
          rows: [
            <DetailRow
              key="up"
              label="Uptime"
              value={s?.uptime_secs != null ? fmtUptime(s.uptime_secs) : "–"}
            />,
            ...(s?.net_interfaces?.length
              ? [
                  <DetailRow
                    key="ifaces"
                    label="Interfaces"
                    value={s.net_interfaces.map((i) => i.name).join(", ")}
                  />,
                ]
              : []),
          ],
        };
      case "display":
        return {
          title: "Display",
          rows: [
            <DetailRow
              key="desk"
              label="Desktop"
              value={
                hello
                  ? `${hello.desktop_width}×${hello.desktop_height}`
                  : server
                    ? `${server.desktop_width}×${server.desktop_height}`
                    : "–"
              }
            />,
            ...(hello
              ? [
                  <DetailRow
                    key="stream"
                    label="Stream"
                    value={`${hello.stream_width}×${hello.stream_height} · ${hello.fps}fps`}
                  />,
                ]
              : server
                ? [
                    <DetailRow
                      key="srv"
                      label="Server"
                      value={`${server.fps} fps · ${server.clients} client(s)`}
                    />,
                  ]
                : []),
          ],
        };
      case "battery":
        return {
          title: "Battery",
          rows: [
            <DetailRow
              key="pct"
              label="Level"
              value={`${Math.round(s?.battery_percent ?? 0)}%`}
            />,
            ...(s?.battery_state
              ? [
                  <DetailRow
                    key="state"
                    label="State"
                    value={s.battery_state}
                  />,
                ]
              : []),
          ],
        };
      default:
        return null;
    }
  })();

  return (
    <>
      <div className={pageTitleCls}>System</div>
      <div className={gridCls}>
        <Widget label="CPU" onClick={() => setOpen("cpu")}>
          <div className={valueCls}>
            {s?.cpu_percent != null ? s.cpu_percent.toFixed(0) : "–"}
            <small className={valueSmallCls}>%</small>
          </div>
          <Bar pct={cpuPct} />
        </Widget>

        <Widget label="Memory" onClick={() => setOpen("mem")}>
          <div className={valueCls}>
            {fmtBytes(s?.mem_used)}
            <small className={valueSmallCls}> / {fmtBytes(s?.mem_total)}</small>
          </div>
          <Bar pct={memPct} />
        </Widget>

        <Widget label="Disk" onClick={() => setOpen("disk")}>
          <div className={valueCls}>
            {fmtBytes(s?.disk_used)}
            <small className={valueSmallCls}>
              {" "}
              / {fmtBytes(s?.disk_total)}
            </small>
          </div>
          <Bar pct={diskPct} />
        </Widget>

        {(s?.host_model || s?.cpu_brand) && (
          <Widget label="Host" onClick={() => setOpen("host")}>
            <div className={valueCls}>{s?.host_model || s?.cpu_brand}</div>
          </Widget>
        )}

        <Widget label="Network" onClick={() => setOpen("net")}>
          <div className={valueCls}>
            {fmtRate(s?.net_rx_rate)}
            <small className={valueSmallCls}> ↓</small>
          </div>
          <div className={subCls}>↑ {fmtRate(s?.net_tx_rate)}</div>
        </Widget>

        <Widget label="Uptime" onClick={() => setOpen("uptime")}>
          <div className={valueCls}>
            {s?.uptime_secs != null ? fmtUptime(s.uptime_secs) : "–"}
          </div>
        </Widget>

        <Widget label="Display" onClick={() => setOpen("display")}>
          <div className={valueCls}>
            {hello
              ? `${hello.desktop_width}×${hello.desktop_height}`
              : server
                ? `${server.desktop_width}×${server.desktop_height}`
                : "–"}
          </div>
          <div className={subCls}>
            {hello ? `${hello.fps}fps` : server ? `${server.fps} fps` : ""}
          </div>
        </Widget>

        {s?.battery_percent != null && (
          <Widget label="Battery" onClick={() => setOpen("battery")}>
            <div className={valueCls}>
              {Math.round(s.battery_percent)}
              <small className={valueSmallCls}>%</small>
            </div>
          </Widget>
        )}
      </div>

      {detail && (
        <DetailModal title={detail.title} onClose={() => setOpen(null)}>
          {detail.rows}
        </DetailModal>
      )}
    </>
  );
};
