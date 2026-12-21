import { useCallback, useState } from "react";
import { dnsLookup } from "../lib/ip";
import { emptyCls, pageTitleCls } from "../lib/ui";
import { Widget } from "../widgets/Widget";

/** DNS lookup — split out of IPView into its own pager page. */
export const DnsView = () => {
  const [query, setQuery] = useState("");
  const [answers, setAnswers] = useState<string[] | null>(null);
  const [lookupErr, setLookupErr] = useState<string | null>(null);

  const doLookup = useCallback(async () => {
    const name = query.trim();
    if (!name) return;
    setAnswers(null);
    setLookupErr(null);
    try {
      setAnswers(await dnsLookup(name));
    } catch {
      setLookupErr("lookup failed");
    }
  }, [query]);

  return (
    <>
      <div className={pageTitleCls}>DNS lookup</div>
      <div className="mt-1 flex gap-2">
        <input
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && doLookup()}
          placeholder="domain.com"
          className="input input-sm input-bordered bg-base-200 flex-1"
        />
        <button className="btn btn-sm btn-primary" onClick={doLookup}>
          Resolve
        </button>
      </div>
      {lookupErr && <div className="text-error mt-1 text-xs">{lookupErr}</div>}
      {answers && (
        <Widget className="mt-2">
          {answers.length === 0 ? (
            <div className={emptyCls}>no records</div>
          ) : (
            <div className="flex flex-col gap-1">
              {answers.map((a, i) => (
                <div key={i} className="font-mono text-xs break-all">
                  {a}
                </div>
              ))}
            </div>
          )}
        </Widget>
      )}
    </>
  );
};
