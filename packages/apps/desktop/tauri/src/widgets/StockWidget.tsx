import { useEffect, useState } from "react";
import { DetailModal } from "../components/DetailModal";
import { fetchStocks, fmtStockPrice, type Stock } from "../lib/stocks";
import {
  downCls,
  emptyCls,
  listCls,
  numCls,
  rowCls,
  rowNameCls,
  subCls,
  upCls,
} from "../lib/ui";
import { Widget } from "./Widget";
import { SkeletonRows } from "./Skeleton";

const VISIBLE = 4;

const StockRow = ({ s }: { s: Stock }) => (
  <div className={rowCls} title={s.name}>
    <b className={rowNameCls}>{s.symbol}</b>
    <span className={numCls}>
      {fmtStockPrice(s.price)}{" "}
      <i className={s.change >= 0 ? upCls : downCls}>
        {s.change >= 0 ? "+" : ""}
        {s.change.toFixed(2)}%
      </i>
    </span>
  </div>
);

export const StockWidget = () => {
  const [stocks, setStocks] = useState<Stock[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let live = true;
    const load = () =>
      fetchStocks()
        .then((s) => {
          if (live) {
            setStocks(s);
            setErr(null);
          }
        })
        .catch((e: unknown) => {
          if (live) {
            setStocks(null);
            setErr(e instanceof Error ? e.message : "fetch failed");
          }
        });
    load();
    const t = setInterval(load, 60_000);
    return () => {
      live = false;
      clearInterval(t);
    };
  }, []);

  return (
    <Widget label="Stocks · US" onClick={() => setOpen(true)}>
      {err ? (
        <div className={emptyCls}>{err}</div>
      ) : stocks == null ? (
        <div className={listCls}>
          <SkeletonRows count={VISIBLE} />
        </div>
      ) : (
        <>
          <div className={listCls}>
            {stocks.slice(0, VISIBLE).map((s) => (
              <StockRow key={s.symbol} s={s} />
            ))}
          </div>
          {stocks.length > VISIBLE && (
            <div className={subCls}>tap for all {stocks.length} stocks</div>
          )}
        </>
      )}
      {open && stocks && (
        <DetailModal title="Stocks · US" onClose={() => setOpen(false)}>
          {stocks.map((s) => (
            <div className={rowCls} key={s.symbol}>
              <span className={rowNameCls}>
                {s.name} <span className="text-muted">{s.symbol}</span>
              </span>
              <span className={numCls}>
                {fmtStockPrice(s.price)}{" "}
                <i className={s.change >= 0 ? upCls : downCls}>
                  {s.change >= 0 ? "+" : ""}
                  {s.change.toFixed(2)}%
                </i>
              </span>
            </div>
          ))}
        </DetailModal>
      )}
    </Widget>
  );
};
