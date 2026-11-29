import { useNow } from "../hooks/useNow";
import { pageTitleCls, subCls } from "../lib/ui";
import { CountdownWidget } from "./CountdownWidget";
import { DateWidget, TimeWidget } from "./DateTimeWidget";
import { PomodoroWidget } from "./PomodoroWidget";
import { StopwatchWidget } from "./StopwatchWidget";
import { TimerWidget } from "./TimerWidget";
import { WatchfaceWidget } from "./WatchfaceWidget";
import { Widget } from "./Widget";

const ZONES = [
  { label: "Dallas", tz: "America/Chicago" },
  { label: "London", tz: "Europe/London" },
  { label: "Ho Chi Minh", tz: "Asia/Ho_Chi_Minh" },
  { label: "Seoul", tz: "Asia/Seoul" },
  { label: "New York", tz: "America/New_York" },
  { label: "Frankfurt", tz: "Europe/Berlin" },
  { label: "Singapore", tz: "Asia/Singapore" },
  { label: "Melbourne", tz: "Australia/Melbourne" },
] as const;

const zoneAbbr = (tz: string, now: Date): string => {
  try {
    const parts = new Intl.DateTimeFormat("en-US", {
      timeZone: tz,
      timeZoneName: "short",
    }).formatToParts(now);
    return parts.find((p) => p.type === "timeZoneName")?.value ?? tz;
  } catch {
    return tz;
  }
};

const ZoneWidget = ({
  label,
  tz,
  now,
}: {
  label: string;
  tz: string;
  now: Date;
}) => {
  return (
    <Widget label={label}>
      <div className="mt-1 truncate text-2xl leading-tight font-bold tracking-tight tabular-nums">
        {now.toLocaleTimeString("en-US", {
          timeZone: tz,
          hour: "2-digit",
          minute: "2-digit",
          second: "2-digit",
          hour12: false,
        })}
      </div>
      <div className={subCls}>
        {now.toLocaleDateString("en-US", {
          timeZone: tz,
          weekday: "short",
          month: "short",
          day: "numeric",
        })}{" "}
        · {zoneAbbr(tz, now)}
      </div>
    </Widget>
  );
};

/** Clock page — every time-related widget in one view (natives' Clock
 *  suite parity): date/time, watchface, pomodoro, countdown, timer,
 *  stopwatch, and the world clock. */
export const ClockPage = () => {
  const now = useNow(1000);
  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto">
      <div className={pageTitleCls}>Clock</div>
      <div className="grid grid-cols-4 gap-2">
        <DateWidget />
        <TimeWidget />
        <WatchfaceWidget />
        <PomodoroWidget />
        <CountdownWidget />
        <TimerWidget />
        <StopwatchWidget />
      </div>
      <div className={pageTitleCls}>World clock</div>
      <div className="grid grid-cols-4 gap-2">
        {ZONES.map((z) => (
          <ZoneWidget key={z.tz} label={z.label} tz={z.tz} now={now} />
        ))}
      </div>
    </div>
  );
};
