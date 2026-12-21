import { useEffect, useState } from "react";
import { DetailModal } from "../components/DetailModal";
import { fetchVndRates, fmtVnd, FOREX_CODES } from "../lib/forex";
import {
  emptyCls,
  listCls,
  numCls,
  rowCls,
  rowNameCls,
  subCls,
} from "../lib/ui";
import { Widget } from "./Widget";
import { SkeletonRows } from "./Skeleton";

const VISIBLE = 5;

export const ForexWidget = () => {
  const [rates, setRates] = useState<Record<string, number> | null>(null);
  const [failed, setFailed] = useState(false);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let live = true;
    const load = () =>
      fetchVndRates()
        .then((d) => {
          if (live) {
            setRates(d.rates);
            setFailed(false);
          }
        })
        .catch(() => {
          if (live) setFailed(true);
        });
    load();
    const t = setInterval(load, 30 * 60_000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, []);

  const rateRows = (codes: readonly string[]) =>
    codes.map((code) => {
      const v = rates?.[code];
      return (
        <div className={rowCls} key={code}>
          <b className={rowNameCls}>1 {code}</b>
          <span className={numCls}>{v != null ? `${fmtVnd(v)} ₫` : "–"}</span>
        </div>
      );
    });

  return (
    <Widget label="Forex · VND" onClick={() => setOpen(true)}>
      {rates == null ? (
        failed ? (
          <div className={emptyCls}>rates unavailable</div>
        ) : (
          <div className={listCls}>
            <SkeletonRows count={VISIBLE} />
          </div>
        )
      ) : (
        <>
          <div className={listCls}>
            {rateRows(FOREX_CODES.slice(0, VISIBLE))}
          </div>
          {FOREX_CODES.length > VISIBLE && (
            <div className={subCls}>tap for all {FOREX_CODES.length} rates</div>
          )}
        </>
      )}
      {open && rates && (
        <DetailModal title="Forex · VND" onClose={() => setOpen(false)}>
          {rateRows(FOREX_CODES)}
        </DetailModal>
      )}
    </Widget>
  );
};
