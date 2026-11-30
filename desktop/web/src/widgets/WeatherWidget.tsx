import { useEffect, useState } from "react";
import {
  PiCloud,
  PiCloudFog,
  PiCloudLightning,
  PiCloudRain,
  PiCloudSnow,
  PiCloudSun,
  PiSun,
} from "react-icons/pi";
import { DetailModal } from "../components/DetailModal";
import {
  CITIES,
  conditionText,
  fetchWeather,
  type ClockCity,
  type WeatherSample,
} from "../lib/weather";
import { cx, listCls, rowCls, rowNameCls, subCls } from "../lib/ui";
import { Widget } from "./Widget";
import { SkeletonBar } from "./Skeleton";

const WX_ICON_CLS = "text-base text-warning shrink-0";

const WX_CITIES = [16, 1, 9].map((id) => CITIES.find((c) => c.id === id)!); // Birmingham, Dallas, Ho Chi Minh

const WeatherIcon = ({ code }: { code: number }) => {
  const props = { className: WX_ICON_CLS };
  if (code === 0 || code === 1) return <PiSun {...props} />;
  if (code === 2) return <PiCloudSun {...props} />;
  if (code === 3) return <PiCloud {...props} />;
  if (code === 45 || code === 48) return <PiCloudFog {...props} />;
  if ([71, 73, 75, 77, 85, 86].includes(code))
    return <PiCloudSnow {...props} />;
  if ([95, 96, 99].includes(code)) return <PiCloudLightning {...props} />;
  return <PiCloudRain {...props} />; // rain + drizzle + showers
};

const DetailRow = ({ label, value }: { label: string; value: string }) => (
  <div className={rowCls}>
    <span className={rowNameCls}>{label}</span>
    <span>{value}</span>
  </div>
);

export const WeatherWidget = () => {
  const [wx, setWx] = useState<Record<number, WeatherSample>>({});
  const [failed, setFailed] = useState(false);
  const [detail, setDetail] = useState<ClockCity | null>(null);

  useEffect(() => {
    let live = true;
    const load = () =>
      Promise.all(
        WX_CITIES.map((c) =>
          fetchWeather(c).then(
            (s) => [c.id, s] as const,
            () => null,
          ),
        ),
      ).then((rows) => {
        if (!live) return;
        const next: Record<number, WeatherSample> = {};
        for (const r of rows) if (r) next[r[0]] = r[1];
        setWx(next);
        setFailed(Object.keys(next).length === 0);
      });
    load();
    const t = setInterval(load, 10 * 60_000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, []);

  const sample = detail ? wx[detail.id] : null;

  return (
    <Widget label="Weather">
      <div className={listCls}>
        {WX_CITIES.map((c) => {
          const w = wx[c.id];
          return (
            <button
              key={c.id}
              className={cx(
                "flex w-full cursor-pointer items-center gap-1.5 border-0 bg-transparent py-0.5 text-left",
                detail === c && "text-primary",
              )}
              onClick={() => setDetail(detail === c ? null : c)}
            >
              {w ? (
                <WeatherIcon code={w.code} />
              ) : (
                <PiCloud className={WX_ICON_CLS} />
              )}
              <span className="text-base-content min-w-0 flex-1 truncate font-medium">
                {c.label}
              </span>
              <span className="text-muted shrink-0 text-xs tabular-nums">
                {w ? (
                  `${Math.round(w.tempC)}° ${conditionText(w.code)}`
                ) : failed ? (
                  "unavailable"
                ) : (
                  <SkeletonBar className="inline-block h-2.5 w-16" />
                )}
              </span>
            </button>
          );
        })}
      </div>
      {sample && detail && (
        <DetailModal
          title={`${detail.label} weather`}
          onClose={() => setDetail(null)}
        >
          <DetailRow label="Condition" value={conditionText(sample.code)} />
          <DetailRow
            label="Temperature"
            value={`${Math.round(sample.tempC)}°C`}
          />
          <DetailRow
            label="Feels like"
            value={`${Math.round(sample.feelsC)}°C`}
          />
          <DetailRow
            label="High / Low"
            value={`${Math.round(sample.tmax)}° / ${Math.round(sample.tmin)}°`}
          />
          <DetailRow
            label="Humidity"
            value={`${Math.round(sample.humidity)}%`}
          />
          <DetailRow
            label="Wind"
            value={`${Math.round(sample.windKmh)} km/h`}
          />
          <div className={subCls}>
            {detail.label} · {detail.country}
          </div>
        </DetailModal>
      )}
    </Widget>
  );
};
