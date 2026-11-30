//! **The heca servers running for this user** — listed with their sessions, and one stopped by its
//! process id. Each is reached by running heca itself pointed at that server's data folder.

use super::{Answer, Invocation};
use crate::server::socket::registry;

/// `heca --servers`: every running server — its process id, its name (`default`, or its data
/// folder) and its sessions.
pub(super) fn list(invocation: &Invocation) -> Answer {
    let listed = registry::listing(None);
    if invocation.json {
        return serde_json::to_string_pretty(&listed)
            .map(|text| text + "\n")
            .map_err(|error| error.to_string());
    }
    if listed.is_empty() {
        return Ok("heca: no server is running\n".into());
    }
    Ok(listed
        .iter()
        .map(|server| {
            format!(
                "{}\t{}\t{}\n",
                server
                    .server
                    .pid
                    .map_or_else(|| "-".to_owned(), |pid| pid.to_string()),
                server.name,
                server.sessions.join(", ")
            )
        })
        .collect())
}

/// `heca --kill-server [server]`: stop this heca's server, or the running one with that process id
/// or name (`default`, or its data folder), as `heca --servers` shows them.
pub(super) fn kill(invocation: &Invocation) -> Answer {
    let Some(wanted) = invocation.get("server") else {
        return Ok(crate::server::socket::kill_server());
    };
    let server = registry::running()
        .into_iter()
        .find(|server| {
            server.label() == wanted || server.pid.is_some_and(|pid| pid.to_string() == wanted)
        })
        .ok_or_else(|| format!("heca: no running server is {wanted}\n"))?;
    let out = server
        .heca()
        .and_then(|mut heca| heca.arg("--kill-server").output())
        .map_err(|error| format!("heca: could not reach the server: {error}\n"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
