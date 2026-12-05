//! Dashboard, Prometheus `/metrics`, and `/healthz` HTTP server.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const DASHBOARD_HTML: &str = r###"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="theme-color" content="#101412">
  <link rel="icon" href="data:,">
  <title>FerriteProxy · Dashboard</title>
  <style>
    :root{color-scheme:dark;--bg:#101412;--panel:#171d1a;--line:#29332e;--muted:#91a098;--text:#edf4ef;--accent:#8be0ad;--warn:#f5c66a}
    *{box-sizing:border-box}
    body{margin:0;background:radial-gradient(ellipse at 82% 0%,#23372c 0,transparent 36%),var(--bg);color:var(--text);font:15px/1.5 ui-sans-serif,system-ui,-apple-system,"Segoe UI",sans-serif}
    main{max-width:1120px;margin:auto;padding:48px 24px 64px}
    header{display:flex;align-items:center;justify-content:space-between;gap:20px;margin-bottom:36px}
    .brand{display:flex;align-items:center;gap:14px}.mark{display:grid;place-items:center;width:44px;height:44px;border:1px solid #42644e;border-radius:13px;background:#1a2a20;color:var(--accent);font-weight:800;font-size:21px}
    h1{font-size:21px;letter-spacing:-.04em;margin:0}.subtitle{color:var(--muted);font-size:13px;margin:2px 0 0}
    .status{display:flex;align-items:center;gap:9px;border:1px solid var(--line);border-radius:999px;padding:8px 13px;color:var(--muted);font-size:13px}
    .dot{width:8px;height:8px;background:var(--accent);border-radius:50%;box-shadow:0 0 12px #8be0ad88}.status.offline .dot{background:#ef7777;box-shadow:none}
    .section-title{font-size:12px;text-transform:uppercase;letter-spacing:.13em;color:var(--muted);font-weight:700;margin:0 0 14px}
    .grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:14px}
    .card{min-height:132px;padding:20px;border:1px solid var(--line);border-radius:15px;background:linear-gradient(145deg,#1b231f,#151a17);box-shadow:0 12px 30px #00000012}
    .label{font-size:13px;color:var(--muted)}.value{font-size:34px;font-weight:650;letter-spacing:-.055em;margin-top:12px;font-variant-numeric:tabular-nums}
    .unit{font-size:13px;font-weight:500;letter-spacing:0;color:var(--muted);margin-left:5px}
    .wide{grid-column:span 2}.traffic{display:grid;grid-template-columns:1fr 1fr;gap:16px;margin-top:17px}
    .traffic strong{display:block;font-size:20px;font-variant-numeric:tabular-nums}.traffic small{color:var(--muted)}
    footer{display:flex;justify-content:space-between;gap:16px;margin-top:23px;color:var(--muted);font-size:12px}
    a{color:var(--accent);text-decoration:none}a:hover{text-decoration:underline}
    @media(max-width:760px){.grid{grid-template-columns:repeat(2,minmax(0,1fr))}.wide{grid-column:span 2}main{padding-top:30px}}
    @media(max-width:430px){main{padding-inline:16px}.card{padding:16px;min-height:116px}.value{font-size:29px}header{align-items:flex-start}}
  </style>
</head>
<body>
  <main>
    <header>
      <div class="brand"><div class="mark">F</div><div><h1>FerriteProxy</h1><p class="subtitle">Proxy operations</p></div></div>
      <div id="status" class="status"><span class="dot"></span><span id="status-text">Connecting</span></div>
    </header>
    <h2 class="section-title">Live overview</h2>
    <section class="grid" aria-label="Proxy metrics">
      <article class="card"><div class="label">Active connections</div><div class="value" id="active">—</div></article>
      <article class="card"><div class="label">Players online</div><div class="value" id="players">—</div></article>
      <article class="card"><div class="label">Total connections</div><div class="value" id="connections">—</div></article>
      <article class="card"><div class="label">Server list pings</div><div class="value" id="pings">—</div></article>
      <article class="card"><div class="label">Rate limited</div><div class="value" id="limited">—</div></article>
      <article class="card"><div class="label">Backend failures</div><div class="value" id="failures">—</div></article>
      <article class="card wide">
        <div class="label">Relayed traffic</div>
        <div class="traffic">
          <div><strong id="to-backend">—</strong><small>Client → backend</small></div>
          <div><strong id="to-client">—</strong><small>Backend → client</small></div>
        </div>
      </article>
      <article class="card wide">
        <div class="label">Traffic rate</div>
        <div class="traffic">
          <div><strong id="rate-backend">—</strong><small>Client → backend</small></div>
          <div><strong id="rate-client">—</strong><small>Backend → client</small></div>
        </div>
      </article>
    </section>
    <footer><span>Refreshes automatically every 3 seconds</span><span><a href="/metrics">Prometheus metrics</a> · <a href="/healthz">Health check</a></span></footer>
  </main>
  <script>
    const number = new Intl.NumberFormat();
    const bytes = value => { if (value < 1024) return `${number.format(value)} B`; const units=['KB','MB','GB','TB']; let n=value/1024, i=0; while(n>=1024&&i<units.length-1){n/=1024;i++} return `${n.toFixed(1)} ${units[i]}`; };
    let previous, previousAt;
    async function refresh() {
      try {
        const response = await fetch('/api/metrics', {cache:'no-store'});
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        const m = await response.json();
        for (const [id,key] of [['active','active_connections'],['players','online_players'],['connections','total_connections'],['pings','slp_pings'],['limited','rate_limited'],['failures','backend_failures']]) document.getElementById(id).textContent=number.format(m[key]);
        document.getElementById('to-backend').textContent=bytes(m.bytes_to_backend);
        document.getElementById('to-client').textContent=bytes(m.bytes_to_client);
        const now = performance.now();
        if (previous) {
          const elapsed = (now-previousAt)/1000;
          document.getElementById('rate-backend').textContent=`${bytes(Math.max(0,m.bytes_to_backend-previous.bytes_to_backend)/elapsed)}/s`;
          document.getElementById('rate-client').textContent=`${bytes(Math.max(0,m.bytes_to_client-previous.bytes_to_client)/elapsed)}/s`;
        } else {
          document.getElementById('rate-backend').textContent='—';
          document.getElementById('rate-client').textContent='—';
        }
        previous=m;
        previousAt=now;
        document.getElementById('status-text').textContent='Operational';
        document.getElementById('status').classList.remove('offline');
      } catch (_) {
        document.getElementById('status-text').textContent='Unavailable';
        document.getElementById('status').classList.add('offline');
      }
    }
    refresh();
    setInterval(refresh,3000);
  </script>
</body>
</html>"###;

#[derive(Default)]
pub struct ProxyMetrics {
    pub active_connections: AtomicUsize,
    pub online_players: AtomicUsize,
    pub total_connections: AtomicU64,
    pub slp_pings: AtomicU64,
    pub rate_limited: AtomicU64,
    pub backend_failures: AtomicU64,
    pub bytes_to_backend: AtomicU64,
    pub bytes_to_client: AtomicU64,
}

impl ProxyMetrics {
    pub fn render_prometheus(&self) -> String {
        format!(
            "# HELP ferrite_proxy_active_connections Current open TCP connections\n\
             # TYPE ferrite_proxy_active_connections gauge\n\
             ferrite_proxy_active_connections {}\n\
             # HELP ferrite_proxy_online_players Current players in Play state\n\
             # TYPE ferrite_proxy_online_players gauge\n\
             ferrite_proxy_online_players {}\n\
             # HELP ferrite_proxy_connections_total Total accepted TCP connections\n\
             # TYPE ferrite_proxy_connections_total counter\n\
             ferrite_proxy_connections_total {}\n\
             # HELP ferrite_proxy_slp_pings_total Total Server List Ping requests\n\
             # TYPE ferrite_proxy_slp_pings_total counter\n\
             ferrite_proxy_slp_pings_total {}\n\
             # HELP ferrite_proxy_rate_limited_total Connections rejected by IP rate limiter\n\
             # TYPE ferrite_proxy_rate_limited_total counter\n\
             ferrite_proxy_rate_limited_total {}\n\
             # HELP ferrite_proxy_backend_failures_total Failed backend connection attempts\n\
             # TYPE ferrite_proxy_backend_failures_total counter\n\
             ferrite_proxy_backend_failures_total {}\n\
             # HELP ferrite_proxy_bytes_to_backend_total Bytes relayed client -> backend\n\
             # TYPE ferrite_proxy_bytes_to_backend_total counter\n\
             ferrite_proxy_bytes_to_backend_total {}\n\
             # HELP ferrite_proxy_bytes_to_client_total Bytes relayed backend -> client\n\
             # TYPE ferrite_proxy_bytes_to_client_total counter\n\
             ferrite_proxy_bytes_to_client_total {}\n",
            self.active_connections.load(Ordering::Relaxed),
            self.online_players.load(Ordering::Relaxed),
            self.total_connections.load(Ordering::Relaxed),
            self.slp_pings.load(Ordering::Relaxed),
            self.rate_limited.load(Ordering::Relaxed),
            self.backend_failures.load(Ordering::Relaxed),
            self.bytes_to_backend.load(Ordering::Relaxed),
            self.bytes_to_client.load(Ordering::Relaxed),
        )
    }
}

fn route_request(request: &str, metrics: &ProxyMetrics) -> (&'static str, &'static str, String) {
    let mut parts = request.lines().next().unwrap_or("").split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("");

    if method != "GET" {
        return (
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            "method not allowed\n".to_owned(),
        );
    }

    match path {
        "/" => (
            "200 OK",
            "text/html; charset=utf-8",
            DASHBOARD_HTML.to_owned(),
        ),
        "/healthz" => ("200 OK", "text/plain; charset=utf-8", "ok\n".to_owned()),
        "/metrics" => (
            "200 OK",
            "text/plain; version=0.0.4; charset=utf-8",
            metrics.render_prometheus(),
        ),
        "/api/metrics" => (
            "200 OK",
            "application/json; charset=utf-8",
            json!({
                "active_connections": metrics.active_connections.load(Ordering::Relaxed),
                "online_players": metrics.online_players.load(Ordering::Relaxed),
                "total_connections": metrics.total_connections.load(Ordering::Relaxed),
                "slp_pings": metrics.slp_pings.load(Ordering::Relaxed),
                "rate_limited": metrics.rate_limited.load(Ordering::Relaxed),
                "backend_failures": metrics.backend_failures.load(Ordering::Relaxed),
                "bytes_to_backend": metrics.bytes_to_backend.load(Ordering::Relaxed),
                "bytes_to_client": metrics.bytes_to_client.load(Ordering::Relaxed),
            })
            .to_string(),
        ),
        _ => (
            "404 Not Found",
            "text/plain; charset=utf-8",
            "not found\n".to_owned(),
        ),
    }
}

pub async fn serve_metrics(bind: String, metrics: Arc<ProxyMetrics>) {
    let Ok(listener) = TcpListener::bind(&bind).await else {
        tracing::warn!(%bind, "failed to bind metrics HTTP endpoint");
        return;
    };
    tracing::info!(%bind, "Prometheus /metrics endpoint listening");
    loop {
        let Ok((mut sock, _)) = listener.accept().await else {
            continue;
        };
        let metrics = Arc::clone(&metrics);
        tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            let Ok(n) = sock.read(&mut buf).await else {
                return;
            };
            let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
            let (status, ctype, body) = route_request(req, &metrics);
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_dashboard_and_live_json_metrics() {
        let metrics = ProxyMetrics::default();
        metrics.active_connections.store(7, Ordering::Relaxed);

        let (status, content_type, body) = route_request("GET / HTTP/1.1\r\n", &metrics);
        assert_eq!(status, "200 OK");
        assert_eq!(content_type, "text/html; charset=utf-8");
        assert!(body.contains("FerriteProxy"));
        assert!(body.contains("/api/metrics"));

        let (status, content_type, body) = route_request("GET /api/metrics HTTP/1.1\r\n", &metrics);
        assert_eq!(status, "200 OK");
        assert_eq!(content_type, "application/json; charset=utf-8");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap()["active_connections"],
            7
        );
    }

    #[test]
    fn keeps_existing_endpoints_and_rejects_unknown_requests() {
        let metrics = ProxyMetrics::default();

        assert_eq!(
            route_request("GET /healthz HTTP/1.1\r\n", &metrics).2,
            "ok\n"
        );
        assert!(
            route_request("GET /metrics HTTP/1.1\r\n", &metrics)
                .2
                .contains("ferrite_proxy_active_connections")
        );
        assert_eq!(
            route_request("GET /missing HTTP/1.1\r\n", &metrics).0,
            "404 Not Found"
        );
        assert_eq!(
            route_request("POST / HTTP/1.1\r\n", &metrics).0,
            "405 Method Not Allowed"
        );
    }
}
