use std::time::Duration;

use async_trait::async_trait;
use once_cell::sync::Lazy;
use pingora::http::ResponseHeader;
use pingora::prelude::*;
use pingora_limits::rate::Rate;

mod simple_test;

// 全局限速器配置
static RATE_LIMITER: Lazy<Rate> = Lazy::new(|| Rate::new(Duration::from_secs(1)));
static MAX_REQ_PER_SEC: isize = 5;

/// 自定义限速层
#[derive(Clone)]
struct RateLimitProxy {
    upstream: String,
}

impl RateLimitProxy {
    fn new(upstream: String) -> Self {
        Self { upstream }
    }

    /// 从请求中提取客户端标识符 (使用 IP 地址)
    fn get_client_identifier(&self, session: &Session) -> Option<String> {
        if let Some(client_addr) = session.client_addr() {
            if let Some(inet_addr) = client_addr.as_inet() {
                return Some(inet_addr.ip().to_string());
            }
        }
        None
    }
}

#[async_trait]
impl ProxyHttp for RateLimitProxy {
    type CTX = ();

    fn new_ctx(&self) -> Self::CTX {
        ()
    }

    async fn request_filter(&self, session: &mut Session, _ctx: &mut Self::CTX) -> Result<bool> {
        let client_id = match self.get_client_identifier(session) {
            None => {
                println!("无法获取客户端标识符，跳过限速");
                return Ok(false); // 跳过限速，继续处理
            }
            Some(id) => id,
        };

        // 检查当前窗口的请求数
        let curr_window_requests = RATE_LIMITER.observe(&client_id, 1);
        if curr_window_requests > MAX_REQ_PER_SEC {
            println!("客户端 {} 超出限速: {} > {}", client_id, curr_window_requests, MAX_REQ_PER_SEC);
            
            // 返回 429 限速响应
            let mut header = ResponseHeader::build(429, None).unwrap();
            header.insert_header("X-Rate-Limit-Limit", MAX_REQ_PER_SEC.to_string()).unwrap();
            header.insert_header("X-Rate-Limit-Remaining", "0").unwrap();
            header.insert_header("X-Rate-Limit-Reset", "1").unwrap();
            header.insert_header("Content-Type", "text/plain").unwrap();
            
            session.set_keepalive(None);
            session.write_response_header(Box::new(header), true).await?;
            return Ok(true); // 结束请求处理
        }

        println!("客户端 {} 通过限速检查: {}/{}", client_id, curr_window_requests, MAX_REQ_PER_SEC);
        Ok(false) // 继续正常处理
    }

    /// 选择后端节点
    async fn upstream_peer(&self, _session: &mut Session, _ctx: &mut Self::CTX) -> Result<Box<HttpPeer>> {
        println!("==> upstream_peer called - connecting to: {}", self.upstream);
        let peer = Box::new(HttpPeer::new(
            self.upstream.parse::<std::net::SocketAddr>().unwrap(),
            false, // 不强制 https
            "".to_string(),
        ));
        println!("==> upstream_peer returning peer");
        Ok(peer)
    }
}

fn main() {
    // Test simple proxy first
    if std::env::args().any(|arg| arg == "--simple") {
        simple_test::test_simple_proxy();
        return;
    }

    // 启动参数
    let upstream = "127.0.0.1:8800".to_string(); // 业务服务

    println!("Starting Pingora rate-limiting proxy...");
    println!("Listening on: 127.0.0.1:8900");
    println!("Forwarding to: {}", upstream);
    println!("Rate limit: {} requests per second per IP", MAX_REQ_PER_SEC);

    let mut server = Server::new(None).unwrap();
    server.bootstrap();

    let proxy = RateLimitProxy::new(upstream);
    let mut svc = http_proxy_service(&server.configuration, proxy);
    svc.add_tcp("127.0.0.1:8900");

    server.add_service(svc);
    
    println!("Proxy server started, running forever...");
    server.run_forever();
}