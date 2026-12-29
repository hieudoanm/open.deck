import { useEffect, useState } from "react";
import { DetailModal } from "../components/DetailModal";
import { fetchCoins, fmtPrice, type Coin } from "../lib/crypto";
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

const CoinRow = ({ c }: { c: Coin }) => (
  <div className={rowCls}>
    <b className={rowNameCls}>{c.symbol}</b>
    <span className={numCls}>
      {fmtPrice(c.price)}{" "}
      <i className={c.change >= 0 ? upCls : downCls}>
        {c.change >= 0 ? "+" : ""}
        {c.change.toFixed(2)}%
      </i>
    </span>
  </div>
);

export const CryptoWidget = () => {
  const [coins, setCoins] = useState<Coin[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let live = true;
    const load = () =>
      fetchCoins(20)
        .then((c) => {
          if (live) {
            setCoins(c);
            setErr(null);
          }
        })
        .catch((e: unknown) => {
          if (live) {
            setCoins(null);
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
    <Widget label="Crypto" onClick={() => setOpen(true)}>
      {err ? (
        <div className={emptyCls}>{err}</div>
      ) : coins == null ? (
        <div className={listCls}>
          <SkeletonRows count={VISIBLE} />
        </div>
      ) : (
        <>
          <div className={listCls}>
            {coins.slice(0, VISIBLE).map((c) => (
              <CoinRow key={c.symbol} c={c} />
            ))}
          </div>
          {coins.length > VISIBLE && (
            <div className={subCls}>tap for all {coins.length} coins</div>
          )}
        </>
      )}
      {open && coins && (
        <DetailModal title="Crypto · top 20" onClose={() => setOpen(false)}>
          {coins.map((c) => (
            <div className={rowCls} key={c.symbol}>
              <span className={rowNameCls}>
                {c.name} <span className="text-muted">{c.symbol}</span>
              </span>
              <span className={numCls}>
                {fmtPrice(c.price)}{" "}
                <i className={c.change >= 0 ? upCls : downCls}>
                  {c.change >= 0 ? "+" : ""}
                  {c.change.toFixed(2)}%
                </i>
              </span>
            </div>
          ))}
        </DetailModal>
      )}
    </Widget>
  );
};
