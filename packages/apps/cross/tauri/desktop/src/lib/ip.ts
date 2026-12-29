// Public-IP lookup chain — port of omni `IPService` / natives `IPService`:
// ipify → ipinfo.io → ipapi.co, plus a DNS lookup via Google DoH.

export interface IpInfo {
  ip: string;
  city?: string;
  region?: string;
  country?: string;
  org?: string;
}

const fetchJson = async <T>(url: string): Promise<T> => {
  const r = await fetch(url);
  if (!r.ok) throw new Error(String(r.status));
  return (await r.json()) as T;
};

export const lookupPublicIp = async (): Promise<IpInfo> => {
  const { ip } = await fetchJson<{ ip: string }>(
    "https://api.ipify.org?format=json",
  );
  try {
    const info = await fetchJson<Record<string, string>>(
      `https://ipinfo.io/${ip}/json`,
    );
    return {
      ip,
      city: info.city,
      region: info.region,
      country: info.country,
      org: info.org,
    };
  } catch {
    const info = await fetchJson<Record<string, string>>(
      `https://ipapi.co/${ip}/json/`,
    );
    return {
      ip,
      city: info.city,
      region: info.region_name,
      country: info.country_name,
      org: info.org,
    };
  }
};

export const dnsLookup = async (
  name: string,
  type: "A" | "AAAA" | "MX" | "TXT" = "A",
): Promise<string[]> => {
  const j = await fetchJson<{
    Answer?: { data: string }[];
    Status?: number;
  }>(
    `https://dns.google/resolve?name=${encodeURIComponent(name)}&type=${type}`,
  );
  if (j.Status !== 0 || !j.Answer) return [];
  return j.Answer.map((a) => a.data);
};
