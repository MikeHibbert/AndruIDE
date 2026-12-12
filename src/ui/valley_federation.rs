// ---------------------------------------------------------------------------
// The federation roster (work_dfc335cbc2 / Father, 11 Dec 2026: "andruide is
// going to need to recognise all these federation devices I guess"). One card
// per named valley door — never an address — with health, counts, the live
// claim and its heartbeat/lease staleness (mirroring the board's
// reap_expired_leases verdict, not a new one), a persisted overnight
// off-switch per device, and a hand-add door for hosts mDNS can't see.
// ---------------------------------------------------------------------------

use crate::config::ValleyDevice;
use crate::valley::{FederationEntry, federation_list, parse_join};
use gpui::{AnyElement, Context, Div, FontWeight, Hsla, SharedString, div, prelude::*, px};
use super::kit::{Button, card, section_title};
use super::root::Root;
use super::theme::Theme;

impl Root {
    /// The roster the Valley page shows: every configured device, with the
    /// single-door legacy entry surfaced honestly when no list exists.
    pub(super) fn federation_roster(&self) -> Vec<FederationEntry> {
        federation_list(&self.engine.settings().valley.device_list())
    }

    /// The overnight line (Father, 11 Dec 2026): plainly who is up and what
    /// each working valley claims from, so a leader-only night is a visible
    /// state, not an assumption.
    pub(super) fn overnight_line(&self) -> String {
        let roster = self.federation_roster();
        if roster.is_empty() {
            return "No federation devices configured yet — add one below or in Settings › Valley.".into();
        }
        let working: Vec<String> = roster
            .iter()
            .filter(|e| e.up)
            .map(|e| match e.claims() {
                Some(claim) => format!("{} on {} ({})", e.name, claim.project_or("—"), claim.lane),
                None => format!("{} up, idle", e.name),
            })
            .collect();
        let down = roster.iter().filter(|e| !e.up).map(|e| e.name.as_str()).collect::<Vec<_>>();
        let mut line = if working.is_empty() {
            "No valley is answering right now.".to_string()
        } else {
            format!("Working: {}.", working.join("; "))
        };
        if !down.is_empty() {
            line.push_str(&format!(" Down: {}.", down.join(", ")));
        }
        line
    }

    /// Toggle a device's overnight switch (work_dfc335cbc2): off means it
    /// stops claiming and any claim is handed back by the lease reaper or
    /// the device's own finish; the choice persists in config.toml so the
    /// device returns exactly as it was left.
    pub(super) fn toggle_valley_device(&mut self, name: String, cx: &mut Context<Self>) {
        let mut settings = self.engine.settings().clone();
        let valley = &mut settings.valley;
        let mut target = valley
            .devices
            .iter()
            .find(|d| d.name == name)
            .cloned()
            .unwrap_or_else(|| ValleyDevice { name: name.clone(), ..ValleyDevice::default() });
        let now_on = !target.enabled;
        target.enabled = now_on;
        valley.upsert_device(target);
        // WHY persist immediately (work_dfc335cbc2): the off-switch must
        // survive a restart — a morning valley rejoins as it was left.
        self.engine.save_settings(settings, cx);
        self.notify_user(
            SharedString::from(format!("{name} switching {}", if now_on { "on" } else { "off" })),
            false,
            cx,
        );
        self.load_valley(cx);
    }

    /// Add a valley by hand — name + URL (the explicit door), for hosts
    /// where mDNS is blocked. No server config change is needed; the board
    /// names itself in its claim stamps.
    pub(super) fn add_valley_device(&mut self, joined: String, cx: &mut Context<Self>) {
        // Reuses the `name|url` shape the Settings join field already parses.
        if let Some((name, base, user, password)) = parse_join(&joined) {
            let mut settings = self.engine.settings().clone();
            settings.valley.upsert_device(ValleyDevice {
                name,
                base_url: base,
                user,
                password,
                enabled: true,
            });
            self.engine.save_settings(settings, cx);
            self.notify_user("Valley added to the federation.", false, cx);
            self.load_valley(cx);
        } else {
            self.notify_user("Enter name|url (e.g. Andrew Beta Valley|http://192.168.0.9:8001).", true, cx);
        }
    }

    /// The roster card, in the Valley page above the lanes.
    pub(super) fn federation_card(&self, theme: &Theme, cx: &Context<Root>) -> AnyElement {
        let roster = self.federation_roster();
        let mut card = card(cx)
            .max_w_full()
            .child(section_title("Federation devices").text_size(px(13.)))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(self.overnight_line()),
            );
        for entry in &roster {
            let enabled = entry.enabled;
            card = card.child(
                div()
                    .id(SharedString::from(format!("fed-toggle-{}", entry.name)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(entry.name.clone()))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.text_muted)
                            .child(if enabled { "enabled" } else { "paused (overnight off)" }),
                    )
                    .when_some(entry.claims(), |d, claim| {
                        // Live claim: which item, which lane, and the
                        // heartbeat/lease staleness the board itself judges.
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text)
                                .child(format!(
                                    "claiming {} ({} lane{})",
                                    claim.item,
                                    claim.lane,
                                    claim.owner_or(""),
                                )),
                        )
                        .when_some(claim.stale_hint().map(|s| s.to_string()), |d, stale| {
                            d.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.danger)
                                    .bg(theme.danger.opacity(0.12))
                                    .rounded(kit::corner(6.))
                                    .px(px(6.))
                                    .child(stale),
                            )
                        })
                    })
                    .when(!entry.up, |d| {
                        // Never drop the row: a stopped valley shows as
                        // down with its last heartbeat age, not silence.
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_muted)
                                .child("down — board shows no answer"),
                        )
                    })
                    .when_some(entry.status.as_ref(), |d, status| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.text_muted)
                                .child(format!("running {}, pending {}", status.running, status.pending)),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("fed-{}", entry.name)), if enabled { "Pause" } else { "Resume" })
                            .small()
                            .tooltip("Overnight off-switch: the device stops claiming and hands its claim back")
                            .on_click(cx.listener({
                                let name = entry.name.clone();
                                move |this, _, _, cx| this.toggle_valley_device(name.clone(), cx)
                            })),
                    ),
            );
        }
        card.into_any_element()
    }
}
