use std::sync::Arc;
use std::time::Duration;

use dashmap::DashMap;
use governor::{
    clock::DefaultClock,
    state::{InMemoryState, NotKeyed},
    Quota, RateLimiter,
};
use pingora::prelude::*;

// 全局限速器：以 IP 为 key
type LimiterMap = Arc<DashMap<std::net::IpAddr, Arc<RateLimiter<NotKeyed, InMemoryState, DefaultClock>>>>;

/// 自定义限速层
#[derive(Clone)]
struct RateLimitProxy {
    upstream: String,
    limiters: LimiterMap,
    quota: Quota,
}

impl RateLimitProxy {
    fn new(upstream: String, rps: u32) -> Self {
        Self {
            upstream,
            limiters: Arc::new(DashMap::new()),
            quota: Quota::per_second(std::num::NonZeroU32::new(rps).unwrap()),
        }
    }

    /// 取到或新建一个 IP 的限流器
    fn get_limiter(&self, ip: std::net::IpAddr) -> Arc<RateLimiter<NotKeyed, InMemoryState, DefaultClock>> {
        self.limiters
            .entry(ip)
            .or_insert_with(|| Arc::new(RateLimiter::direct(self.quota)))
            .value()
            .clone()
    }
}

#[async_trait]
impl ProxyHttp for RateLimitProxy {
    type CTX = ();

    fn new_ctx(&self) -> Self::CTX {}

    /// 请求到达时先做限速判断
    async fn request_filter(&self, session: &mut Session, _ctx: &mut Self::CTX) -> Result<bool> {
        let ip = session.client_addr().ip();
        let limiter = self.get_limiter(ip);

        match limiter.check() {
            Ok(_) => Ok(true), // 继续代理
            Err(_) => {
                // 429 返回
                let resp = pingora::http::ResponseHeader::build(429, Some("Too Many Requests")).unwrap();
                session.respond(Box::new(resp)).await?;
                Ok(false) // 截断后续处理
            }
        }
    }

    /// 选择后端节点
    async fn upstream_peer(&self, _session: &mut Session, _ctx: &mut Self::CTX) -> Result<Box<HttpPeer>> {
        let peer = Box::new(HttpPeer::new(
            self.upstream.parse().unwrap(),
            false, // 不强制 https
            "".to_string(),
        ));
        Ok(peer)
    }
}

fn main() {
    // 启动参数
    let upstream = "127.0.0.1:8080".to_string(); // 业务服务
    let rps = 5;                               // 每 IP 每秒 5 次

    let mut server = Server::new(None).unwrap();
    server.bootstrap();

    let proxy = RateLimitProxy::new(upstream, rps);
    let mut svc = http_proxy_service(&server.configuration, proxy);
    svc.add_tcp("0.0.0.0:80");

    server.add_service(svc);
    server.run_forever();
}