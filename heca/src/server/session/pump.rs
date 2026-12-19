use super::*;

impl SessionRuntime {
    pub(crate) fn next_wake(&self) -> Option<Instant> {
        self.clients
            .iter()
            .filter_map(|client| client.rpc_deadline())
            .chain(self.state.next_wake())
            .min()
    }

    /// One turn of the loop: drain every client, do what it asked, and send back what changed;
    /// then let time pass (notification deadlines). Detached clients are dropped.
    pub(crate) fn pump(&mut self, now: Instant) {
        let _slow = crate::slow_steps::step("session.pump");
        // Drain first (borrows the client ends), then act (borrows the state + session), so the two
        // borrows never overlap.
        let mut pending: Vec<(usize, ClientMsg)> = Vec::new();
        let mut detached: Vec<usize> = Vec::new();
        let mut publish_terminals = self
            .clients
            .iter()
            .any(|client| client.projection_pending.get());
        for (i, client) in self.clients.iter().enumerate() {
            loop {
                match client.poll() {
                    Ok(Some(msg)) => pending.push((i, msg)),
                    Ok(None) => break,
                    Err(_) => {
                        detached.push(i);
                        break;
                    }
                }
            }
        }

        publish_terminals |= self.dispatch_pending(pending, now, &mut detached);

        let ticks = {
            let _s = crate::slow_steps::step("session.tick");
            self.state.tick(now)
        };
        detached.extend(self.publish_notifications(&ticks));
        let poll = {
            let _s = crate::slow_steps::step("session.poll_backends");
            self.state.poll_backends()
        };
        {
            let _s = crate::slow_steps::step("session.collect_feedback");
            self.state.collect_feedback(&self.session)
        };
        let _reconcile = crate::slow_steps::step("session.reconcile_processes");
        let (process_changes, exits) = self.state.reconcile_processes(
            &mut self.session,
            poll.closing_panes.clone(),
            self.rpc_asker,
        );
        drop(_reconcile);
        detached.extend(self.broadcast(&process_changes));
        detached.extend(self.publish_feedback());
        {
            let _s = crate::slow_steps::step("session.refresh_git");
            self.state.refresh_git(&mut self.session, now)
        };
        for (pane, code) in exits {
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::ProcessExited { pane, code })
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }
        publish_terminals |= poll.has_data;
        if poll.has_effects() {
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::BackendEffects(poll.clone()))
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }

        let _publish = crate::slow_steps::step("session.publish_terminals");
        if publish_terminals {
            let owners: Vec<_> = self
                .state
                .backends
                .owners()
                .map(|(owner, _)| owner)
                .collect();
            self.published.retain(|owner, _| owners.contains(owner));
            for owner in owners {
                // What changed goes to every window; a window still waiting for its first picture
                // gets every terminal, changed or not.
                let fresh = self.live_frame(&owner);
                let last = fresh
                    .clone()
                    .or_else(|| self.published.get(&owner).map(|(_, frame)| frame.clone()));
                for (i, client) in self.clients.iter().enumerate() {
                    let frame = if client.projection_pending.get() {
                        last.as_ref()
                    } else {
                        fresh.as_ref()
                    };
                    if let Some(frame) = frame
                        && !detached.contains(&i)
                        && matches!(client.attachment.get(), Attachment::Attached)
                        && client
                            .link
                            .send(ServerMsg::Terminal(frame.clone()))
                            .is_err()
                    {
                        detached.push(i);
                    }
                }
            }
        }
        let current: std::collections::HashSet<_> = self
            .state
            .backends
            .owners()
            .map(|(owner, _)| owner)
            .collect();
        let closed: Vec<_> = self.known_terminals.difference(&current).cloned().collect();
        for owner in closed {
            // Drop the ended terminal's sizing so a later one reusing the owner starts clean.
            self.state.terminal_gone(&owner);
            for (i, client) in self.clients.iter().enumerate() {
                if matches!(client.attachment.get(), Attachment::Attached)
                    && client
                        .link
                        .send(ServerMsg::TerminalClosed {
                            owner: owner.clone(),
                        })
                        .is_err()
                {
                    detached.push(i);
                }
            }
        }
        self.known_terminals = current;

        // End the initial projection only after every available terminal snapshot was queued.
        for (i, client) in self.clients.iter().enumerate() {
            if !detached.contains(&i)
                && client.projection_pending.replace(false)
                && client
                    .link
                    .send(ServerMsg::ProjectionReady {
                        session_id: self.session.id,
                    })
                    .is_err()
            {
                detached.push(i);
            }
        }

        // Drop detached clients, highest index first so the earlier ones keep their positions.
        detached.sort_unstable();
        detached.dedup();
        let someone_left = !detached.is_empty();
        for i in detached.into_iter().rev() {
            let gone = self.clients.remove(i);
            // Forget this window's pane-size claims so a pane it kept small (or was driving under
            // `latest`) returns to the size the remaining windows ask for.
            self.state.client_gone(gone.id);
            gone.close();
        }
        // A window leaving changes the directory the others see; republish it once (a client that
        // drops during this send is caught on the next pump).
        if someone_left {
            let mut gone = self.publish_windows();
            // A window leaving can drop a leader's last follower, too.
            gone.extend(self.refresh_follow());
            gone.sort_unstable();
            gone.dedup();
            for i in gone.into_iter().rev() {
                let client = self.clients.remove(i);
                self.state.client_gone(client.id);
                client.close();
            }
        }
        for client in &self.clients {
            client.expire_rpc(now);
        }
    }
}
