const pad = (n: number) => String(n).padStart(2, "0");

const buildDate = new Date(__BUILD_TIME__);

export const APP_VERSION = __APP_VERSION__;

// YYYY.MM.DD.hh.mm.ss in the viewer's local timezone.
export const BUILD_TIME = `${buildDate.getFullYear()}.${pad(buildDate.getMonth() + 1)}.${pad(buildDate.getDate())}.${pad(buildDate.getHours())}.${pad(buildDate.getMinutes())}.${pad(buildDate.getSeconds())}`;
