import { useState } from "react";
import { CountdownWidget } from "./CountdownWidget";
import { DateWidget, TimeWidget } from "./DateTimeWidget";
import { PomodoroWidget } from "./PomodoroWidget";
import { StopwatchWidget } from "./StopwatchWidget";
import { TimerWidget } from "./TimerWidget";
import { WatchfaceModal } from "./WatchfaceModal";

/** Clock page — time widgets in a grid with Pomodoro as a quarter-width
 *  full-height column (natives' Clock suite parity). Tapping the Time
 *  widget opens the watchface modal. */
export const ClockPage = () => {
  const [watchfaceOpen, setWatchfaceOpen] = useState(false);
  return (
    <div className="flex h-full min-h-0 gap-2">
      <div className="grid min-h-0 flex-1 auto-rows-fr grid-cols-3 content-stretch gap-2">
        <DateWidget />
        <TimeWidget onClick={() => setWatchfaceOpen(true)} />
        <CountdownWidget />
        <TimerWidget />
        <StopwatchWidget />
      </div>
      <div className="min-h-0 w-1/4">
        <PomodoroWidget className="h-full" />
      </div>
      {watchfaceOpen && (
        <WatchfaceModal onClose={() => setWatchfaceOpen(false)} />
      )}
    </div>
  );
};
