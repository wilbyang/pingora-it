use async_trait::async_trait;
use pingora::prelude::*;

pub struct SimpleProxy {
    upstream: String,
}

#[async_trait]
impl ProxyHttp for SimpleProxy {
    type CTX = ();
    
    fn new_ctx(&self) -> Self::CTX {
        println!("SimpleProxy: new_ctx called");
        ()
    }
    
    async fn upstream_peer(&self, _session: &mut Session, _ctx: &mut Self::CTX) -> Result<Box<HttpPeer>> {
        println!("SimpleProxy: upstream_peer called");
        let peer = Box::new(HttpPeer::new(
            self.upstream.parse::<std::net::SocketAddr>().unwrap(),
            false,
            "".to_string(),
        ));
        Ok(peer)
    }
}

pub fn test_simple_proxy() {
    println!("Testing simple proxy...");
    
    let mut server = Server::new(None).unwrap();
    server.bootstrap();
    
    let proxy = SimpleProxy {
        upstream: "127.0.0.1:8800".to_string(),
    };
    
    let mut svc = http_proxy_service(&server.configuration, proxy);
    svc.add_tcp("127.0.0.1:8901");
    
    server.add_service(svc);
    server.run_forever();
}