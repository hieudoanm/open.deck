import { CryptoWidget } from "./CryptoWidget";
import { ForexWidget } from "./ForexWidget";
import { StockWidget } from "./StockWidget";
import { WeatherWidget } from "./WeatherWidget";
import { gridCls, pageTitleCls } from "../lib/ui";

/** Info page — market/weather data widgets. All clock/time widgets live on
 *  the Clock page (`ClockPage`). */
export const WidgetsPage = () => {
  return (
    <>
      <div className={pageTitleCls}>Info</div>
      <div className={gridCls}>
        <WeatherWidget />
        <CryptoWidget />
        <ForexWidget />
        <StockWidget />
      </div>
    </>
  );
};
