use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::state::State;

#[derive(Debug, Clone)]
pub struct WeatherRow {
    pub city: &'static str,
    pub temp_c: f64,
    pub feels_c: f64,
    pub humidity: f64,
    pub wind_kmh: f64,
    pub code: i64,
}

#[derive(Debug, Clone)]
pub struct AssetRow {
    pub symbol: String,
    pub name: String,
    pub price: f64,
    pub change: f64,
}

fn http_json(url: &str) -> Result<serde_json::Value, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: Option<f64>,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<f64>,
    weather_code: Option<i64>,
    wind_speed_10m: Option<f64>,
}

fn weather() -> Result<Vec<WeatherRow>, String> {
    const CITIES: [(&str, f64, f64); 3] = [
        ("Birmingham", 33.5186, -86.8104),
        ("Dallas", 32.7767, -96.797),
        ("Ho Chi Minh", 10.8231, 106.6297),
    ];
    let mut out = Vec::new();
    for (city, latitude, longitude) in CITIES {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&timezone=auto&forecast_days=1"
        );
        let value = http_json(&url)?;
        let current = value
            .get("current")
            .cloned()
            .ok_or("bad open-meteo payload")?;
        let current: OpenMeteoCurrent =
            serde_json::from_value(current).map_err(|e| e.to_string())?;
        let temp = current.temperature_2m.ok_or("missing temperature")?;
        out.push(WeatherRow {
            city,
            temp_c: temp,
            feels_c: current.apparent_temperature.unwrap_or(temp),
            humidity: current.relative_humidity_2m.unwrap_or(0.0),
            wind_kmh: current.wind_speed_10m.unwrap_or(0.0),
            code: current.weather_code.unwrap_or(0),
        });
    }
    Ok(out)
}

#[derive(Debug, Deserialize)]
struct CoinMarket {
    symbol: String,
    name: String,
    current_price: f64,
    price_change_percentage_24h: Option<f64>,
}

fn crypto() -> Result<Vec<AssetRow>, String> {
    let value = http_json(
        "https://api.coingecko.com/api/v3/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=20&page=1&sparkline=false&price_change_percentage=24h",
    )?;
    let rows: Vec<CoinMarket> = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if rows.is_empty() {
        return Err("no coins".into());
    }
    Ok(rows
        .into_iter()
        .map(|c| AssetRow {
            symbol: c.symbol.to_uppercase(),
            name: c.name,
            price: c.current_price,
            change: c.price_change_percentage_24h.unwrap_or(0.0),
        })
        .collect())
}

fn stocks() -> Result<Vec<AssetRow>, String> {
    let tickers = "AAPL|MSFT|NVDA|AMZN|GOOGL|META|TSLA|JPM";
    let url = format!(
        "https://quote.cnbc.com/quote-html-webservice/restQuote/symbolType/symbol?symbols={tickers}&requestMethod=itv&noform=1&partnerId=2&fund=1&exthrs=1&output=json"
    );
    let value = http_json(&url)?;
    let quotes = value
        .get("FormattedQuoteResult")
        .and_then(|v| v.get("FormattedQuote"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let rows = quotes
        .into_iter()
        .filter_map(|q| {
            let symbol = q.get("symbol")?.as_str()?.to_string();
            let name = q
                .get("shortName")
                .and_then(|v| v.as_str())
                .unwrap_or(&symbol)
                .to_string();
            let price = q
                .get("last")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .replace(',', "")
                .parse::<f64>()
                .ok()?;
            let change = q
                .get("change_pct")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim_end_matches('%')
                .replace(',', "")
                .parse::<f64>()
                .unwrap_or(0.0);
            Some(AssetRow {
                symbol,
                name,
                price,
                change,
            })
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        Err("no quotes".into())
    } else {
        Ok(rows)
    }
}

fn forex() -> Result<Vec<(String, f64)>, String> {
    const CODES: [&str; 12] = [
        "USD", "EUR", "JPY", "GBP", "CNY", "KRW", "SGD", "THB", "AUD", "CAD", "CHF", "RUB",
    ];
    let value = http_json("https://open.er-api.com/v6/latest/VND")?;
    let rates = value
        .get("rates")
        .and_then(|v| v.as_object())
        .ok_or("bad er-api payload")?;
    let out = CODES
        .into_iter()
        .filter_map(|code| {
            let per_vnd = rates.get(code).and_then(|v| v.as_f64())?;
            (per_vnd > 0.0).then(|| (code.to_string(), 1.0 / per_vnd))
        })
        .collect::<Vec<_>>();
    if out.is_empty() {
        Err("no rates".into())
    } else {
        Ok(out)
    }
}

pub fn fetch_widgets(s: &mut State) {
    if s.widgets_loading
        || (s.weather.is_some() && s.crypto.is_some() && s.stocks.is_some() && s.forex.is_some())
    {
        return;
    }
    let Some(handle) = s.handle.clone() else {
        return;
    };
    s.widgets_loading = true;
    s.widgets_error.clear();
    let _ = rune::task::spawn("opendeck widgets", move || {
        let weather = weather();
        let crypto = crypto();
        let stocks = stocks();
        let forex = forex();
        handle.update(move |s, _| {
            s.widgets_loading = false;
            let mut errors = Vec::new();
            match weather {
                Ok(rows) => s.weather = Some(rows),
                Err(error) => errors.push(format!("weather: {error}")),
            }
            match crypto {
                Ok(rows) => s.crypto = Some(rows),
                Err(error) => errors.push(format!("crypto: {error}")),
            }
            match stocks {
                Ok(rows) => s.stocks = Some(rows),
                Err(error) => errors.push(format!("stocks: {error}")),
            }
            match forex {
                Ok(rows) => s.forex = Some(rows),
                Err(error) => errors.push(format!("forex: {error}")),
            }
            s.widgets_error = errors.join(" · ");
        });
    });
}
