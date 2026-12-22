//! Ask the compositor for a single user-mediated screenshot on Wayland.
//! The desktop, not this process, owns the file it returns.
use anyhow::{Context, Result, ensure};
use futures_lite::{StreamExt, future};
use std::{collections::HashMap, time::Duration};
use zbus::{
    Connection, Proxy,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

const SERVICE: &str = "org.freedesktop.portal.Desktop";

pub fn capture() -> Result<image::RgbImage> {
    let uri = async_io::block_on(future::race(request(), async {
        async_io::Timer::after(Duration::from_secs(75)).await;
        anyhow::bail!("系统截图请求已超时")
    }))
    .context("请检查系统的截屏权限和桌面门户服务")?;
    let path = url::Url::parse(&uri)?
        .to_file_path()
        .map_err(|_| anyhow::anyhow!("需要本机截图文件"))?;
    ensure!(
        path.is_file() && path.metadata()?.len() < 100_000_000,
        "无效的截图文件"
    );
    Ok(image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?
        .into_rgb8())
}

async fn request() -> Result<String> {
    let bus = Connection::session().await?;
    let service = Proxy::new(
        &bus,
        SERVICE,
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .await?;
    let sender = bus
        .unique_name()
        .context("D-Bus 连接异常")?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    let nonce =
        std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), &sender);
    let token = format!("voxwing_{nonce:x}");
    let handle = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    let request = Proxy::new(
        &bus,
        SERVICE,
        handle.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await?;
    let mut responses = request.receive_signal("Response").await?;
    let opts = HashMap::from([
        ("interactive", Value::from(true)),
        ("handle_token", Value::from(token.as_str())),
    ]);
    let actual: OwnedObjectPath = service.call("Screenshot", &("", opts)).await?;
    ensure!(actual.as_str() == handle, "桌面门户返回了意外的请求标识");
    let reply = responses.next().await.context("系统未返回截图")?;
    let (code, mut data): (u32, HashMap<String, OwnedValue>) = reply.body().deserialize()?;
    ensure!(code == 0, "系统截图已取消或被拒绝");
    Ok(String::try_from(
        data.remove("uri").context("截图路径缺失")?,
    )?)
}
